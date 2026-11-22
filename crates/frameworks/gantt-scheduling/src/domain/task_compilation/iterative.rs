//! 迭代任务编译 / Iterative task compilation
//!
//! 支持迭代列生成生命周期的编译模型，
//! 使用索引而非泛型任务类型，以简化接口。
//!
//! Compilation model supporting iterative column generation lifecycle,
//! using indices instead of generic task types to simplify the interface.

use std::collections::HashSet;
use std::sync::Arc;

use ospf_rust_core::model::MetaModel;
use ospf_rust_core::model::flatten::LinearMonomial;
use ospf_rust_core::symbol::expression_symbol::LinearExpressionSymbol;

use crate::GanttError;
use crate::GanttResult;
use crate::domain::task::Cost;
use crate::domain::task_compilation::adapter::{
    IndexedLinearExpressionSymbols1, extract_value, next_gantt_symbol_id, symbols_to_indexed_1d,
};

/// 添加的任务列 / Added task column
///
/// 代表一个任务-执行器对的列生成列。
/// Represents a task-executor pair column for column generation.
#[derive(Debug, Clone)]
pub struct AddedTaskColumn {
    /// 列索引 / Column index
    pub index: usize,
    /// 任务索引 / Task index
    pub task_index: usize,
    /// 执行器索引 / Executor index
    pub executor_index: usize,
    /// 所属迭代 / Iteration when added
    pub iteration: usize,
    /// x 变量模型索引 / x variable model index
    pub x_model_index: usize,
    /// 列成本 / Column cost
    pub cost: Cost<f64>,
}

/// 迭代任务编译 / Iterative task compilation
///
/// 使用索引的迭代任务编译模型，支持完整的列生成生命周期。
/// Iterative task compilation model using indices, supporting full column generation lifecycle.
#[derive(Clone)]
pub struct IterativeTaskCompilation {
    /// 任务数量 / Task count
    pub n_tasks: usize,
    /// 执行器数量 / Executor count
    pub n_executors: usize,
    /// 是否允许取消任务 / Whether task cancellation is enabled
    pub task_cancel_enabled: bool,
    /// 是否包含执行器空闲变量 / Whether executor leisure variables are included
    pub with_executor_leisure: bool,
    /// 注册模型的生命周期身份 / Lifecycle identity of the registered model
    pub model_identity: Option<u64>,

    /// 已添加的列 / Added columns
    pub columns: Vec<AddedTaskColumn>,
    /// 已移除的列索引 / Removed column indices
    pub removed_columns: HashSet<usize>,
    /// 列计数器 / Column counter
    pub column_counter: usize,

    /// y[task] 取消变量模型索引 / y[task] cancellation variable model indices
    pub y_indices: Vec<usize>,
    /// z[executor] 空闲变量模型索引 / z[executor] leisure variable model indices
    pub z_indices: Vec<usize>,

    // ---- 累积项源（Option C：分开存储，按需重建）----
    // Accumulated term sources (Option C: store separately, rebuild on demand)
    /// task_assignment[task] 项 / task_assignment terms per task
    pub task_assignment_terms: Vec<Vec<(usize, f64)>>,
    /// task_compilation[task] 项 / task_compilation terms per task
    pub task_compilation_terms: Vec<Vec<(usize, f64)>>,
    /// executor_compilation[executor] 项 / executor_compilation terms per executor
    pub executor_compilation_terms: Vec<Vec<(usize, f64)>>,

    /// 已固定的列索引 / Fixed column indices
    pub fixed_columns: HashSet<usize>,
}

impl std::fmt::Debug for IterativeTaskCompilation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IterativeTaskCompilation")
            .field("n_tasks", &self.n_tasks)
            .field("n_executors", &self.n_executors)
            .field("column_count", &self.columns.len())
            .field("removed_count", &self.removed_columns.len())
            .field("fixed_count", &self.fixed_columns.len())
            .finish()
    }
}

impl IterativeTaskCompilation {
    /// 创建迭代任务编译 / Create iterative task compilation
    pub fn new(
        n_tasks: usize,
        n_executors: usize,
        task_cancel_enabled: bool,
        with_executor_leisure: bool,
    ) -> Self {
        Self {
            n_tasks,
            n_executors,
            task_cancel_enabled,
            with_executor_leisure,
            model_identity: None,
            columns: Vec::new(),
            removed_columns: HashSet::new(),
            column_counter: 0,
            y_indices: Vec::new(),
            z_indices: Vec::new(),
            task_assignment_terms: vec![Vec::new(); n_tasks],
            task_compilation_terms: vec![Vec::new(); n_tasks],
            executor_compilation_terms: vec![Vec::new(); n_executors],
            fixed_columns: HashSet::new(),
        }
    }

    /// 注册初始模型 / Register initial model
    ///
    /// 注册 y[task] 取消变量和 z[executor] 空闲变量。
    /// Registers y[task] cancellation variables and z[executor] leisure variables.
    pub fn register(&mut self, model: &mut MetaModel<f64>) -> GanttResult<()> {
        if let Some(identity) = self.model_identity {
            if identity != model.model_identity() {
                return Err(self.cross_model_error(model));
            }
            return Ok(());
        }

        let mut next = self.clone();
        model.transaction(|model| {
            next.register_inner(model)?;
            next.model_identity = Some(model.model_identity());
            Ok::<(), GanttError>(())
        })?;
        *self = next;
        Ok(())
    }

    fn register_inner(&mut self, model: &mut MetaModel<f64>) -> GanttResult<()> {
        // 1. 注册 y[task] 取消变量
        if self.task_cancel_enabled {
            self.y_indices.clear();
            for ti in 0..self.n_tasks {
                let var_name = format!("y_{}", ti);
                let var_item = ospf_rust_core::variable::VariableItem::<
                    ospf_rust_core::variable::Binary,
                >::create(
                    ospf_rust_core::variable::VariableId::standalone(
                        next_gantt_symbol_id() as usize
                    ),
                    &var_name,
                );
                let model_idx =
                    model
                        .register_variable(var_item)
                        .map_err(|e| GanttError::Calculation {
                            message: format!("Failed to register variable {}: {:?}", var_name, e),
                        })?;
                self.y_indices.push(model_idx);
            }

            // 初始化 task_compilation_terms 的 y 项
            for ti in 0..self.n_tasks {
                self.task_compilation_terms[ti] = vec![(self.y_indices[ti], 1.0)];
            }
        }

        // 2. 注册 z[executor] 空闲变量
        if self.with_executor_leisure {
            self.z_indices.clear();
            for ei in 0..self.n_executors {
                let var_name = format!("z_{}", ei);
                let var_item = ospf_rust_core::variable::VariableItem::<
                    ospf_rust_core::variable::Binary,
                >::create(
                    ospf_rust_core::variable::VariableId::standalone(
                        next_gantt_symbol_id() as usize
                    ),
                    &var_name,
                );
                let model_idx =
                    model
                        .register_variable(var_item)
                        .map_err(|e| GanttError::Calculation {
                            message: format!("Failed to register variable {}: {:?}", var_name, e),
                        })?;
                self.z_indices.push(model_idx);
            }

            // 初始化 executor_compilation_terms 的 z 项
            for ei in 0..self.n_executors {
                self.executor_compilation_terms[ei] = vec![(self.z_indices[ei], 1.0)];
            }
        }

        Ok(())
    }

    /// 添加列 / Add columns
    ///
    /// 为新的任务-执行器对注册变量并更新中间表达式。
    /// Registers variables for new task-executor pairs and updates intermediate expressions.
    pub fn add_columns(
        &mut self,
        iteration: usize,
        new_pairs: Vec<(usize, usize, Cost<f64>)>,
        model: &mut MetaModel<f64>,
    ) -> GanttResult<Vec<AddedTaskColumn>> {
        self.ensure_model(model)?;
        let mut next = self.clone();
        let added =
            model.transaction(|model| next.add_columns_inner(iteration, new_pairs, model))?;
        *self = next;
        Ok(added)
    }

    fn add_columns_inner(
        &mut self,
        iteration: usize,
        new_pairs: Vec<(usize, usize, Cost<f64>)>,
        model: &mut MetaModel<f64>,
    ) -> GanttResult<Vec<AddedTaskColumn>> {
        // 整批预检，避免后续坏列使前列已注册。 / Validate the whole batch before any earlier column can be registered.
        for (task, executor, cost) in &new_pairs {
            if *task >= self.n_tasks
                || *executor >= self.n_executors
                || (cost.cost_sum.is_none() && !cost.items.is_empty())
                || cost.cost_sum.is_some_and(|value| !value.is_finite())
                || cost
                    .items
                    .iter()
                    .any(|item| item.cost_quantity.is_some_and(|value| !value.is_finite()))
            {
                return Err(GanttError::Calculation {
                    message: "任务列索引或成本非法 / invalid task-column indices or costs".into(),
                });
            }
        }
        let mut added_columns = Vec::new();
        let mut active_pairs = self
            .columns
            .iter()
            .filter(|column| !self.removed_columns.contains(&column.index))
            .map(|column| (column.task_index, column.executor_index))
            .collect::<HashSet<_>>();

        for (task_idx, executor_idx, cost) in new_pairs {
            // 同一批次也按首次出现去重。 / Deduplicate repeated pairs within one batch by first occurrence.
            if !active_pairs.insert((task_idx, executor_idx)) {
                continue;
            }

            // 注册 x 变量
            let var_name = format!("x_add_{}_{}_{}", iteration, task_idx, executor_idx);
            let var_item =
                ospf_rust_core::variable::VariableItem::<ospf_rust_core::variable::Binary>::create(
                    ospf_rust_core::variable::VariableId::standalone(
                        next_gantt_symbol_id() as usize
                    ),
                    &var_name,
                );
            let x_model_idx =
                model
                    .register_variable(var_item)
                    .map_err(|e| GanttError::Calculation {
                        message: format!("Failed to register variable {}: {:?}", var_name, e),
                    })?;

            let col_idx = self.column_counter;
            self.column_counter += 1;

            let column = AddedTaskColumn {
                index: col_idx,
                task_index: task_idx,
                executor_index: executor_idx,
                iteration,
                x_model_index: x_model_idx,
                cost,
            };
            self.columns.push(column.clone());

            // 更新项累积器
            if task_idx < self.task_assignment_terms.len() {
                self.task_assignment_terms[task_idx].push((x_model_idx, 1.0));
            }
            if task_idx < self.task_compilation_terms.len() {
                self.task_compilation_terms[task_idx].push((x_model_idx, 1.0));
            }
            if executor_idx < self.executor_compilation_terms.len() {
                self.executor_compilation_terms[executor_idx].push((x_model_idx, 1.0));
            }

            added_columns.push(column);
        }

        // 重建中间表达式
        self.rebuild_intermediate_symbols(model)?;

        Ok(added_columns)
    }

    /// 移除列 / Remove columns
    ///
    /// 原子退役列，固定旧变量为零、清理目标项并重建表达式。
    /// Atomically retire columns, fix old variables at zero, remove objective terms, and rebuild expressions.
    pub fn remove_columns(
        &mut self,
        column_indices: &[usize],
        model: &mut MetaModel<f64>,
    ) -> GanttResult<()> {
        self.ensure_model(model)?;
        let mut seen = HashSet::new();
        let mut columns = Vec::new();
        for &column_index in column_indices {
            if !seen.insert(column_index) {
                continue;
            }
            let column = self
                .columns
                .iter()
                .find(|column| column.index == column_index)
                .ok_or_else(|| GanttError::NotFound {
                    message: format!(
                        "任务编译列不存在 / task-compilation column does not exist: {column_index}"
                    ),
                })?;
            if self.removed_columns.contains(&column_index) {
                return Err(GanttError::Lifecycle {
                    message: format!(
                        "任务编译列已退休 / task-compilation column is already retired: {column_index}"
                    ),
                });
            }
            columns.push(column.clone());
        }
        if columns.is_empty() {
            return Ok(());
        }

        let variables = columns
            .iter()
            .map(|column| column.x_model_index)
            .collect::<HashSet<_>>();
        let mut next = self.clone();
        model.transaction(|model| {
            for &variable in &variables {
                model
                    .fix_variable_by_index(variable, 0.0)
                    .map_err(|error| GanttError::Calculation {
                        message: format!(
                            "Failed to retire task-compilation variable {variable}: {error:?}"
                        ),
                    })?;
            }
            model.remove_objective_terms(&variables);
            next.remove_column_terms(&columns);
            next.rebuild_intermediate_symbols(model)
        })?;
        *self = next;
        Ok(())
    }

    fn remove_column_terms(&mut self, columns: &[AddedTaskColumn]) {
        for column in columns {
            self.removed_columns.insert(column.index);
            self.fixed_columns.remove(&column.index);

            let x_idx = column.x_model_index;
            if column.task_index < self.task_assignment_terms.len() {
                self.task_assignment_terms[column.task_index].retain(|(idx, _)| *idx != x_idx);
            }
            if column.task_index < self.task_compilation_terms.len() {
                self.task_compilation_terms[column.task_index].retain(|(idx, _)| *idx != x_idx);
            }
            if column.executor_index < self.executor_compilation_terms.len() {
                self.executor_compilation_terms[column.executor_index]
                    .retain(|(idx, _)| *idx != x_idx);
            }
        }
    }

    /// 重建中间表达式 / Rebuild intermediate expressions
    ///
    /// 基于当前项累积器重建所有中间表达式符号。
    /// Rebuilds all intermediate expression symbols from current term accumulators.
    pub fn rebuild_intermediate_symbols(&mut self, model: &mut MetaModel<f64>) -> GanttResult<()> {
        self.ensure_model(model)?;
        // 重建 task_assignment_symbols
        let mut task_assignment_symbols = Vec::with_capacity(self.n_tasks);
        for ti in 0..self.n_tasks {
            let terms: Vec<LinearMonomial<f64>> = self.task_assignment_terms[ti]
                .iter()
                .map(|&(idx, coeff)| LinearMonomial::new(coeff, idx))
                .collect();
            let sym_id = next_gantt_symbol_id();
            let symbol = Arc::new(LinearExpressionSymbol::new(
                sym_id,
                &format!("task_assignment_{}", ti),
                terms,
                0.0,
            ));
            model
                .add_symbol(symbol.clone())
                .map_err(|e| GanttError::Calculation {
                    message: format!("Failed to rebuild task_assignment_{}: {:?}", ti, e),
                })?;
            task_assignment_symbols.push(symbol);
        }

        // 重建 task_compilation_symbols
        let mut task_compilation_symbols = Vec::with_capacity(self.n_tasks);
        for ti in 0..self.n_tasks {
            let terms: Vec<LinearMonomial<f64>> = self.task_compilation_terms[ti]
                .iter()
                .map(|&(idx, coeff)| LinearMonomial::new(coeff, idx))
                .collect();
            let sym_id = next_gantt_symbol_id();
            let symbol = Arc::new(LinearExpressionSymbol::new(
                sym_id,
                &format!("task_compilation_{}", ti),
                terms,
                0.0,
            ));
            model
                .add_symbol(symbol.clone())
                .map_err(|e| GanttError::Calculation {
                    message: format!("Failed to rebuild task_compilation_{}: {:?}", ti, e),
                })?;
            task_compilation_symbols.push(symbol);
        }

        // 重建 executor_compilation_symbols
        let mut executor_compilation_symbols = Vec::with_capacity(self.n_executors);
        for ei in 0..self.n_executors {
            let terms: Vec<LinearMonomial<f64>> = self.executor_compilation_terms[ei]
                .iter()
                .map(|&(idx, coeff)| LinearMonomial::new(coeff, idx))
                .collect();
            let sym_id = next_gantt_symbol_id();
            let symbol = Arc::new(LinearExpressionSymbol::new(
                sym_id,
                &format!("executor_compilation_{}", ei),
                terms,
                0.0,
            ));
            model
                .add_symbol(symbol.clone())
                .map_err(|e| GanttError::Calculation {
                    message: format!("Failed to rebuild executor_compilation_{}: {:?}", ei, e),
                })?;
            executor_compilation_symbols.push(symbol);
        }

        Ok(())
    }

    /// 刷新符号池 / Refresh symbol pool
    ///
    /// 重建中间表达式并返回最新的索引符号组合。
    /// Rebuilds intermediate expressions and returns the latest indexed symbol combinations.
    ///
    /// 用于约束层在列操作后获取最新的符号引用。
    /// Used by constraint layer to get latest symbol references after column operations.
    #[allow(clippy::type_complexity)]
    pub fn refresh_symbols(
        &mut self,
        model: &mut MetaModel<f64>,
    ) -> GanttResult<(
        Option<IndexedLinearExpressionSymbols1<usize>>,
        Option<IndexedLinearExpressionSymbols1<usize>>,
        Option<IndexedLinearExpressionSymbols1<usize>>,
    )> {
        self.rebuild_intermediate_symbols(model)?;
        Ok(self.active_symbols())
    }

    /// 替换符号池 / Replace symbol pool
    ///
    /// 强制重建所有中间表达式符号，替换现有符号池。
    /// Forces rebuild of all intermediate expression symbols, replacing the existing symbol pool.
    ///
    /// 用于完全重建场景（如 warm start 后）。
    /// Used for full rebuild scenarios (e.g., after warm start).
    pub fn replace_symbol_pool(&mut self, model: &mut MetaModel<f64>) -> GanttResult<()> {
        self.rebuild_intermediate_symbols(model)
    }

    /// 获取活跃符号 / Get active symbols
    ///
    /// 返回当前最新的索引符号组合（不触发重建）。
    /// Returns the latest indexed symbol combinations without triggering rebuild.
    ///
    /// 返回值为 (task_assignment, task_compilation, executor_compilation)。
    /// Return value is (task_assignment, task_compilation, executor_compilation).
    #[allow(clippy::type_complexity)]
    pub fn active_symbols(
        &self,
    ) -> (
        Option<IndexedLinearExpressionSymbols1<usize>>,
        Option<IndexedLinearExpressionSymbols1<usize>>,
        Option<IndexedLinearExpressionSymbols1<usize>>,
    ) {
        let task_keys: Vec<usize> = (0..self.n_tasks).collect();
        let executor_keys: Vec<usize> = (0..self.n_executors).collect();

        // 重建临时 Vec 用于构建索引（rebuild_intermediate_symbols 不保存符号到 self）
        // 从 term 累积器重建符号以构建索引
        let task_assignment_symbols: Vec<Arc<LinearExpressionSymbol<f64>>> = self
            .task_assignment_terms
            .iter()
            .enumerate()
            .map(|(ti, terms)| {
                let monomials: Vec<ospf_rust_core::model::flatten::LinearMonomial<f64>> = terms
                    .iter()
                    .map(|&(idx, coeff)| {
                        ospf_rust_core::model::flatten::LinearMonomial::new(coeff, idx)
                    })
                    .collect();
                Arc::new(LinearExpressionSymbol::new(
                    0, // placeholder ID
                    &format!("task_assignment_{}", ti),
                    monomials,
                    0.0,
                ))
            })
            .collect();

        let task_compilation_symbols: Vec<Arc<LinearExpressionSymbol<f64>>> = self
            .task_compilation_terms
            .iter()
            .enumerate()
            .map(|(ti, terms)| {
                let monomials: Vec<ospf_rust_core::model::flatten::LinearMonomial<f64>> = terms
                    .iter()
                    .map(|&(idx, coeff)| {
                        ospf_rust_core::model::flatten::LinearMonomial::new(coeff, idx)
                    })
                    .collect();
                Arc::new(LinearExpressionSymbol::new(
                    0,
                    &format!("task_compilation_{}", ti),
                    monomials,
                    0.0,
                ))
            })
            .collect();

        let executor_compilation_symbols: Vec<Arc<LinearExpressionSymbol<f64>>> = self
            .executor_compilation_terms
            .iter()
            .enumerate()
            .map(|(ei, terms)| {
                let monomials: Vec<ospf_rust_core::model::flatten::LinearMonomial<f64>> = terms
                    .iter()
                    .map(|&(idx, coeff)| {
                        ospf_rust_core::model::flatten::LinearMonomial::new(coeff, idx)
                    })
                    .collect();
                Arc::new(LinearExpressionSymbol::new(
                    0,
                    &format!("executor_compilation_{}", ei),
                    monomials,
                    0.0,
                ))
            })
            .collect();

        let task_assignment_indexed = if !task_assignment_symbols.is_empty() {
            Some(symbols_to_indexed_1d(
                "task_assignment",
                &task_keys,
                &task_assignment_symbols,
            ))
        } else {
            None
        };
        let task_compilation_indexed = if !task_compilation_symbols.is_empty() {
            Some(symbols_to_indexed_1d(
                "task_compilation",
                &task_keys,
                &task_compilation_symbols,
            ))
        } else {
            None
        };
        let executor_compilation_indexed = if !executor_compilation_symbols.is_empty() {
            Some(symbols_to_indexed_1d(
                "executor_compilation",
                &executor_keys,
                &executor_compilation_symbols,
            ))
        } else {
            None
        };

        (
            task_assignment_indexed,
            task_compilation_indexed,
            executor_compilation_indexed,
        )
    }

    /// 全局固定 / Globally fix
    ///
    /// 将指定列的选择变量固定为已选择（值为 1）。
    /// Fixes specified column selection variables to selected (value = 1).
    pub fn globally_fix(&mut self, column_indices: &HashSet<usize>) {
        for &idx in column_indices {
            self.fixed_columns.insert(idx);
        }
    }

    /// 局部固定 / Locally fix
    ///
    /// 将解值超过阈值的列标记为固定。
    /// Marks columns with solution value above threshold as fixed.
    pub fn locally_fix(&mut self, threshold: f64, solution: &[f64]) -> HashSet<usize> {
        let mut newly_fixed = HashSet::new();

        for col in &self.columns {
            if self.removed_columns.contains(&col.index) || self.fixed_columns.contains(&col.index)
            {
                continue;
            }

            if let Some(value) = extract_value(solution, col.x_model_index)
                && value >= threshold
            {
                self.fixed_columns.insert(col.index);
                newly_fixed.insert(col.index);
            }
        }

        newly_fixed
    }

    /// 刷新变量范围 / Flush variable ranges
    ///
    /// 清除固定集合，为下一轮迭代准备。
    /// Clears fixed set, preparing for next iteration.
    pub fn flush(&mut self) {
        self.fixed_columns.clear();
    }

    /// 提取已固定的列 / Extract fixed columns
    pub fn extract_fixed(&self, solution: &[f64]) -> HashSet<usize> {
        let mut fixed = HashSet::new();
        for col in &self.columns {
            if self.removed_columns.contains(&col.index) {
                continue;
            }
            if let Some(value) = extract_value(solution, col.x_model_index)
                && value > 0.5
            {
                fixed.insert(col.index);
            }
        }
        fixed
    }

    /// 提取保留的列 / Extract kept columns
    pub fn extract_kept(&self, solution: &[f64]) -> HashSet<usize> {
        let mut kept = HashSet::new();
        for col in &self.columns {
            if self.removed_columns.contains(&col.index) {
                continue;
            }
            if let Some(value) = extract_value(solution, col.x_model_index)
                && value > 1e-6
            {
                kept.insert(col.index);
            }
        }
        kept
    }

    /// 活跃列数量 / Active column count
    pub fn active_column_count(&self) -> usize {
        self.columns
            .iter()
            .filter(|column| !self.removed_columns.contains(&column.index))
            .count()
    }

    /// 获取每个任务的列 / Get columns per task
    pub fn columns_for_task(&self, task_index: usize) -> Vec<&AddedTaskColumn> {
        self.columns
            .iter()
            .filter(|c| c.task_index == task_index && !self.removed_columns.contains(&c.index))
            .collect()
    }

    /// 获取每个执行器的列 / Get columns per executor
    pub fn columns_for_executor(&self, executor_index: usize) -> Vec<&AddedTaskColumn> {
        self.columns
            .iter()
            .filter(|c| {
                c.executor_index == executor_index && !self.removed_columns.contains(&c.index)
            })
            .collect()
    }

    fn ensure_model(&self, model: &MetaModel<f64>) -> GanttResult<()> {
        match self.model_identity {
            Some(identity) if identity == model.model_identity() => Ok(()),
            Some(_) => Err(self.cross_model_error(model)),
            None => Err(GanttError::Lifecycle {
                message: "任务编译上下文必须先注册模型 / task-compilation context must be registered before mutating columns".into(),
            }),
        }
    }

    fn cross_model_error(&self, model: &MetaModel<f64>) -> GanttError {
        GanttError::Lifecycle {
            message: format!(
                "任务编译上下文不能跨模型使用 / task-compilation context cannot be reused with another model: registered={:?}, presented={}",
                self.model_identity,
                model.model_identity()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(test)]
    use crate::domain::task_compilation::adapter::with_test_gantt_symbol_ids;

    #[test]
    fn test_iterative_task_compilation_register() {
        let mut model = MetaModel::<f64>::new("test_iter_task_register");

        let mut compilation = IterativeTaskCompilation::new(
            3, // 3 tasks
            2, // 2 executors
            true, true,
        );
        compilation.register(&mut model).unwrap();

        assert_eq!(compilation.y_indices.len(), 3);
        assert_eq!(compilation.z_indices.len(), 2);
        assert_eq!(compilation.task_assignment_terms.len(), 3);
        assert_eq!(compilation.executor_compilation_terms.len(), 2);

        // y 项应在 task_compilation_terms 中
        for ti in 0..3 {
            assert_eq!(compilation.task_compilation_terms[ti].len(), 1);
            assert_eq!(
                compilation.task_compilation_terms[ti][0].0,
                compilation.y_indices[ti]
            );
        }

        // z 项应在 executor_compilation_terms 中
        for ei in 0..2 {
            assert_eq!(compilation.executor_compilation_terms[ei].len(), 1);
            assert_eq!(
                compilation.executor_compilation_terms[ei][0].0,
                compilation.z_indices[ei]
            );
        }
    }

    #[test]
    fn test_iterative_task_compilation_add_and_remove_columns() {
        let mut model = MetaModel::<f64>::new("test_iter_task_add_remove");

        let mut compilation = IterativeTaskCompilation::new(
            2, // 2 tasks
            1, // 1 executor
            false, false,
        );
        compilation.register(&mut model).unwrap();

        // 添加 2 个列
        let new_pairs = vec![
            (0, 0, Cost::empty()), // task 0 -> executor 0
            (1, 0, Cost::empty()), // task 1 -> executor 0
        ];
        let added = compilation.add_columns(0, new_pairs, &mut model).unwrap();
        assert_eq!(added.len(), 2);
        assert_eq!(compilation.active_column_count(), 2);

        // task 0 应有 y[0] + x[0,0] 两个项
        assert_eq!(compilation.task_assignment_terms[0].len(), 1); // 只有 x
        // executor 0 应有 z[0] + x[0,0] + x[1,0] 三个项 -> 没有 z
        assert_eq!(compilation.executor_compilation_terms[0].len(), 2); // 两个 x

        // 移除第 1 个列
        compilation
            .remove_columns(&[added[0].index], &mut model)
            .unwrap();
        assert_eq!(compilation.active_column_count(), 1);

        // task 0 应只剩 0 项（列被移除）
        assert_eq!(compilation.task_assignment_terms[0].len(), 0);
    }

    #[test]
    fn test_iterative_task_compilation_globally_fix() {
        let mut compilation = IterativeTaskCompilation::new(2, 1, false, false);

        let fixed: HashSet<usize> = [0, 2].into_iter().collect();
        compilation.globally_fix(&fixed);
        assert!(compilation.fixed_columns.contains(&0));
        assert!(compilation.fixed_columns.contains(&2));
        assert!(!compilation.fixed_columns.contains(&1));
    }

    #[test]
    fn test_iterative_task_compilation_dedup() {
        let mut model = MetaModel::<f64>::new("test_iter_task_dedup");

        let mut compilation = IterativeTaskCompilation::new(
            2, // 2 tasks
            1, // 1 executor
            false, false,
        );
        compilation.register(&mut model).unwrap();

        // 第一批列
        let pairs_1 = vec![
            (0, 0, Cost::empty()), // task 0 -> executor 0
        ];
        compilation.add_columns(0, pairs_1, &mut model).unwrap();

        // 重复列（应被去重）
        let pairs_2 = vec![
            (0, 0, Cost::empty()), // 同任务-执行器 → 去重
            (1, 0, Cost::empty()), // 不同任务 → 不去重
        ];
        let added = compilation.add_columns(1, pairs_2, &mut model).unwrap();

        // 只有束 1 的列被添加（束 0 的重复列被去重）
        assert_eq!(added.len(), 1);
        assert_eq!(compilation.active_column_count(), 2);

        let within_batch = compilation
            .add_columns(
                2,
                vec![
                    (0, 0, Cost::empty()),
                    (1, 0, Cost::empty()),
                    (1, 0, Cost::empty()),
                ],
                &mut model,
            )
            .unwrap();
        assert!(within_batch.is_empty());
        assert_eq!(compilation.active_column_count(), 2);
    }

    #[test]
    fn unknown_and_future_columns_are_rejected_without_retiring_future_additions() {
        let mut model = MetaModel::<f64>::new("test_iter_task_unknown_remove");
        let mut compilation = IterativeTaskCompilation::new(1, 1, false, false);
        compilation.register(&mut model).unwrap();

        assert!(matches!(
            compilation.remove_columns(&[0], &mut model),
            Err(GanttError::NotFound { .. })
        ));
        assert_eq!(compilation.active_column_count(), 0);

        let added = compilation
            .add_columns(0, vec![(0, 0, Cost::empty())], &mut model)
            .unwrap();
        assert_eq!(compilation.active_column_count(), 1);
        assert_eq!(
            compilation.extract_kept(&vec![1.0; added[0].x_model_index + 1]),
            HashSet::from([added[0].index])
        );

        assert!(matches!(
            compilation.remove_columns(&[999], &mut model),
            Err(GanttError::NotFound { .. })
        ));
        assert_eq!(compilation.active_column_count(), 1);
    }

    #[test]
    fn duplicate_pairs_within_one_batch_are_registered_once() {
        let mut model = MetaModel::<f64>::new("test_iter_task_batch_duplicate");
        let mut compilation = IterativeTaskCompilation::new(2, 2, false, false);
        compilation.register(&mut model).unwrap();

        let added = compilation
            .add_columns(
                0,
                vec![
                    (0, 0, Cost::empty()),
                    (0, 0, Cost::empty()),
                    (0, 1, Cost::empty()),
                ],
                &mut model,
            )
            .unwrap();
        assert_eq!(added.len(), 2);
        assert_eq!(compilation.active_column_count(), 2);
        assert_eq!(model.tokens().len(), 2);
    }

    #[test]
    fn retired_columns_are_rejected_and_readdition_uses_a_fresh_identity() {
        let mut model = MetaModel::<f64>::new("test_iter_task_retired_readd");
        let mut compilation = IterativeTaskCompilation::new(1, 1, false, false);
        compilation.register(&mut model).unwrap();

        let first = compilation
            .add_columns(0, vec![(0, 0, Cost::empty())], &mut model)
            .unwrap()
            .remove(0);
        compilation
            .remove_columns(&[first.index], &mut model)
            .unwrap();
        assert!(matches!(
            compilation.remove_columns(&[first.index], &mut model),
            Err(GanttError::Lifecycle { .. })
        ));

        let second = compilation
            .add_columns(1, vec![(0, 0, Cost::empty())], &mut model)
            .unwrap()
            .remove(0);
        assert_ne!(first.index, second.index);
        assert_ne!(first.x_model_index, second.x_model_index);
        assert_eq!(compilation.active_column_count(), 1);
        assert_eq!(
            compilation.extract_kept(&vec![1.0; second.x_model_index + 1]),
            HashSet::from([second.index])
        );
    }

    #[test]
    fn removal_fixes_the_variable_and_removes_its_objective_term() {
        use ospf_rust_core::model::ObjectiveCategory;
        use ospf_rust_core::variable::VariableRange;

        let mut model = MetaModel::<f64>::new("test_iter_task_remove_model");
        let mut compilation = IterativeTaskCompilation::new(1, 1, false, false);
        compilation.register(&mut model).unwrap();
        let column = compilation
            .add_columns(0, vec![(0, 0, Cost::empty())], &mut model)
            .unwrap()
            .remove(0);
        model.set_linear_objective(
            vec![5.0; column.x_model_index + 1],
            ObjectiveCategory::Minimum,
        );

        compilation
            .remove_columns(&[column.index], &mut model)
            .unwrap();
        assert_eq!(
            model.variable_range_by_index(column.x_model_index),
            Some(VariableRange::fixed(0.0))
        );
        let linear = model.try_to_linear_triad_model().unwrap();
        assert_eq!(linear.c.get(column.x_model_index).copied(), Some(0.0));
    }

    #[test]
    fn registration_is_idempotent_and_context_cannot_cross_models() {
        let mut first_model = MetaModel::<f64>::new("test_iter_task_owner_first");
        let mut second_model = MetaModel::<f64>::new("test_iter_task_owner_second");
        let mut compilation = IterativeTaskCompilation::new(1, 1, true, true);
        compilation.register(&mut first_model).unwrap();
        let token_count = first_model.tokens().len();
        compilation.register(&mut first_model).unwrap();
        assert_eq!(first_model.tokens().len(), token_count);
        assert!(compilation.register(&mut second_model).is_err());
        assert!(matches!(
            compilation.add_columns(0, vec![(0, 0, Cost::empty())], &mut second_model),
            Err(GanttError::Lifecycle { .. })
        ));
        assert_eq!(second_model.tokens().len(), 0);
        assert_eq!(compilation.active_column_count(), 0);
    }

    #[test]
    fn add_columns_rolls_back_model_and_context_after_mid_rebuild_failure() {
        let mut model = MetaModel::<f64>::new("test_iter_task_add_rollback");
        let mut compilation = IterativeTaskCompilation::new(1, 1, false, false);
        compilation.register(&mut model).unwrap();

        let base = 3_000_000_000_u64;
        model
            .add_symbol(Arc::new(LinearExpressionSymbol::<f64>::new(
                base + 2,
                "forced_collision",
                Vec::new(),
                0.0,
            )))
            .unwrap();
        let symbols_before = model.symbols().len();

        let result = with_test_gantt_symbol_ids([base, base + 1, base + 2, base + 3], || {
            compilation.add_columns(0, vec![(0, 0, Cost::empty())], &mut model)
        });
        assert!(matches!(result, Err(GanttError::Calculation { .. })));
        assert_eq!(model.tokens().len(), 0);
        assert_eq!(model.symbols().len(), symbols_before);
        assert!(compilation.columns.is_empty());
        assert!(compilation.removed_columns.is_empty());
        assert_eq!(compilation.column_counter, 0);

        let added = compilation
            .add_columns(0, vec![(0, 0, Cost::empty())], &mut model)
            .unwrap();
        assert_eq!(added.len(), 1);
        assert_eq!(compilation.active_column_count(), 1);
    }

    #[test]
    fn remove_columns_rolls_back_model_and_context_after_mid_rebuild_failure() {
        use ospf_rust_core::model::ObjectiveCategory;

        let mut model = MetaModel::<f64>::new("test_iter_task_remove_rollback");
        let mut compilation = IterativeTaskCompilation::new(1, 1, false, false);
        compilation.register(&mut model).unwrap();
        let column = compilation
            .add_columns(0, vec![(0, 0, Cost::empty())], &mut model)
            .unwrap()
            .remove(0);

        let variable_range_before = model.variable_range_by_index(column.x_model_index);
        let task_assignment_before = compilation.task_assignment_terms.clone();
        let task_compilation_before = compilation.task_compilation_terms.clone();
        let executor_compilation_before = compilation.executor_compilation_terms.clone();
        let tokens_before = model.tokens().len();
        model.set_linear_objective(
            vec![5.0; column.x_model_index + 1],
            ObjectiveCategory::Minimum,
        );

        let base = 3_500_000_000_u64;
        model
            .add_symbol(Arc::new(LinearExpressionSymbol::<f64>::new(
                base + 1,
                "forced_remove_collision",
                Vec::new(),
                0.0,
            )))
            .unwrap();
        let symbols_before = model.symbols().len();

        // 第一次符号重建成功、第二次冲突，验证模型与上下文整体回滚。
        // The first symbol rebuild succeeds and the second conflicts, proving atomic rollback.
        let result = with_test_gantt_symbol_ids([base, base + 1], || {
            compilation.remove_columns(&[column.index], &mut model)
        });
        assert!(matches!(result, Err(GanttError::Calculation { .. })));
        assert_eq!(
            model.variable_range_by_index(column.x_model_index),
            variable_range_before
        );
        assert_eq!(model.tokens().len(), tokens_before);
        assert_eq!(model.symbols().len(), symbols_before);
        assert_eq!(compilation.active_column_count(), 1);
        assert!(compilation.removed_columns.is_empty());
        assert_eq!(compilation.column_counter, column.index + 1);
        assert_eq!(compilation.task_assignment_terms, task_assignment_before);
        assert_eq!(compilation.task_compilation_terms, task_compilation_before);
        assert_eq!(
            compilation.executor_compilation_terms,
            executor_compilation_before
        );
        assert_eq!(
            compilation.extract_kept(&vec![1.0; column.x_model_index + 1]),
            HashSet::from([column.index])
        );
        let linear = model.try_to_linear_triad_model().unwrap();
        assert_eq!(linear.c.get(column.x_model_index).copied(), Some(5.0));
    }
}
