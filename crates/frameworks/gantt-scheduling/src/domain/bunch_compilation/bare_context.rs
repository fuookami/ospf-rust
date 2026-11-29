//! 裸值束编组迭代上下文 / Bare bunch-compilation iterative context.
//!
//! 该上下文把公开裸值问题、完整束列快照和通用分支定价生命周期连接起来。
//! 完整列开始时间与资源仍由 Rust 保存，通用 `BunchEntry` 只提供算法所需的稳定身份。
//! This context connects the public bare-value problem, complete bunch-column
//! snapshots, and the generic branch-and-price lifecycle. Rust retains complete
//! starts and resource assignments while `BunchEntry` supplies stable algorithm IDs.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, RwLock};

use ospf_rust_core::model::MetaModel;
use ospf_rust_core::solver::evaluate_linear_solution;
use ospf_rust_core::variable::VariableRange;
use ospf_rust_framework::solver::column_generation_solver::LinearDualSolution;

use crate::domain::bare_compilation::{
    BareCompilationError, BareSchedulingProblem, ColumnFeasibilityPolicy, CompilationVariableKind,
};
use crate::domain::bunch_compilation::bare_model::{
    BunchCompilationColumn, BunchCompilationStructure, compile_structure_with_policy,
};
use crate::domain::bunch_compilation::context::IterativeBunchCompilationContext;
use crate::domain::bunch_compilation::model::{BunchEntry, BunchSolution};
use crate::domain::common::{BunchId, ExecutorId};
use crate::{GanttError, GanttResult};

/// 完整束列共享注册表 / Shared registry of complete bunch columns.
///
/// 定价策略写入完整业务列，迭代上下文按稳定 `BunchId` 读取。注册表只保存快照，
/// 不执行定价或生成决策。
/// A pricing policy writes complete business columns and the iterative context
/// reads them by stable `BunchId`. The registry stores snapshots only; it does
/// not perform pricing or generation decisions.
#[derive(Clone, Debug, Default)]
pub struct BareBunchColumnRegistry {
    columns: Arc<RwLock<BTreeMap<BunchId, BunchCompilationColumn>>>,
}

impl BareBunchColumnRegistry {
    /// 注册一个完整束列 / Register one complete bunch column.
    pub fn insert(&self, column: BunchCompilationColumn) -> GanttResult<()> {
        if column.bunch_key.is_empty() {
            return Err(GanttError::InvalidInput {
                message: "束编组键不能为空 / Bunch key must not be empty".into(),
            });
        }
        if !column.cost.is_finite() || !column.reduced_cost.is_finite() {
            return Err(GanttError::InvalidInput {
                message: "束编组列成本必须有限 / Bunch-column costs must be finite".into(),
            });
        }
        let id = BunchId::new(column.bunch_key.clone());
        let mut columns = self.columns.write().map_err(|_| GanttError::Calculation {
            message: "束列注册表已损坏 / Bunch-column registry is poisoned".into(),
        })?;
        if let Some(existing) = columns.get(&id) {
            if existing != &column {
                return Err(GanttError::InvalidInput {
                    message: format!(
                        "束列 ID 的载荷冲突 / Conflicting payload for bunch column {}",
                        column.bunch_key
                    ),
                });
            }
            return Ok(());
        }
        columns.insert(id, column);
        Ok(())
    }

    /// 读取一个完整束列 / Read one complete bunch column.
    pub fn get(&self, id: &BunchId) -> GanttResult<BunchCompilationColumn> {
        self.columns
            .read()
            .map_err(|_| GanttError::Calculation {
                message: "束列注册表已损坏 / Bunch-column registry is poisoned".into(),
            })?
            .get(id)
            .cloned()
            .ok_or_else(|| GanttError::NotFound {
                message: format!(
                    "束列未注册完整快照 / Complete bunch snapshot is not registered: {id}"
                ),
            })
    }

    /// 当前已注册列数量 / Number of currently registered columns.
    pub fn len(&self) -> GanttResult<usize> {
        Ok(self
            .columns
            .read()
            .map_err(|_| GanttError::Calculation {
                message: "束列注册表已损坏 / Bunch-column registry is poisoned".into(),
            })?
            .len())
    }

    /// 注册表是否为空 / Whether the registry is empty.
    pub fn is_empty(&self) -> GanttResult<bool> {
        Ok(self.len()? == 0)
    }
}

/// 裸值问题上的迭代束编组上下文 / Iterative bunch context over a bare problem.
///
/// 模型变量、约束、目标、固定状态、列历史和完整列快照都由本上下文持有。
/// The context owns model variables, constraints, objective, fixation state,
/// column history, and complete column snapshots.
#[derive(Clone, Debug)]
pub struct BareBunchCompilationContext {
    problem: BareSchedulingProblem,
    task_indices: HashMap<String, usize>,
    entries: Vec<BunchEntry<ExecutorId>>,
    active: HashSet<usize>,
    removed: HashSet<usize>,
    fixed_bunches: HashMap<usize, f64>,
    variable_indices: HashMap<String, usize>,
    registry: BareBunchColumnRegistry,
    next_index: usize,
    registered: bool,
}

impl BareBunchCompilationContext {
    /// 使用非空初始束列创建上下文 / Create a context with nonempty initial columns.
    pub fn new(
        problem: BareSchedulingProblem,
        initial_columns: Vec<BunchCompilationColumn>,
    ) -> GanttResult<Self> {
        problem.validate().map_err(compilation_error)?;
        if initial_columns.is_empty() {
            return Err(GanttError::InvalidInput {
                message: "束分支定价需要至少一个初始列 / Bunch branch-and-price requires an initial column"
                    .into(),
            });
        }
        let registry = BareBunchColumnRegistry::default();
        let task_indices = problem
            .tasks
            .iter()
            .enumerate()
            .map(|(index, task)| (task.task_key.clone(), index))
            .collect::<HashMap<_, _>>();
        let mut context = Self {
            problem,
            task_indices,
            entries: Vec::new(),
            active: HashSet::new(),
            removed: HashSet::new(),
            fixed_bunches: HashMap::new(),
            variable_indices: HashMap::new(),
            registry: registry.clone(),
            next_index: 0,
            registered: false,
        };
        for column in initial_columns {
            context.registry.insert(column.clone())?;
            let index = context.allocate_index();
            context
                .entries
                .push(context.entry_from_column(index, 0, &column)?);
            context.active.insert(index);
        }
        Ok(context)
    }

    /// 返回完整列注册表供定价策略共享 / Return the complete-column registry shared with pricing.
    pub fn registry(&self) -> BareBunchColumnRegistry {
        self.registry.clone()
    }

    /// 当前活跃完整束列 / Current active complete bunch columns.
    pub fn active_columns(&self) -> GanttResult<Vec<BunchCompilationColumn>> {
        self.active_columns_in_index_order()
    }

    /// 按求解向量返回选中束列 / Return selected complete columns from a solve vector.
    pub fn selected_columns(&self, values: &[f64]) -> GanttResult<Vec<BunchCompilationColumn>> {
        self.selected_indices(values)
            .into_iter()
            .map(|index| {
                let entry = self.entry(index).ok_or_else(|| GanttError::Calculation {
                    message: format!(
                        "束解引用了未知列 / Bunch solution references unknown column: {index}"
                    ),
                })?;
                self.registry.get(&entry.id)
            })
            .collect()
    }

    fn allocate_index(&mut self) -> usize {
        let index = self.next_index;
        self.next_index = self.next_index.saturating_add(1);
        index
    }

    fn entry(&self, index: usize) -> Option<&BunchEntry<ExecutorId>> {
        self.entries.iter().find(|entry| entry.index == index)
    }

    fn entry_from_column(
        &self,
        index: usize,
        iteration: usize,
        column: &BunchCompilationColumn,
    ) -> GanttResult<BunchEntry<ExecutorId>> {
        let mut task_indices = Vec::with_capacity(column.task_assignments.len());
        let mut seen = HashSet::new();
        for (task_key, _) in &column.task_assignments {
            let task_index =
                self.task_indices
                    .get(task_key)
                    .copied()
                    .ok_or_else(|| GanttError::NotFound {
                        message: format!(
                            "束列引用了未知任务 / Bunch column references unknown task: {task_key}"
                        ),
                    })?;
            if !seen.insert(task_index) {
                return Err(GanttError::InvalidInput {
                    message: format!("束列重复引用任务 / Bunch column repeats task: {task_key}"),
                });
            }
            task_indices.push(task_index);
        }
        if task_indices.is_empty() {
            return Err(GanttError::InvalidInput {
                message: format!(
                    "束列必须包含至少一个任务 / Bunch column must contain a task: {}",
                    column.bunch_key
                ),
            });
        }
        Ok(BunchEntry {
            id: BunchId::new(column.bunch_key.clone()),
            index,
            executor_id: ExecutorId::new(column.resource_key.clone()),
            task_indices,
            cost: column.cost,
            iteration,
            slot_index: None,
        })
    }

    fn active_columns_in_index_order(&self) -> GanttResult<Vec<BunchCompilationColumn>> {
        let mut indices = self.active.iter().copied().collect::<Vec<_>>();
        indices.sort_unstable();
        indices
            .into_iter()
            .map(|index| {
                let entry = self.entry(index).ok_or_else(|| GanttError::Calculation {
                    message: format!(
                        "活跃束索引缺少条目 / Active bunch index has no entry: {index}"
                    ),
                })?;
                self.registry.get(&entry.id)
            })
            .collect()
    }

    fn rebuild_model(&mut self, model: &mut MetaModel<f64>) -> GanttResult<()> {
        let columns = self.active_columns_in_index_order()?;
        let structure = compile_structure_with_policy(
            &self.problem,
            &columns,
            ColumnFeasibilityPolicy::BlockInfeasible,
        )
        .map_err(compilation_error)?;
        self.register_variables(model, &structure)?;

        // 该模型由本上下文独占，所有约束都从当前活跃列快照重新生成。
        // This model is owned by this context, so every row is rebuilt from the
        // current active-column snapshot.
        model.retain_constraints(|_| false);
        for row in &structure.rows {
            let terms = row
                .terms
                .iter()
                .map(|(name, coefficient)| {
                    self.variable_indices
                        .get(name)
                        .copied()
                        .map(|index| (index, *coefficient))
                        .ok_or_else(|| GanttError::Calculation {
                            message: format!(
                                "束约束引用了未知变量 / Bunch row references unknown variable: {} -> {name}",
                                row.name
                            ),
                        })
                })
                .collect::<GanttResult<Vec<_>>>()?;
            model
                .add_linear_constraint(&terms, row.relation, row.rhs, &row.name)
                .map_err(|error| GanttError::Calculation {
                    message: format!(
                        "束约束注册失败 / Bunch constraint registration failed: {}: {error}",
                        row.name
                    ),
                })?;
        }

        model.set_linear_objective_input(
            ospf_rust_core::model::LinearObjectiveInput::minimize("minimize_bunch_cost").terms(
                columns.iter().map(|column| {
                    (
                        self.variable_indices[&format!("bunch_{}", column.bunch_key)],
                        column.cost,
                    )
                }),
            ),
        );
        self.apply_fixed_ranges(model)?;
        self.registered = true;
        Ok(())
    }

    fn register_variables(
        &mut self,
        model: &mut MetaModel<f64>,
        structure: &BunchCompilationStructure,
    ) -> GanttResult<()> {
        for variable in &structure.variables {
            if self.variable_indices.contains_key(&variable.name) {
                continue;
            }
            let index = match variable.kind {
                CompilationVariableKind::Continuous { lower, upper } => {
                    model.register_auto_variable_with_range::<ospf_rust_core::variable::Continuous>(
                        &variable.name,
                        VariableRange::new(Some(lower), upper),
                    )
                }
                CompilationVariableKind::Binary => model
                    .register_auto_variable_with_range::<ospf_rust_core::variable::Binary>(
                        &variable.name,
                        VariableRange::bounded(0.0, 1.0),
                    ),
            }
            .map_err(|error| GanttError::Calculation {
                message: format!(
                    "束变量注册失败 / Bunch variable registration failed: {}: {error}",
                    variable.name
                ),
            })?;
            self.variable_indices.insert(variable.name.clone(), index);
        }
        Ok(())
    }

    fn apply_fixed_ranges(&self, model: &mut MetaModel<f64>) -> GanttResult<()> {
        for (index, entry) in self.entries.iter().enumerate() {
            let variable_name = format!("bunch_{}", entry.id);
            let Some(&variable_index) = self.variable_indices.get(&variable_name) else {
                continue;
            };
            let value = if self.removed.contains(&entry.index) {
                Some(0.0)
            } else {
                self.fixed_bunches.get(&entry.index).copied()
            };
            model
                .set_variable_range_by_index(
                    variable_index,
                    value.map_or_else(
                        || VariableRange::bounded(0.0, 1.0),
                        |fixed| VariableRange::fixed(fixed),
                    ),
                )
                .map_err(|error| GanttError::Calculation {
                    message: format!(
                        "束变量界更新失败 / Bunch variable-range update failed at {index}: {error}"
                    ),
                })?;
        }
        Ok(())
    }

    fn selected_indices(&self, values: &[f64]) -> Vec<usize> {
        let mut selected = self
            .active
            .iter()
            .filter_map(|&bunch_index| {
                let entry = self.entry(bunch_index)?;
                let variable = self.variable_indices.get(&format!("bunch_{}", entry.id))?;
                values
                    .get(*variable)
                    .copied()
                    .filter(|value| *value > 0.5)
                    .map(|_| bunch_index)
            })
            .collect::<Vec<_>>();
        selected.sort_unstable();
        selected
    }

    fn validate_values(&self, model: &MetaModel<f64>, values: &[f64]) -> GanttResult<()> {
        let linear =
            model
                .try_to_linear_triad_model()
                .map_err(|error| GanttError::Calculation {
                    message: error.to_string(),
                })?;
        if values.len() != linear.num_variables() {
            return Err(GanttError::Calculation {
                message: "束解维度与当前模型不一致 / Bunch solution dimension differs from model"
                    .into(),
            });
        }
        let diagnostics = evaluate_linear_solution(&linear, values, 1e-7).map_err(|error| {
            GanttError::Calculation {
                message: format!(
                    "束解独立校验失败 / Independent bunch-solution validation failed: {error}"
                ),
            }
        })?;
        if diagnostics
            .variable_bound_evaluations
            .iter()
            .any(|evaluation| !evaluation.satisfied)
            || diagnostics
                .constraint_evaluations
                .iter()
                .any(|evaluation| !evaluation.satisfied)
        {
            return Err(GanttError::Calculation {
                message: "束解违反变量界或约束 / Bunch solution violates bounds or constraints"
                    .into(),
            });
        }
        Ok(())
    }
}

impl IterativeBunchCompilationContext for BareBunchCompilationContext {
    type ExecutorId = ExecutorId;

    fn pricing_domain(&self) -> Option<HashSet<(Self::ExecutorId, Option<usize>)>> {
        Some(
            self.problem
                .resources
                .iter()
                .map(|resource| (ExecutorId::new(resource.resource_key.clone()), None))
                .collect(),
        )
    }

    fn pricing_revision(&self) -> Option<String> {
        let columns = self.active_columns_in_index_order().ok()?;
        Some(format!("{columns:?}"))
    }

    fn register(&mut self, model: &mut MetaModel<f64>) -> GanttResult<()> {
        if self.registered {
            return Err(GanttError::Calculation {
                message: "裸值束上下文只能注册一次 / Bare bunch context can be registered once"
                    .into(),
            });
        }
        let mut next = self.clone();
        model.transaction(|model| next.rebuild_model(model))?;
        *self = next;
        Ok(())
    }

    fn add_columns(
        &mut self,
        iteration: usize,
        new_bunches: Vec<BunchEntry<Self::ExecutorId>>,
        model: &mut MetaModel<f64>,
    ) -> GanttResult<Vec<usize>> {
        let mut next = self.clone();
        let mut added = Vec::new();
        for candidate in new_bunches {
            if next.entries.iter().any(|entry| entry.id == candidate.id) {
                continue;
            }
            let column = next.registry.get(&candidate.id)?;
            if column.resource_key != candidate.executor_id.to_string()
                || column.cost.to_bits() != candidate.cost.to_bits()
            {
                return Err(GanttError::InvalidInput {
                    message: format!(
                        "通用束条目与完整列快照不一致 / Generic bunch entry differs from complete column: {}",
                        candidate.id
                    ),
                });
            }
            let expected = next.entry_from_column(candidate.index, iteration, &column)?;
            if expected.task_indices != candidate.task_indices {
                return Err(GanttError::InvalidInput {
                    message: format!(
                        "通用束任务集合与完整列快照不一致 / Generic bunch tasks differ from complete column: {}",
                        candidate.id
                    ),
                });
            }
            let index = next.allocate_index();
            next.entries
                .push(next.entry_from_column(index, iteration, &column)?);
            next.active.insert(index);
            added.push(index);
        }
        if added.is_empty() {
            return Ok(added);
        }
        model.transaction(|model| next.rebuild_model(model))?;
        *self = next;
        Ok(added)
    }

    fn remove_columns(
        &mut self,
        bunch_indices: &[usize],
        model: &mut MetaModel<f64>,
    ) -> GanttResult<()> {
        let mut next = self.clone();
        for &index in bunch_indices {
            if next.active.remove(&index) {
                next.removed.insert(index);
                next.fixed_bunches.remove(&index);
            }
        }
        model.transaction(|model| next.rebuild_model(model))?;
        *self = next;
        Ok(())
    }

    fn next_column_index(&self) -> GanttResult<usize> {
        Ok(self.next_index)
    }

    fn hide_bunches_in_model(
        &mut self,
        bunch_indices: &[usize],
        model: &mut MetaModel<f64>,
    ) -> GanttResult<()> {
        let mut next = self.clone();
        for index in bunch_indices {
            next.fixed_bunches.insert(*index, 0.0);
        }
        model.transaction(|model| next.rebuild_model(model))?;
        *self = next;
        Ok(())
    }

    fn globally_fix_in_model(
        &mut self,
        bunch_indices: &HashSet<usize>,
        model: &mut MetaModel<f64>,
    ) -> GanttResult<()> {
        let mut next = self.clone();
        for index in bunch_indices {
            next.fixed_bunches.insert(*index, 1.0);
        }
        model.transaction(|model| next.rebuild_model(model))?;
        *self = next;
        Ok(())
    }

    fn locally_fix_in_model(
        &mut self,
        _iteration: usize,
        _threshold: f64,
        solution: &[f64],
        current_fixed: &HashSet<usize>,
        model: &mut MetaModel<f64>,
    ) -> GanttResult<HashSet<usize>> {
        let selected = self
            .selected_indices(solution)
            .into_iter()
            .collect::<HashSet<_>>();
        let new_fixed = selected
            .difference(current_fixed)
            .copied()
            .collect::<HashSet<_>>();
        let mut next = self.clone();
        for index in &new_fixed {
            next.fixed_bunches.insert(*index, 1.0);
        }
        model.transaction(|model| next.rebuild_model(model))?;
        *self = next;
        Ok(new_fixed)
    }

    fn extract_shadow_price(
        &self,
        dual_solution: &LinearDualSolution,
        constraint_name_to_index: &HashMap<String, usize>,
    ) -> HashMap<usize, f64> {
        self.problem
            .tasks
            .iter()
            .enumerate()
            .filter_map(|(index, task)| {
                dual_solution
                    .constraints
                    .get(*constraint_name_to_index.get(&format!("demand_{}", task.task_key))?)
                    .copied()
                    .map(|price| (index, price))
            })
            .collect()
    }

    fn task_count_for_shadow_price(&self) -> usize {
        self.problem.tasks.len()
    }

    fn extract_fixed(&self, _solution: &[f64]) -> HashSet<usize> {
        self.fixed_bunches
            .iter()
            .filter_map(|(index, value)| (*value == 1.0).then_some(*index))
            .collect()
    }

    fn extract_kept(&self, solution: &[f64]) -> HashSet<usize> {
        self.selected_indices(solution).into_iter().collect()
    }

    fn analyze_solution(&self, solution: &[f64]) -> BunchSolution {
        let selected_bunches = self.selected_indices(solution);
        let canceled_tasks = self
            .problem
            .tasks
            .iter()
            .enumerate()
            .filter_map(|(task_index, task)| {
                let index = self
                    .variable_indices
                    .get(&format!("covered_{}", task.task_key))?;
                solution
                    .get(*index)
                    .is_some_and(|value| *value <= 0.5)
                    .then_some(task_index)
            })
            .collect();
        BunchSolution {
            selected_bunches,
            canceled_tasks,
        }
    }

    fn analyze_solution_checked(
        &self,
        model: &MetaModel<f64>,
        solution: &[f64],
    ) -> GanttResult<BunchSolution> {
        self.validate_values(model, solution)?;
        Ok(self.analyze_solution(solution))
    }

    fn column_count(&self) -> usize {
        self.active.len()
    }

    fn get_bunch_entry(&self, bunch_index: usize) -> Option<BunchEntry<Self::ExecutorId>> {
        self.entry(bunch_index).cloned()
    }
}

fn compilation_error(error: BareCompilationError) -> GanttError {
    match error {
        BareCompilationError::InvalidInput { message } => GanttError::InvalidInput { message },
        BareCompilationError::TaskNotFound { message, .. }
        | BareCompilationError::ResourceNotFound { message, .. }
        | BareCompilationError::NotFound { message, .. } => GanttError::NotFound { message },
        BareCompilationError::AlreadyExists { message, .. } => GanttError::InvalidInput { message },
        BareCompilationError::Cancelled => GanttError::Cancelled,
        BareCompilationError::ResourceExhausted { message } => GanttError::Calculation { message },
        BareCompilationError::Modeling { message, .. } => GanttError::Calculation { message },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::bare_compilation::{BareResource, BareTask};

    fn problem() -> BareSchedulingProblem {
        BareSchedulingProblem {
            name: "bare-context".into(),
            tasks: vec![
                BareTask {
                    task_key: "t1".into(),
                    duration: 1.0,
                    earliest_start: 0.0,
                    deadline: Some(10.0),
                    resource_requirements: vec![("r1".into(), 1.0)],
                    resource_demand_totals: None,
                },
                BareTask {
                    task_key: "t2".into(),
                    duration: 1.0,
                    earliest_start: 0.0,
                    deadline: Some(10.0),
                    resource_requirements: vec![("r1".into(), 1.0)],
                    resource_demand_totals: None,
                },
            ],
            resources: vec![BareResource {
                resource_key: "r1".into(),
                capacity: 2.0,
                availability: Vec::new(),
                capacities: Vec::new(),
            }],
            precedence_relations: Vec::new(),
            time_horizon: Some(10.0),
        }
    }

    fn column(key: &str, start: f64, cost: f64) -> BunchCompilationColumn {
        BunchCompilationColumn {
            bunch_key: key.into(),
            task_assignments: vec![("t1".into(), start), ("t2".into(), start)],
            resource_key: "r1".into(),
            cost,
            reduced_cost: 0.0,
        }
    }

    #[test]
    fn registers_complete_initial_columns_in_the_bare_master() {
        let initial = column("seed", 0.0, 2.0);
        let mut context =
            BareBunchCompilationContext::new(problem(), vec![initial.clone()]).unwrap();
        let mut model = MetaModel::new("bare-bunch-context");

        context.register(&mut model).unwrap();

        assert_eq!(context.column_count(), 1);
        assert_eq!(context.active_columns().unwrap(), vec![initial]);
        let linear = model.try_to_linear_triad_model().unwrap();
        assert!(
            linear
                .basic
                .variables
                .iter()
                .any(|variable| variable.name() == "bunch_seed")
        );
        assert!(
            linear
                .basic
                .constraint_names
                .iter()
                .any(|name| name == "demand_t1")
        );
    }

    #[test]
    fn adds_a_policy_column_without_losing_complete_start_snapshot() {
        let seed = column("seed", 0.0, 3.0);
        let generated = column("generated", 2.0, 2.0);
        let mut context = BareBunchCompilationContext::new(problem(), vec![seed.clone()]).unwrap();
        let mut model = MetaModel::new("bare-bunch-context-add");
        context.register(&mut model).unwrap();
        context.registry().insert(generated.clone()).unwrap();
        let candidate = BunchEntry {
            id: BunchId::new(generated.bunch_key.clone()),
            index: 0,
            executor_id: ExecutorId::new(&generated.resource_key),
            task_indices: vec![0, 1],
            cost: generated.cost,
            iteration: 1,
            slot_index: None,
        };

        let added = context.add_columns(1, vec![candidate], &mut model).unwrap();

        assert_eq!(added, vec![1]);
        assert_eq!(
            context.active_columns().unwrap(),
            vec![seed, generated.clone()]
        );
        let linear = model.try_to_linear_triad_model().unwrap();
        let values = linear
            .basic
            .variables
            .iter()
            .map(|variable| {
                (
                    variable.name().to_string(),
                    f64::from(variable.name() == "bunch_generated"),
                )
            })
            .collect::<HashMap<_, _>>();
        let vector = linear
            .basic
            .variables
            .iter()
            .map(|variable| values[variable.name()])
            .collect::<Vec<_>>();

        assert_eq!(context.selected_columns(&vector).unwrap(), vec![generated]);
    }
}
