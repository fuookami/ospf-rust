//! 有限任务候选的原始快照与成员准备 / Source snapshots and member preparation for finite task candidates.

use crate::domain::bunch_compilation::bare_model::{
    BunchReportValidationError, validate_compiled_report_identity_values,
    validate_compiled_report_values,
};
use crate::domain::bunch_compilation::finite_candidate::{
    FiniteBunchColumn, FiniteBunchError, FiniteBunchNumber, FiniteBunchProblem, FiniteBunchRow,
    FiniteBunchStructure, FiniteTaskMode, PreparedFiniteBunch, compile_finite_bunch,
    finite_column_flags, prepare_finite_candidates, register_finite_structure,
    task_completion_levels, validate_finite_bunch_selection,
};
use crate::domain::task_compilation::objective::TaskCompilationObjective;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Zero;
use ospf_rust_core::model::{ConstraintRelation, MetaModel};
use ospf_rust_core::solver::SolveReport;
use std::cmp::Ordering;

/// 有限任务候选目标 / Objective for a finite task-candidate model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FiniteTaskObjective {
    /// 最小化完成时间层级 / Minimize the makespan rank.
    Rank,
    /// 最小化完成时间和列费用 / Minimize makespan plus column cost.
    MakespanCost,
}

impl From<TaskCompilationObjective> for FiniteTaskObjective {
    fn from(objective: TaskCompilationObjective) -> Self {
        match objective {
            TaskCompilationObjective::Rank => Self::Rank,
            TaskCompilationObjective::MakespanCost => Self::MakespanCost,
        }
    }
}

/// 原始任务列，保留每个成员的资源和数值身份 / Source task column retaining each member's resource and numeric identity.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteTaskColumn {
    /// 列身份 / Column identity.
    pub key: String,
    /// 任务、资源与开始时间，保持输入顺序 / Task, resource and start in input order.
    pub assignments: Vec<(String, String, FiniteBunchNumber)>,
    /// 列费用 / Column cost.
    pub cost: FiniteBunchNumber,
    /// 缩减费用 / Reduced cost.
    pub reduced_cost: FiniteBunchNumber,
}

/// 已验证的原始任务列和成员 / Validated source task columns and members.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedFiniteTask {
    columns: Vec<FiniteTaskColumn>,
    inner: PreparedFiniteBunch,
    objective: FiniteTaskObjective,
}

impl PreparedFiniteTask {
    /// 读取原始列快照 / Read source-column snapshots.
    pub fn columns(&self) -> &[FiniteTaskColumn] {
        &self.columns
    }

    /// 读取已验证的成员和问题 / Read validated members and problem.
    pub fn members(&self) -> &PreparedFiniteBunch {
        &self.inner
    }

    /// 读取目标口径 / Read the objective mode.
    pub fn objective(&self) -> FiniteTaskObjective {
        self.objective
    }
}

/// 按旧有限任务列合同验证输入 / Validate inputs against the legacy finite-task contract.
pub fn prepare_finite_task(
    problem: FiniteBunchProblem,
    columns: Vec<FiniteTaskColumn>,
    columns_shape_valid: bool,
    max_work: u64,
    objective: FiniteTaskObjective,
) -> Result<PreparedFiniteTask, FiniteBunchError> {
    let resources = columns
        .iter()
        .map(|column| {
            column
                .assignments
                .iter()
                .map(|(_, resource, _)| resource.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let synthetic = columns
        .iter()
        .map(|column| FiniteBunchColumn {
            key: column.key.clone(),
            assignments: column
                .assignments
                .iter()
                .map(|(task, _, start)| (task.clone(), start.clone()))
                .collect(),
            resource: String::new(),
            cost: column.cost.clone(),
            reduced_cost: column.reduced_cost.clone(),
        })
        .collect();
    let mode = match objective {
        FiniteTaskObjective::Rank => FiniteTaskMode::Rank,
        FiniteTaskObjective::MakespanCost => FiniteTaskMode::MakespanCost,
    };
    let inner = prepare_finite_candidates(
        problem,
        synthetic,
        Some((&resources, mode)),
        columns_shape_valid,
        max_work,
    )?;
    Ok(PreparedFiniteTask {
        columns,
        inner,
        objective,
    })
}

/// 保留原始完成时间层级的任务列模型 / Task-column model retaining source completion levels.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteTaskStructure {
    /// 成员和层级变量的精确目标与约束 / Exact objective and rows for members and levels.
    pub model: FiniteBunchStructure,
    /// 按原始数值次序排列的正完成时间 / Positive completion times in source numeric order.
    pub levels: Vec<FiniteBunchNumber>,
}

/// 编译任务恰好覆盖和完成时间层级 / Compile exact task coverage and completion levels.
pub fn compile_finite_task(prepared: &PreparedFiniteTask) -> FiniteTaskStructure {
    let inner = prepared.members();
    let mut model = compile_finite_bunch(inner);
    for row in &mut model.rows {
        if row.name.starts_with("finite_coverage_") {
            row.relation = ConstraintRelation::Equal;
        }
    }
    if prepared.objective == FiniteTaskObjective::Rank {
        model.objective.fill(BigRational::zero());
    }
    let levels = task_completion_levels(inner);
    let first_level = model.objective.len();
    let one = BigRational::from_integer(BigInt::from(1));
    let zero = BigRational::zero();
    let mut previous = zero.clone();
    for level in &levels {
        let current = level.rational().expect("validated finite completion time");
        model.objective.push(match prepared.objective {
            FiniteTaskObjective::Rank => one.clone(),
            FiniteTaskObjective::MakespanCost => &current - &previous,
        });
        previous = current;
    }
    let zero_time = FiniteBunchNumber::Integer(BigInt::zero());
    for (index, member) in inner.members().iter().enumerate() {
        if member.task_index.is_some() && member.end.compare(&zero_time) == Ordering::Greater {
            let level = levels
                .binary_search_by(|value| value.compare(&member.end))
                .expect("completion level is derived from each member");
            model.rows.push(FiniteBunchRow {
                name: format!("finite_finish_{index}"),
                terms: vec![(index, one.clone()), (first_level + level, -&one)],
                relation: ConstraintRelation::LessEqual,
                rhs: zero.clone(),
            });
        }
    }
    for level in 1..levels.len() {
        model.rows.push(FiniteBunchRow {
            name: format!("finite_level_prefix_{level}"),
            terms: vec![
                (first_level + level, one.clone()),
                (first_level + level - 1, -&one),
            ],
            relation: ConstraintRelation::LessEqual,
            rhs: zero.clone(),
        });
    }
    FiniteTaskStructure { model, levels }
}

/// 注册任务列及完成时间层级的 Rust 模型 / Register the Rust task-column and completion-level model.
pub fn register_finite_task(
    model: &mut MetaModel<f64>,
    prepared: &PreparedFiniteTask,
) -> Result<FiniteTaskStructure, FiniteBunchError> {
    let structure = compile_finite_task(prepared);
    register_finite_structure(model, &structure.model, "minimize_finite_task")?;
    Ok(structure)
}

/// 原始任务列选择及完成时间 / Source task-column selection and completion time.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteTaskSelection {
    /// 按输入顺序排列的选中列下标 / Selected column indices in input order.
    pub column_indices: Vec<usize>,
    /// 保留原始整数或浮点类型的完成时间 / Completion time retaining its source numeric type.
    pub makespan: FiniteBunchNumber,
}

/// 用原始时间、容量和层级复核任务列选择 / Validate a task selection against source time, capacity and levels.
pub fn validate_finite_task_selection(
    prepared: &PreparedFiniteTask,
    selected: &[bool],
    level_flags: &[bool],
) -> Result<FiniteTaskSelection, BunchReportValidationError> {
    let inner = prepared.members();
    let selection = validate_finite_bunch_selection(inner, selected).map_err(|_| {
        BunchReportValidationError::InvalidSourceSelection(
            "finite task selection violates the source-domain contract".into(),
        )
    })?;
    let chosen = inner
        .members()
        .iter()
        .filter(|member| member.task_index.is_some() && selected[member.column_index])
        .collect::<Vec<_>>();
    if (0..inner.problem().tasks.len()).any(|task| {
        chosen
            .iter()
            .filter(|member| member.task_index == Some(task))
            .count()
            != 1
    }) {
        return Err(BunchReportValidationError::InvalidSourceSelection(
            "task must be covered exactly once".into(),
        ));
    }
    let levels = task_completion_levels(inner);
    if level_flags.len() != levels.len()
        || level_flags
            .iter()
            .enumerate()
            .skip(1)
            .any(|(index, flag)| *flag && !level_flags[index - 1])
    {
        return Err(BunchReportValidationError::InvalidSourceSelection(
            "makespan levels are invalid".into(),
        ));
    }
    let makespan = chosen
        .iter()
        .map(|member| member.end.clone())
        .reduce(|left, right| {
            if left.compare(&right) == Ordering::Less {
                right
            } else {
                left
            }
        })
        .unwrap_or_else(|| FiniteBunchNumber::Integer(BigInt::zero()));
    let active_level = level_flags
        .iter()
        .rposition(|flag| *flag)
        .map(|index| levels[index].clone())
        .unwrap_or_else(|| FiniteBunchNumber::Integer(BigInt::zero()));
    if makespan.compare(&active_level) == Ordering::Greater {
        return Err(BunchReportValidationError::InvalidSourceSelection(
            "makespan level is too low".into(),
        ));
    }
    if prepared.objective == FiniteTaskObjective::MakespanCost
        && makespan.compare(&active_level) != Ordering::Equal
    {
        return Err(BunchReportValidationError::InvalidSourceSelection(
            "makespan-plus-column-cost objective differs".into(),
        ));
    }
    Ok(FiniteTaskSelection {
        column_indices: selection.column_indices,
        makespan,
    })
}

/// 校验任务列报告并从不可变原始快照恢复选择 / Validate a task report and recover its immutable source selection.
pub fn recover_finite_task_report(
    prepared: &PreparedFiniteTask,
    report: &SolveReport<f64, u64>,
) -> Result<FiniteTaskSelection, BunchReportValidationError> {
    let mut model = MetaModel::new(&format!(
        "task_finite_{}",
        prepared.members().problem().name
    ));
    let structure = register_finite_task(&mut model, prepared).map_err(|error| {
        BunchReportValidationError::InvalidReport(format!(
            "finite task model cannot be reconstructed: {error:?}"
        ))
    })?;
    let values = validate_compiled_report_identity_values(&model, report)?;
    let selected = finite_column_flags(prepared.members(), &values)?;
    let first_level = prepared.members().members().len();
    let mut level_flags = Vec::with_capacity(structure.levels.len());
    for level in 0..structure.levels.len() {
        let value = values
            .get(&format!("finite_member_{}", first_level + level))
            .copied()
            .ok_or_else(|| {
                BunchReportValidationError::InvalidSolution(format!(
                    "finite task level {level} is missing"
                ))
            })?;
        if value.abs().min((value - 1.0).abs()) > 1e-7 {
            return Err(BunchReportValidationError::InvalidSolution(format!(
                "finite task level {level} is not binary"
            )));
        }
        level_flags.push(value > 0.5);
    }
    let selection = validate_finite_task_selection(prepared, &selected, &level_flags)?;
    validate_compiled_report_values(&model, report)?;
    Ok(selection)
}

#[cfg(test)]
mod tests {
    use num_bigint::BigInt;

    use super::*;
    use crate::domain::bunch_compilation::finite_candidate::{
        FiniteBunchResource, FiniteBunchTask,
    };

    fn number(value: i64) -> FiniteBunchNumber {
        FiniteBunchNumber::Integer(BigInt::from(value))
    }

    fn problem() -> FiniteBunchProblem {
        FiniteBunchProblem {
            name: "task-finite".into(),
            tasks: vec![FiniteBunchTask {
                key: "a".into(),
                fixed: true,
                duration: FiniteBunchNumber::Float(0.5),
                earliest_start: number(0),
                deadline: FiniteBunchNumber::Float(f64::INFINITY),
                requirements: Vec::new(),
            }],
            resources: vec![
                FiniteBunchResource {
                    key: "r".into(),
                    capacity: number(1),
                    availability: Vec::new(),
                    capacities: Vec::new(),
                },
                FiniteBunchResource {
                    key: "s".into(),
                    capacity: number(1),
                    availability: Vec::new(),
                    capacities: Vec::new(),
                },
            ],
            precedences: Vec::new(),
            horizon: FiniteBunchNumber::Float(f64::INFINITY),
        }
    }

    fn column(assignments: Vec<(&str, &str, FiniteBunchNumber)>) -> FiniteTaskColumn {
        FiniteTaskColumn {
            key: "column".into(),
            assignments: assignments
                .into_iter()
                .map(|(task, resource, start)| (task.into(), resource.into(), start))
                .collect(),
            cost: number(0),
            reduced_cost: number(0),
        }
    }

    #[test]
    fn rank_preserves_repeated_tasks_and_exact_integer_inputs() {
        let large = FiniteBunchNumber::Integer((BigInt::from(1) << 53) + 1);
        let mut input = problem();
        input.tasks[0].duration = number(0);
        let mut candidate = column(vec![("a", "r", large.clone()), ("a", "s", number(0))]);
        candidate.cost = FiniteBunchNumber::Integer(BigInt::from(1) << 2000);
        let prepared = prepare_finite_task(
            input,
            vec![candidate.clone()],
            true,
            500_000,
            FiniteTaskObjective::Rank,
        )
        .unwrap();
        assert_eq!(prepared.columns(), &[candidate]);
        assert_eq!(prepared.members().groups(), &[vec![0, 1]]);
        assert_eq!(prepared.members().members()[0].start, large);
    }

    #[test]
    fn makespan_cost_merges_distinct_resources_but_rejects_duplicate_assignments() {
        let candidate = column(vec![("a", "r", number(0)), ("a", "s", number(0))]);
        let prepared = prepare_finite_task(
            problem(),
            vec![candidate],
            true,
            500_000,
            FiniteTaskObjective::MakespanCost,
        )
        .unwrap();
        assert_eq!(prepared.members().groups(), &[vec![0]]);
        assert_eq!(prepared.members().members()[0].requirements.len(), 2);
        let duplicate = column(vec![("a", "r", number(0)), ("a", "r", number(0))]);
        assert_eq!(
            prepare_finite_task(
                problem(),
                vec![duplicate],
                true,
                500_000,
                FiniteTaskObjective::MakespanCost,
            ),
            Err(FiniteBunchError::DuplicateTaskResource)
        );
    }

    #[test]
    fn task_activity_budget_counts_makespan_levels_before_model_creation() {
        let mut input = problem();
        input.resources.truncate(1);
        let candidate = column(vec![("a", "r", number(0))]);
        assert_eq!(
            prepare_finite_task(
                input.clone(),
                vec![candidate.clone()],
                true,
                66,
                FiniteTaskObjective::Rank,
            ),
            Err(FiniteBunchError::ResourceExhausted)
        );
        assert!(
            prepare_finite_task(input, vec![candidate], true, 67, FiniteTaskObjective::Rank)
                .is_ok()
        );
    }

    #[test]
    fn rank_model_uses_exact_time_order_and_exactly_once_coverage() {
        let mut input = problem();
        input.tasks[0].duration = number(0);
        let large: BigInt = BigInt::from(1) << 53;
        let mut early = column(vec![("a", "r", FiniteBunchNumber::Integer(large.clone()))]);
        let mut late = column(vec![("a", "r", FiniteBunchNumber::Integer(&large + 1))]);
        early.key = "early".into();
        late.key = "late".into();
        early.cost = FiniteBunchNumber::Integer(BigInt::from(1) << 2000);
        let prepared = prepare_finite_task(
            input,
            vec![early, late],
            true,
            500_000,
            FiniteTaskObjective::Rank,
        )
        .unwrap();
        let structure = compile_finite_task(&prepared);
        assert_eq!(structure.levels.len(), 2);
        assert_eq!(
            structure.levels[0],
            FiniteBunchNumber::Integer(large.clone())
        );
        assert_eq!(
            structure.levels[1],
            FiniteBunchNumber::Integer(large.clone() + 1)
        );
        assert_eq!(
            structure.model.objective,
            vec![
                BigRational::zero(),
                BigRational::zero(),
                BigRational::from_integer(BigInt::from(1)),
                BigRational::from_integer(BigInt::from(1)),
            ]
        );
        let coverage = structure
            .model
            .rows
            .iter()
            .find(|row| row.name == "finite_coverage_0")
            .unwrap();
        assert_eq!(coverage.relation, ConstraintRelation::Equal);
        assert_eq!(coverage.terms.len(), 2);
        assert!(
            structure
                .model
                .rows
                .iter()
                .any(|row| row.name == "finite_level_prefix_1")
        );
        register_finite_task(&mut MetaModel::new("rank"), &prepared).unwrap();
        let selected =
            validate_finite_task_selection(&prepared, &[true, false], &[true, true]).unwrap();
        assert_eq!(selected.column_indices, vec![0]);
        assert_eq!(selected.makespan, FiniteBunchNumber::Integer(large));
        assert!(matches!(
            validate_finite_task_selection(&prepared, &[true, true], &[true, true]),
            Err(BunchReportValidationError::InvalidSourceSelection(message))
                if message.contains("exactly once")
        ));
        assert!(matches!(
            validate_finite_task_selection(&prepared, &[true, false], &[false, true]),
            Err(BunchReportValidationError::InvalidSourceSelection(message))
                if message.contains("levels are invalid")
        ));
    }

    #[cfg(feature = "scip")]
    #[test]
    fn makespan_cost_model_chooses_the_lower_total_cost() {
        let mut input = problem();
        input.tasks[0].duration = number(1);
        let mut early = column(vec![("a", "r", number(0))]);
        let mut late = column(vec![("a", "r", number(4))]);
        early.key = "early".into();
        early.cost = number(10);
        late.key = "late".into();
        late.cost = number(1);
        let prepared = prepare_finite_task(
            input,
            vec![early, late],
            true,
            500_000,
            FiniteTaskObjective::MakespanCost,
        )
        .unwrap();
        let mut model = MetaModel::new("task_finite_task-finite");
        register_finite_task(&mut model, &prepared).unwrap();
        let linear = model.try_to_linear_triad_model().unwrap();
        let report = ospf_rust_core_plugin_scip::SCIPSolver::with_config(
            ospf_rust_core_plugin_scip::SCIPConfig::new().with_output(false),
        )
        .solve_linear_report(&linear)
        .unwrap();
        let report: SolveReport<f64, u64> =
            serde_json::from_str(&serde_json::to_string(&report).unwrap()).unwrap();
        let solution = report.solution.as_ref().unwrap();
        assert_eq!(solution.values, vec![0.0, 1.0, 1.0, 1.0]);
        assert_eq!(solution.objective_value, Some(6.0));
        let selection = recover_finite_task_report(&prepared, &report).unwrap();
        assert_eq!(selection.column_indices, vec![1]);
        assert_eq!(selection.makespan, number(5));
        assert!(matches!(
            validate_finite_task_selection(&prepared, &[true, false], &[true, true]),
            Err(BunchReportValidationError::InvalidSourceSelection(message))
                if message.contains("objective differs")
        ));
    }
}
