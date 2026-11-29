//! 裸值束编组模型 / Bare bunch-compilation model.
//!
//! 覆盖模式、容量窗口、开始桥接、互斥行和目标都在 Rust 中生成。
//! Coverage modes, capacity windows, start bridges, exclusivity rows and the
//! objective are all generated in Rust.

use std::collections::{BTreeMap, HashMap, HashSet};

use ospf_rust_core::model::{ConstraintRelation, LinearObjectiveInput, MetaModel};
use ospf_rust_core::solver::{
    ProblemStatus, SolveReport, evaluate_linear_solution, linear_model_fingerprint,
    linear_model_mapping,
};
use ospf_rust_core::variable::{Binary, Continuous, VariableRange};

use crate::domain::bare_compilation::{
    BareCompilationError, BareSchedulingProblem, ColumnFeasibilityPolicy, CompilationConstraintRow,
    CompilationVariableKind, CompilationVariableSpec, event_windows, overlaps, python_general,
    starts_are_close,
};

const START_TOLERANCE: f64 = 1e-9;

/// 束编组列快照 / Bunch-column snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BunchCompilationColumn {
    pub bunch_key: String,
    pub task_assignments: Vec<(String, f64)>,
    pub resource_key: String,
    pub cost: f64,
    pub reduced_cost: f64,
}

/// 一个任务覆盖模式 / One task coverage mode.
#[derive(Clone, Debug, Eq, PartialEq)]
struct CoverMode {
    start_time_bits: u64,
    resource_key: String,
    members: Vec<(usize, String)>,
}

impl CoverMode {
    fn start_time(&self) -> f64 {
        f64::from_bits(self.start_time_bits)
    }
}

/// 一次完整束编组结构 / One complete bunch-compilation structure.
#[derive(Clone, Debug, PartialEq)]
pub struct BunchCompilationStructure {
    pub variables: Vec<CompilationVariableSpec>,
    pub rows: Vec<CompilationConstraintRow>,
    pub capacity_windows: BTreeMap<String, Vec<(f64, f64)>>,
}

/// 一次束列求解的模型变量快照 / Variable snapshot for one bunch-column solve.
///
/// 求解器只消费原始列，恢复后的排程与目标可由同一模型快照重建。
/// The solver consumes only source columns; the recovered schedule and objective
/// can be rebuilt from this single model snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BunchCompilationSolve {
    pub columns: Vec<BunchCompilationColumn>,
    pub values: BTreeMap<String, f64>,
    pub recovered: crate::domain::bare_recovery::BareScheduleRecovery,
}

/// 编译值与列快照之间的时间桥 / Time bridge between compiled values and source columns.
#[derive(Clone, Debug, PartialEq)]
pub struct BunchCompilationSelection {
    pub columns: Vec<BunchCompilationColumn>,
}

/// 报告与当前束编组源模型不一致 / The report does not belong to the current bunch source model.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BunchReportValidationError {
    /// 报告自身违反统一报告合同 / The report violates its unified-report contract.
    InvalidReport(String),
    /// 报告模型身份与当前源模型快照不一致 / The report model identity differs from the current source snapshot.
    ModelMismatch,
    /// 报告没有 incumbent / The report has no incumbent.
    MissingSolution,
    /// 报告解向量无法独立重新验证 / The reported vector cannot be independently revalidated.
    InvalidSolution(String),
    /// 解向量不满足源领域合同 / The selection violates the source-domain contract.
    InvalidSourceSelection(String),
}

impl std::fmt::Display for BunchReportValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidReport(message) => {
                write!(formatter, "invalid bunch solve report: {message}")
            }
            Self::ModelMismatch => {
                formatter.write_str("bunch solve report does not match the current source model")
            }
            Self::MissingSolution => formatter.write_str("bunch solve report has no incumbent"),
            Self::InvalidSolution(message) => {
                write!(formatter, "invalid bunch solve solution: {message}")
            }
            Self::InvalidSourceSelection(message) => {
                write!(formatter, "invalid source-domain selection: {message}")
            }
        }
    }
}

impl std::error::Error for BunchReportValidationError {}

/// 独立校验报告属于当前束编组源模型并返回领域变量值 /
/// Independently validate a report against the current bunch source model and
/// return domain variable values.
///
/// 除统一报告不变量外，该函数同时绑定模型指纹、逐列变量映射、稳定变量值、
/// 变量界、约束、目标值和非有限值。业务恢复只能消费这里返回的值。
/// In addition to unified-report invariants, this gate binds the model
/// fingerprint, column mapping, stable values, bounds, rows, objective and
/// finiteness. Domain recovery may consume only the vector returned here.
pub fn validate_report_values(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
    report: &SolveReport<f64, u64>,
) -> Result<BTreeMap<String, f64>, BunchReportValidationError> {
    validate_report_values_with_policy(
        problem,
        columns,
        report,
        ColumnFeasibilityPolicy::BlockInfeasible,
    )
}

/// 按指定列可行性合同复核报告 / Validate a report against the specified column-feasibility contract.
pub fn validate_report_values_with_policy(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
    report: &SolveReport<f64, u64>,
    policy: ColumnFeasibilityPolicy,
) -> Result<BTreeMap<String, f64>, BunchReportValidationError> {
    report
        .validate()
        .map_err(|error| BunchReportValidationError::InvalidReport(error.to_string()))?;

    let model_name = format!("bunch_cg_{}", problem.name);
    let mut model = MetaModel::new(&model_name);
    register_model_with_policy(&mut model, problem, columns, policy)
        .map_err(|error| BunchReportValidationError::InvalidReport(error.to_string()))?;
    validate_compiled_report_values(&model, report)
}

/// 校验报告与已重建线性模型的一致性 / Validate a report against a reconstructed linear model.
pub(crate) fn validate_compiled_report_values(
    model: &MetaModel<f64>,
    report: &SolveReport<f64, u64>,
) -> Result<BTreeMap<String, f64>, BunchReportValidationError> {
    validate_compiled_report(model, report, true)
}

/// 校验报告身份、解向量和目标，不提前判定领域可行性。 /
/// Validate report identity, values and objective before domain feasibility.
pub(crate) fn validate_compiled_report_identity_values(
    model: &MetaModel<f64>,
    report: &SolveReport<f64, u64>,
) -> Result<BTreeMap<String, f64>, BunchReportValidationError> {
    validate_compiled_report(model, report, false)
}

fn validate_compiled_report(
    model: &MetaModel<f64>,
    report: &SolveReport<f64, u64>,
    check_feasibility: bool,
) -> Result<BTreeMap<String, f64>, BunchReportValidationError> {
    report
        .validate()
        .map_err(|error| BunchReportValidationError::InvalidReport(error.to_string()))?;
    let linear = model
        .try_to_linear_triad_model()
        .map_err(|error| BunchReportValidationError::InvalidReport(error.to_string()))?;
    let expected_fingerprint = linear_model_fingerprint(&linear)
        .map_err(|error| BunchReportValidationError::InvalidReport(error.to_string()))?;
    let expected_mapping = linear_model_mapping(&linear)
        .map_err(|error| BunchReportValidationError::InvalidReport(error.to_string()))?;
    if report.fingerprints.model.as_ref() != Some(&expected_fingerprint)
        || report.model_mapping.as_ref() != Some(&expected_mapping)
    {
        return Err(BunchReportValidationError::ModelMismatch);
    }

    let solution = report
        .solution
        .as_ref()
        .ok_or(BunchReportValidationError::MissingSolution)?;
    if solution.values.len() != linear.num_variables()
        || solution.stable_values.len() != linear.num_variables()
        || solution.values.iter().any(|value| !value.is_finite())
    {
        return Err(BunchReportValidationError::InvalidSolution(
            "solution dimension or finiteness differs from the current model".into(),
        ));
    }
    for (index, value) in solution.values.iter().copied().enumerate() {
        let stable = expected_mapping
            .variables_by_column
            .get(index)
            .and_then(|variable| solution.stable_values.get(variable))
            .copied()
            .filter(|stable| stable.to_bits() == value.to_bits())
            .ok_or_else(|| {
                BunchReportValidationError::InvalidSolution(format!(
                    "stable value differs from solver column {index}"
                ))
            })?;
        if !stable.is_finite() {
            return Err(BunchReportValidationError::InvalidSolution(format!(
                "stable value differs from solver column {index}"
            )));
        }
    }

    if check_feasibility {
        let diagnostics = evaluate_linear_solution(&linear, &solution.values, 1e-7)
            .map_err(|error| BunchReportValidationError::InvalidSolution(error.to_string()))?;
        if diagnostics
            .variable_bound_evaluations
            .iter()
            .any(|evaluation| !evaluation.satisfied)
            || diagnostics
                .constraint_evaluations
                .iter()
                .any(|evaluation| !evaluation.satisfied)
        {
            return Err(BunchReportValidationError::InvalidSolution(
                "independent bounds or constraints evaluation failed".into(),
            ));
        }
    }

    let objective = solution
        .values
        .iter()
        .zip(&linear.c)
        .try_fold(0.0, |sum, (value, coefficient)| {
            let next = sum + coefficient * value;
            next.is_finite().then_some(next)
        })
        .ok_or_else(|| {
            BunchReportValidationError::InvalidSolution("objective evaluation is non-finite".into())
        })?;
    let reported = solution
        .objective_value
        .or(solution.objective)
        .ok_or_else(|| {
            BunchReportValidationError::InvalidSolution("reported objective is missing".into())
        })?;
    let tolerance = 1e-7 * objective.abs().max(reported.abs()).max(1.0);
    if !reported.is_finite() || (objective - reported).abs() > tolerance {
        return Err(BunchReportValidationError::InvalidSolution(
            "reported objective differs from independent evaluation".into(),
        ));
    }
    if matches!(
        report.problem_status,
        ProblemStatus::Infeasible | ProblemStatus::Unbounded | ProblemStatus::InfeasibleOrUnbounded
    ) {
        return Err(BunchReportValidationError::InvalidReport(
            "non-feasible problem status carries an incumbent".into(),
        ));
    }

    let values = linear
        .basic
        .variables
        .iter()
        .zip(solution.values.iter().copied())
        .map(|(variable, value)| (variable.name().to_owned(), value))
        .collect::<BTreeMap<_, _>>();
    if values.len() != linear.num_variables() {
        return Err(BunchReportValidationError::InvalidSolution(
            "domain variable names are not unique".into(),
        ));
    }
    Ok(values)
}

fn add_term(terms: &mut BTreeMap<String, f64>, variable: &str, coefficient: f64) {
    if coefficient != 0.0 {
        *terms.entry(variable.into()).or_default() += coefficient;
    }
}

fn cover_modes(
    problem: &BareSchedulingProblem,
    active_columns: &[BunchCompilationColumn],
) -> HashMap<String, Vec<CoverMode>> {
    let mut occurrences: HashMap<&str, Vec<(usize, String, f64, &str)>> = problem
        .tasks
        .iter()
        .map(|task| (task.task_key.as_str(), Vec::new()))
        .collect();
    for (column_index, column) in active_columns.iter().enumerate() {
        let variable_name = format!("bunch_{}", column.bunch_key);
        let mut seen_tasks = HashSet::new();
        for (task_key, start_time) in &column.task_assignments {
            if !occurrences.contains_key(task_key.as_str()) || !seen_tasks.insert(task_key.as_str())
            {
                continue;
            }
            occurrences.get_mut(task_key.as_str()).unwrap().push((
                column_index,
                variable_name.clone(),
                *start_time,
                column.resource_key.as_str(),
            ));
        }
    }

    problem
        .tasks
        .iter()
        .map(|task| {
            let mut modes: Vec<CoverMode> = Vec::new();
            for (column_index, variable_name, start_time, resource_key) in
                &occurrences[task.task_key.as_str()]
            {
                if let Some(mode) = modes.iter_mut().find(|mode| {
                    mode.start_time() == *start_time && mode.resource_key == *resource_key
                }) {
                    mode.members.push((*column_index, variable_name.clone()));
                } else {
                    modes.push(CoverMode {
                        start_time_bits: start_time.to_bits(),
                        resource_key: (*resource_key).into(),
                        members: vec![(*column_index, variable_name.clone())],
                    });
                }
            }
            (task.task_key.clone(), modes)
        })
        .collect()
}

fn variable_specs(
    problem: &BareSchedulingProblem,
    active_columns: &[BunchCompilationColumn],
    modes: &HashMap<String, Vec<CoverMode>>,
) -> Vec<CompilationVariableSpec> {
    let mut variables = Vec::new();
    variables.extend(problem.tasks.iter().map(|task| CompilationVariableSpec {
        name: format!("start_{}", task.task_key),
        kind: CompilationVariableKind::Continuous {
            lower: task.earliest_start,
            upper: task.latest_start(),
        },
    }));
    variables.extend(problem.tasks.iter().map(|task| CompilationVariableSpec {
        name: format!("covered_{}", task.task_key),
        kind: CompilationVariableKind::Binary,
    }));
    for (task_index, task) in problem.tasks.iter().enumerate() {
        variables.extend((0..modes[&task.task_key].len()).map(|mode_index| {
            CompilationVariableSpec {
                name: format!("cover_mode_{task_index}_{mode_index}"),
                kind: CompilationVariableKind::Binary,
            }
        }));
    }
    variables.extend(active_columns.iter().map(|column| CompilationVariableSpec {
        name: format!("bunch_{}", column.bunch_key),
        kind: CompilationVariableKind::Binary,
    }));
    variables
}

fn bunch_windows(
    problem: &BareSchedulingProblem,
    resource_key: &str,
    active_columns: &[BunchCompilationColumn],
) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    for task in &problem.tasks {
        if !task.requires_resource(resource_key) {
            continue;
        }
        points.push(task.earliest_start);
        points.push(task.earliest_start + task.duration);
        if let Some(latest_start) = task.latest_start() {
            points.push(latest_start);
            points.push(latest_start + task.duration);
        }
        if let Some(deadline) = task.deadline {
            points.push(deadline);
        }
    }
    if let Some(resource) = problem
        .resources_by_first_key()
        .into_iter()
        .find(|resource| resource.resource_key == resource_key)
    {
        for (override_start, override_end, _) in &resource.capacities {
            points.push(*override_start);
            points.push(*override_end);
        }
    }
    for column in active_columns {
        if column.resource_key != resource_key {
            continue;
        }
        for (task_key, start_time) in &column.task_assignments {
            let Some(task) = problem.task(task_key) else {
                continue;
            };
            if !task.requires_resource(resource_key) {
                continue;
            }
            points.push(*start_time);
            points.push(*start_time + task.duration);
        }
    }
    if points.is_empty() {
        return Vec::new();
    }
    if let Some(horizon) = problem.time_horizon {
        points.push(horizon);
    }
    event_windows(points)
}

fn member_is_allowed(
    problem: &BareSchedulingProblem,
    column: &BunchCompilationColumn,
    task: &crate::domain::bare_compilation::BareTask,
    start_time: f64,
) -> bool {
    let end_time = start_time + task.duration;
    start_time >= 0.0
        && start_time >= task.earliest_start
        && task.deadline.is_none_or(|deadline| end_time <= deadline)
        && problem
            .time_horizon
            .is_none_or(|horizon| end_time <= horizon)
        && task
            .member_requirements(&column.resource_key)
            .iter()
            .all(|(resource_key, demand)| {
                problem
                    .resources_by_first_key()
                    .into_iter()
                    .find(|resource| resource.resource_key == *resource_key)
                    .is_some_and(|resource| {
                        resource.available_during(start_time, end_time)
                            && resource
                                .capacity_segments(start_time, end_time)
                                .into_iter()
                                .all(|(segment_start, segment_end)| {
                                    *demand <= resource.capacity_during(segment_start, segment_end)
                                })
                    })
            })
}

/// 计算完整束编组结构，不注册模型 / Compute the complete bunch structure without registering a model.
pub fn compile_structure(
    problem: &BareSchedulingProblem,
    active_columns: &[BunchCompilationColumn],
) -> Result<BunchCompilationStructure, BareCompilationError> {
    compile_structure_with_policy(
        problem,
        active_columns,
        ColumnFeasibilityPolicy::BlockInfeasible,
    )
}

/// 按指定列可行性合同构建束结构 / Build bunch structure using the specified column-feasibility contract.
pub fn compile_structure_with_policy(
    problem: &BareSchedulingProblem,
    active_columns: &[BunchCompilationColumn],
    policy: ColumnFeasibilityPolicy,
) -> Result<BunchCompilationStructure, BareCompilationError> {
    problem.validate()?;
    match policy {
        ColumnFeasibilityPolicy::BlockInfeasible => {
            validate_structure_columns(problem, active_columns)?;
        }
        ColumnFeasibilityPolicy::ValidatedServiceColumns => {
            validate_column_batch_impl(problem, &[], active_columns, true, true, || false)?;
        }
    }
    let modes = cover_modes(problem, active_columns);
    let mut rows = Vec::new();

    let mut capacity_windows = BTreeMap::new();
    for resource in problem.resources_by_first_key() {
        let windows = bunch_windows(problem, &resource.resource_key, active_columns);
        for &(window_start, window_end) in &windows {
            rows.push(CompilationConstraintRow {
                name: format!(
                    "cap_{}_{}_{}",
                    resource.resource_key,
                    python_general(window_start),
                    python_general(window_end)
                ),
                terms: BTreeMap::new(),
                relation: ConstraintRelation::LessEqual,
                rhs: resource.capacity_during(window_start, window_end),
            });
        }
        capacity_windows.insert(resource.resource_key.clone(), windows);
    }

    for relation in &problem.precedence_relations {
        let predecessor = problem.task(&relation.predecessor_key).ok_or_else(|| {
            BareCompilationError::task_not_found(
                "优先关系前驱任务不存在 / Precedence predecessor not found",
            )
        })?;
        let mut terms = BTreeMap::new();
        add_term(
            &mut terms,
            &format!("start_{}", relation.successor_key),
            1.0,
        );
        add_term(
            &mut terms,
            &format!("start_{}", relation.predecessor_key),
            -1.0,
        );
        rows.push(CompilationConstraintRow {
            name: format!(
                "prec_{}_{}",
                relation.predecessor_key, relation.successor_key
            ),
            terms,
            relation: ConstraintRelation::GreaterEqual,
            rhs: predecessor.duration + relation.min_gap,
        });
    }

    for (task_index, task) in problem.tasks.iter().enumerate() {
        let task_modes = &modes[&task.task_key];
        let covered_name = format!("covered_{}", task.task_key);
        let mut demand_terms = BTreeMap::new();
        for mode in task_modes {
            for (_, variable_name) in &mode.members {
                add_term(&mut demand_terms, variable_name, 1.0);
            }
        }
        rows.push(CompilationConstraintRow {
            name: format!("demand_{}", task.task_key),
            terms: demand_terms,
            relation: ConstraintRelation::GreaterEqual,
            rhs: 1.0,
        });

        let mut presence_terms = BTreeMap::from([(covered_name, 1.0)]);
        for mode_index in 0..task_modes.len() {
            add_term(
                &mut presence_terms,
                &format!("cover_mode_{task_index}_{mode_index}"),
                -1.0,
            );
        }
        rows.push(CompilationConstraintRow {
            name: format!("cover_presence_{task_index}"),
            terms: presence_terms,
            relation: ConstraintRelation::Equal,
            rhs: 0.0,
        });

        for (mode_index, mode) in task_modes.iter().enumerate() {
            let mode_name = format!("cover_mode_{task_index}_{mode_index}");
            for (column_index, variable_name) in &mode.members {
                rows.push(CompilationConstraintRow {
                    name: format!("cover_link_{task_index}_{column_index}"),
                    terms: BTreeMap::from([
                        (variable_name.clone(), 1.0),
                        (mode_name.clone(), -1.0),
                    ]),
                    relation: ConstraintRelation::LessEqual,
                    rhs: 0.0,
                });
            }
            let mut members_terms = BTreeMap::from([(mode_name.clone(), 1.0)]);
            for (_, variable_name) in &mode.members {
                add_term(&mut members_terms, variable_name, -1.0);
            }
            rows.push(CompilationConstraintRow {
                name: format!("cover_mode_members_{task_index}_{mode_index}"),
                terms: members_terms,
                relation: ConstraintRelation::LessEqual,
                rhs: 0.0,
            });
        }

        if task_modes.len() > 1 {
            let mut terms = BTreeMap::new();
            for mode_index in 0..task_modes.len() {
                add_term(
                    &mut terms,
                    &format!("cover_mode_{task_index}_{mode_index}"),
                    1.0,
                );
            }
            rows.push(CompilationConstraintRow {
                name: format!("cover_mode_exclusive_{task_index}"),
                terms,
                relation: ConstraintRelation::LessEqual,
                rhs: 1.0,
            });
        }

        let mut bridge = BTreeMap::from([(format!("start_{}", task.task_key), 1.0)]);
        for (mode_index, mode) in task_modes.iter().enumerate() {
            if mode.start_time() != 0.0 {
                add_term(
                    &mut bridge,
                    &format!("cover_mode_{task_index}_{mode_index}"),
                    -mode.start_time(),
                );
            }
        }
        rows.push(CompilationConstraintRow {
            name: format!("start_bridge_{task_index}"),
            terms: bridge,
            relation: ConstraintRelation::Equal,
            rhs: 0.0,
        });
    }

    let row_index: HashMap<String, usize> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| (row.name.clone(), index))
        .collect();
    let mut capacity_row_indices = HashMap::new();
    for (resource_key, windows) in &capacity_windows {
        capacity_row_indices.insert(
            resource_key.clone(),
            windows
                .iter()
                .map(|(start, end)| {
                    row_index[&format!(
                        "cap_{}_{}_{}",
                        resource_key,
                        python_general(*start),
                        python_general(*end)
                    )]
                })
                .collect::<Vec<_>>(),
        );
    }

    for column in active_columns {
        let variable_name = format!("bunch_{}", column.bunch_key);
        if policy == ColumnFeasibilityPolicy::BlockInfeasible
            && column
                .task_assignments
                .iter()
                .any(|(task_key, start_time)| {
                    problem
                        .task(task_key)
                        .is_some_and(|task| !member_is_allowed(problem, column, task, *start_time))
                })
        {
            rows.push(CompilationConstraintRow {
                name: format!("blocked_{}", column.bunch_key),
                terms: BTreeMap::from([(format!("bunch_{}", column.bunch_key), 1.0)]),
                relation: ConstraintRelation::LessEqual,
                rhs: 0.0,
            });
        }
        for (task_key, start_time) in &column.task_assignments {
            let Some(task) = problem.task(task_key) else {
                continue;
            };
            // 显式需求会同时占用所有声明资源；无显式需求时不生成容量占用。
            // Explicit requirements consume every declared resource; an explicit-free
            // task does not create capacity usage.
            for (resource_key, demand) in task.member_resource_demands() {
                if let Some(row_indices) = capacity_row_indices.get(resource_key) {
                    for (&row_index, &window) in
                        row_indices.iter().zip(&capacity_windows[resource_key])
                    {
                        if overlaps(*start_time, task.duration, window) && demand != 0.0 {
                            add_term(&mut rows[row_index].terms, &variable_name, demand);
                        }
                    }
                }
            }
        }
    }

    Ok(BunchCompilationStructure {
        variables: variable_specs(problem, active_columns, &modes),
        rows,
        capacity_windows,
    })
}

fn validate_column_batch_impl<F>(
    problem: &BareSchedulingProblem,
    existing_keys: &[String],
    columns: &[BunchCompilationColumn],
    require_feasible_members: bool,
    validate_reduced_cost: bool,
    mut checkpoint: F,
) -> Result<(), BareCompilationError>
where
    F: FnMut() -> bool,
{
    if checkpoint() {
        return Err(BareCompilationError::Cancelled);
    }
    problem.validate()?;

    let existing_keys = existing_keys
        .iter()
        .map(String::as_str)
        .collect::<HashSet<_>>();
    let mut column_keys = HashSet::new();
    for column in columns {
        if checkpoint() {
            return Err(BareCompilationError::Cancelled);
        }
        if column.bunch_key.is_empty()
            || existing_keys.contains(column.bunch_key.as_str())
            || !column_keys.insert(column.bunch_key.as_str())
        {
            return Err(BareCompilationError::already_exists(format!(
                "束编组列已存在或键为空 / Bunch column already exists or has an empty key: {:?}",
                column.bunch_key
            )));
        }
        if !column.cost.is_finite() || (validate_reduced_cost && !column.reduced_cost.is_finite()) {
            return Err(BareCompilationError::invalid(format!(
                "束编组列成本必须有限 / Bunch column cost must be finite: {}",
                column.bunch_key
            )));
        }
        if !problem.has_resource(&column.resource_key) {
            return Err(BareCompilationError::resource_not_found(format!(
                "束编组列引用了未知资源 / Bunch column references unknown resource: {}",
                column.resource_key
            )));
        }

        let mut task_starts: HashMap<&str, f64> = HashMap::new();
        for (task_key, start_time) in &column.task_assignments {
            if checkpoint() {
                return Err(BareCompilationError::Cancelled);
            }
            let task = problem.task(task_key).ok_or_else(|| {
                BareCompilationError::task_not_found(format!(
                    "束编组列引用了未知任务 / Bunch column references unknown task: {task_key}"
                ))
            })?;
            if !start_time.is_finite() {
                return Err(BareCompilationError::invalid(format!(
                    "束编组列开始时间必须有限 / Bunch column start must be finite: {}",
                    column.bunch_key
                )));
            }
            if let Some(previous) = task_starts.get(task_key.as_str()) {
                if !starts_are_close(*previous, *start_time) {
                    return Err(BareCompilationError::invalid(format!(
                        "同一束编组列内任务开始时间不一致 / Bunch task starts differ within column: {task_key}"
                    )));
                }
            } else {
                task_starts.insert(task_key.as_str(), *start_time);
            }
            if require_feasible_members && *start_time < task.earliest_start - START_TOLERANCE {
                return Err(BareCompilationError::invalid(format!(
                    "束编组列开始时间早于最早开始时间 / Bunch column starts before earliest start: {task_key}"
                )));
            }
            if require_feasible_members
                && task.deadline.is_some_and(|deadline| {
                    *start_time + task.duration > deadline + START_TOLERANCE
                })
            {
                return Err(BareCompilationError::invalid(format!(
                    "束编组列结束时间晚于截止时间 / Bunch column ends after deadline: {task_key}"
                )));
            }
        }
    }
    if checkpoint() {
        return Err(BareCompilationError::Cancelled);
    }
    Ok(())
}

/// 校验可建模的列身份、引用和开始时间；不可行成员由模型固定为未选。 /
/// Validate identities, references and starts that can be modeled; infeasible members are fixed unselected by the model.
fn validate_structure_columns(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
) -> Result<(), BareCompilationError> {
    validate_column_batch_impl(problem, &[], columns, false, true, || false)
}

/// 原子校验一批待发布束列 / Atomically validate a batch of bunch columns awaiting publication.
pub fn validate_column_batch(
    problem: &BareSchedulingProblem,
    existing_keys: &[String],
    columns: &[BunchCompilationColumn],
) -> Result<(), BareCompilationError> {
    validate_column_batch_impl(problem, existing_keys, columns, true, false, || false)
}

/// 原子校验束列批次并观察取消 / Atomically validate a bunch-column batch with cancellation observation.
pub fn validate_column_batch_with_cancellation<F>(
    problem: &BareSchedulingProblem,
    existing_keys: &[String],
    columns: &[BunchCompilationColumn],
    checkpoint: F,
) -> Result<(), BareCompilationError>
where
    F: FnMut() -> bool,
{
    validate_column_batch_impl(problem, existing_keys, columns, true, false, checkpoint)
}

/// 校验束编组列集合 / Validate a bunch-column collection.
pub fn validate_columns(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
) -> Result<(), BareCompilationError> {
    validate_column_batch_impl(problem, &[], columns, true, true, || false)
}

/// 注册束编组模型 / Register the bunch-compilation model.
pub fn register_model(
    model: &mut MetaModel<f64>,
    problem: &BareSchedulingProblem,
    active_columns: &[BunchCompilationColumn],
) -> Result<BunchCompilationStructure, BareCompilationError> {
    register_model_with_policy(
        model,
        problem,
        active_columns,
        ColumnFeasibilityPolicy::BlockInfeasible,
    )
}

/// 按指定列可行性合同注册束模型 / Register a bunch model with the specified column-feasibility contract.
pub fn register_model_with_policy(
    model: &mut MetaModel<f64>,
    problem: &BareSchedulingProblem,
    active_columns: &[BunchCompilationColumn],
    policy: ColumnFeasibilityPolicy,
) -> Result<BunchCompilationStructure, BareCompilationError> {
    let structure = compile_structure_with_policy(problem, active_columns, policy)?;
    let mut variables = HashMap::new();
    for variable in &structure.variables {
        let index = match variable.kind {
            CompilationVariableKind::Continuous { lower, upper } => model
                .register_auto_variable_with_range::<Continuous>(
                    &variable.name,
                    VariableRange::new(Some(lower), upper),
                ),
            CompilationVariableKind::Binary => model.register_auto_variable_with_range::<Binary>(
                &variable.name,
                VariableRange::bounded(0.0, 1.0),
            ),
        }
        .map_err(|error| {
            BareCompilationError::modeling(format!(
                "束编组变量注册失败 / Bunch variable registration failed: {}: {error}",
                variable.name
            ))
        })?;
        variables.insert(variable.name.as_str(), index);
    }

    for row in &structure.rows {
        let terms = row
            .terms
            .iter()
            .map(|(name, coefficient)| {
                variables.get(name.as_str()).copied().map(|index| (index, *coefficient)).ok_or_else(
                    || {
                        BareCompilationError::modeling(format!(
                            "束编组约束引用了未知变量 / Bunch row references unknown variable: {} -> {name}",
                            row.name
                        ))
                    },
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        model
            .add_linear_constraint(&terms, row.relation, row.rhs, &row.name)
            .map_err(|error| {
                BareCompilationError::modeling(format!(
                    "束编组约束注册失败 / Bunch constraint registration failed: {}: {error}",
                    row.name
                ))
            })?;
    }

    model.set_linear_objective_input(LinearObjectiveInput::minimize("minimize_bunch_cost").terms(
        active_columns.iter().map(|column| {
            (
                variables[format!("bunch_{}", column.bunch_key).as_str()],
                column.cost,
            )
        }),
    ));
    Ok(structure)
}

fn recover_selected(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
    values: &BTreeMap<String, f64>,
) -> Result<
    (
        Vec<BunchCompilationColumn>,
        crate::domain::bare_recovery::BareScheduleRecovery,
    ),
    crate::domain::bare_recovery::BareRecoveryError,
> {
    let selected = crate::domain::bare_recovery::select_bunch_columns(columns, values);
    validate_columns(problem, &selected)?;
    let recovered = crate::domain::bare_recovery::recover_bunch_from_columns(problem, &selected)?;
    Ok((selected, recovered))
}

/// 从束编组模型变量恢复选中列及业务排程 / Recover selected columns and business schedule from bunch-model values.
pub fn recover_solve(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
    values: BTreeMap<String, f64>,
) -> Result<BunchCompilationSolve, crate::domain::bare_recovery::BareRecoveryError> {
    let (selected, recovered) = recover_selected(problem, columns, &values)?;
    Ok(BunchCompilationSolve {
        columns: selected,
        values,
        recovered,
    })
}

/// 仅按模型值选择列；业务时间继续来自源列快照 /
/// Select columns from model values only; business times remain in source-column snapshots.
pub fn select_solve_columns(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
    values: &BTreeMap<String, f64>,
) -> Result<BunchCompilationSelection, crate::domain::bare_recovery::BareRecoveryError> {
    let selected = crate::domain::bare_recovery::select_bunch_columns(columns, values);
    validate_columns(problem, &selected)?;
    Ok(BunchCompilationSelection { columns: selected })
}

/// 从求解器值向量恢复束列 / Recover bunch columns from a solver value vector.
///
/// 变量按完整编译结构声明顺序读取，未知、重复或缺少的变量均失败。
/// Variables are read in complete compilation-structure order; unknown,
/// duplicated, or missing variables fail the recovery.
pub fn recover_model_values(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
    values: &[f64],
) -> Result<BunchCompilationSolve, crate::domain::bare_recovery::BareRecoveryError> {
    let structure = compile_structure(problem, columns)?;
    if values.len() != structure.variables.len() {
        return Err(
            crate::domain::bare_recovery::BareRecoveryError::application(
                "束编组求解值数量与模型变量数量不一致 / Bunch solve value count differs from model variable count",
            ),
        );
    }
    let mut by_name = BTreeMap::new();
    for (variable, value) in structure.variables.iter().zip(values) {
        if !value.is_finite() {
            return Err(
                crate::domain::bare_recovery::BareRecoveryError::application(
                    "束编组求解值必须有限 / Bunch solve values must be finite",
                ),
            );
        }
        if by_name.insert(variable.name.clone(), *value).is_some() {
            return Err(
                crate::domain::bare_recovery::BareRecoveryError::application(
                    "束编组模型变量身份重复 / Bunch model variable identity is duplicated",
                ),
            );
        }
    }
    recover_solve(problem, columns, by_name)
}

/// 从完整编译变量值选择列，不导出模型内的时间坐标 /
/// Select columns from complete compiled values without exporting model-internal time coordinates.
pub fn select_model_columns(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
    values: &[f64],
) -> Result<BunchCompilationSelection, crate::domain::bare_recovery::BareRecoveryError> {
    let structure = compile_structure(problem, columns)?;
    if values.len() != structure.variables.len() {
        return Err(
            crate::domain::bare_recovery::BareRecoveryError::application(
                "束编组求解值数量与模型变量数量不一致 / Bunch solve value count differs from model variable count",
            ),
        );
    }
    let mut by_name = BTreeMap::new();
    for (variable, value) in structure.variables.iter().zip(values) {
        if !value.is_finite() {
            return Err(
                crate::domain::bare_recovery::BareRecoveryError::application(
                    "束编组求解值必须有限 / Bunch solve values must be finite",
                ),
            );
        }
        by_name.insert(variable.name.clone(), *value);
    }
    select_solve_columns(problem, columns, &by_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::bare_compilation::{
        BarePrecedence, BareResource, BareSchedulingProblem, BareTask, ResourceDemandTotals,
    };
    use ospf_rust_core::solver::{SolutionPresence, SolveProof, SolveSolution, TerminationReason};

    fn problem() -> BareSchedulingProblem {
        BareSchedulingProblem {
            name: "bunch".into(),
            tasks: vec![
                BareTask {
                    task_key: "t1".into(),
                    duration: 3.0,
                    earliest_start: 0.0,
                    deadline: Some(10.0),
                    resource_requirements: vec![("r1".into(), 1.0)],
                    resource_demand_totals: None,
                },
                BareTask {
                    task_key: "t2".into(),
                    duration: 2.0,
                    earliest_start: 1.0,
                    deadline: Some(12.0),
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
            precedence_relations: vec![BarePrecedence {
                predecessor_key: "t1".into(),
                successor_key: "t2".into(),
                min_gap: 0.0,
            }],
            time_horizon: Some(20.0),
        }
    }

    fn columns() -> Vec<BunchCompilationColumn> {
        vec![
            BunchCompilationColumn {
                bunch_key: "both".into(),
                task_assignments: vec![("t1".into(), 0.0), ("t2".into(), 1.0)],
                resource_key: "r1".into(),
                cost: 7.0,
                reduced_cost: 0.0,
            },
            BunchCompilationColumn {
                bunch_key: "serial".into(),
                task_assignments: vec![("t1".into(), 0.0), ("t2".into(), 3.0)],
                resource_key: "r1".into(),
                cost: 3.0,
                reduced_cost: 0.0,
            },
        ]
    }

    #[test]
    fn validated_service_columns_keep_historical_feasibility_contract() {
        let mut problem = problem();
        problem.tasks[0].earliest_start = 0.5e-9;
        let columns = columns();
        let strict = compile_structure(&problem, &columns).unwrap();
        let service = compile_structure_with_policy(
            &problem,
            &columns,
            ColumnFeasibilityPolicy::ValidatedServiceColumns,
        )
        .unwrap();
        assert!(strict.rows.iter().any(|row| row.name == "blocked_serial"));
        assert!(
            !service
                .rows
                .iter()
                .any(|row| row.name.starts_with("blocked_"))
        );
        problem.tasks[0].earliest_start = 2e-9;
        assert!(
            compile_structure_with_policy(
                &problem,
                &columns,
                ColumnFeasibilityPolicy::ValidatedServiceColumns,
            )
            .is_err()
        );
        assert!(compile_structure(&problem, &columns).is_ok());
    }

    #[cfg(feature = "scip")]
    #[test]
    fn scip_cannot_select_negative_cost_infeasible_candidates() {
        use ospf_rust_core::solver::{SolutionPresence, linear_model_mapping};

        let problem = problem();
        let columns = vec![
            BunchCompilationColumn {
                bunch_key: "valid".into(),
                task_assignments: vec![("t1".into(), 0.0), ("t2".into(), 3.0)],
                resource_key: "r1".into(),
                cost: 5.0,
                reduced_cost: 0.0,
            },
            BunchCompilationColumn {
                bunch_key: "late".into(),
                task_assignments: vec![("t1".into(), 8.0)],
                resource_key: "r1".into(),
                cost: -100.0,
                reduced_cost: 0.0,
            },
        ];
        let mut model = MetaModel::new("bunch-invalid-candidate-scip");
        register_model(&mut model, &problem, &columns).unwrap();
        let compiled = model.try_to_linear_triad_model().unwrap();
        let report = ospf_rust_core_plugin_scip::SCIPSolver::with_config(
            ospf_rust_core_plugin_scip::SCIPConfig::new().with_output(false),
        )
        .solve_linear_report(&compiled)
        .unwrap();

        assert_eq!(report.solution_presence, SolutionPresence::Optimal);
        let solution = report.solution.as_ref().unwrap();
        let mapping = linear_model_mapping(&compiled).unwrap();
        let variable_value = |name: &str| {
            let column = compiled
                .basic
                .variables
                .iter()
                .position(|token| token.name() == name)
                .unwrap();
            solution.values[column]
        };
        assert_eq!(variable_value("bunch_valid"), 1.0);
        assert_eq!(variable_value("bunch_late"), 0.0);
        assert_eq!(mapping.variables_by_column.len(), solution.values.len());
    }
    #[test]
    fn compile_structure_retains_infeasible_candidates_and_blocks_them() {
        let problem = problem();
        let mut columns = columns();
        columns.push(BunchCompilationColumn {
            bunch_key: "late".into(),
            task_assignments: vec![("t1".into(), 8.0)],
            resource_key: "r1".into(),
            cost: -100.0,
            reduced_cost: 0.0,
        });

        let structure = compile_structure(&problem, &columns).unwrap();
        assert!(
            structure
                .variables
                .iter()
                .any(|variable| variable.name == "bunch_late")
        );
        assert_eq!(
            structure
                .rows
                .iter()
                .find(|row| row.name == "blocked_late")
                .unwrap()
                .terms
                .get("bunch_late"),
            Some(&1.0)
        );
    }

    #[test]
    fn availability_blocks_bunches_that_cross_calendar_windows() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].duration = 0.5;
        problem.tasks[0].deadline = Some(2.0);
        problem.resources[0].availability = vec![(0.0, 1.0), (1.0, 2.0)];
        problem.precedence_relations.clear();
        let columns = vec![
            BunchCompilationColumn {
                bunch_key: "inside".into(),
                task_assignments: vec![("t1".into(), 0.25)],
                resource_key: "r1".into(),
                cost: 1.0,
                reduced_cost: 0.0,
            },
            BunchCompilationColumn {
                bunch_key: "outside".into(),
                task_assignments: vec![("t1".into(), 0.75)],
                resource_key: "r1".into(),
                cost: -1.0,
                reduced_cost: 0.0,
            },
        ];

        let structure = compile_structure(&problem, &columns).unwrap();
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();

        // 日历内束列正常建模，跨相邻窗口的束列由 Rust 固定为不可选。
        // Calendar-contained bunches remain selectable while adjacent-window crossings are blocked.
        assert!(!rows.contains_key("blocked_inside"));
        assert_eq!(
            rows["blocked_outside"].terms,
            BTreeMap::from([("bunch_outside".into(), 1.0)])
        );
        assert_eq!(rows["blocked_outside"].rhs, 0.0);
        assert!(
            structure
                .capacity_windows
                .get("r1")
                .is_some_and(|windows| !windows.is_empty())
        );
    }

    #[test]
    fn capacity_overrides_change_bunch_window_rhs_and_member_feasibility() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].resource_requirements = vec![("r1".into(), 2.0)];
        problem.tasks[0].duration = 1.0;
        problem.tasks[0].deadline = Some(3.0);
        problem.resources.truncate(1);
        problem.resources[0].capacity = 2.0;
        problem.resources[0].capacities = vec![(0.0, 1.0, 1.0)];
        problem.precedence_relations.clear();
        problem.time_horizon = Some(3.0);
        let columns = vec![
            BunchCompilationColumn {
                bunch_key: "over-reduced-capacity".into(),
                task_assignments: vec![("t1".into(), 0.0)],
                resource_key: "r1".into(),
                cost: 0.0,
                reduced_cost: 0.0,
            },
            BunchCompilationColumn {
                bunch_key: "default-capacity".into(),
                task_assignments: vec![("t1".into(), 1.0)],
                resource_key: "r1".into(),
                cost: 1.0,
                reduced_cost: 0.0,
            },
        ];

        let structure = compile_structure(&problem, &columns).unwrap();
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();

        assert_eq!(rows["cap_r1_0_1"].rhs, 1.0);
        assert_eq!(rows["cap_r1_1_2"].rhs, 2.0);
        assert_eq!(rows["cap_r1_2_3"].rhs, 2.0);
        assert!(rows.contains_key("blocked_over-reduced-capacity"));
        assert!(!rows.contains_key("blocked_default-capacity"));
    }

    #[test]
    fn capacity_override_checks_each_part_of_a_bunch_member() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].resource_requirements = vec![("r1".into(), 1.0)];
        problem.tasks[0].duration = 2.0;
        problem.tasks[0].deadline = Some(4.0);
        problem.resources.truncate(1);
        problem.resources[0].capacity = 2.0;
        problem.resources[0].capacities = vec![(0.0, 1.0, 0.5)];
        problem.precedence_relations.clear();
        problem.time_horizon = Some(4.0);
        let columns = vec![
            BunchCompilationColumn {
                bunch_key: "crosses-reduced-capacity".into(),
                task_assignments: vec![("t1".into(), 0.0)],
                resource_key: "r1".into(),
                cost: 0.0,
                reduced_cost: 0.0,
            },
            BunchCompilationColumn {
                bunch_key: "inside-reduced-capacity".into(),
                task_assignments: vec![("t1".into(), 1.0)],
                resource_key: "r1".into(),
                cost: 1.0,
                reduced_cost: 0.0,
            },
        ];

        let structure = compile_structure(&problem, &columns).unwrap();

        assert!(
            structure
                .rows
                .iter()
                .any(|row| row.name == "blocked_crosses-reduced-capacity")
        );
        assert!(
            !structure
                .rows
                .iter()
                .any(|row| row.name == "blocked_inside-reduced-capacity")
        );
    }

    #[test]
    fn compile_structure_blocks_mixed_feasible_and_infeasible_members() {
        let mut problem = problem();
        problem.tasks[1].earliest_start = 4.0;
        problem.tasks[1].deadline = Some(5.0);
        let columns = vec![BunchCompilationColumn {
            bunch_key: "mixed".into(),
            task_assignments: vec![("t1".into(), 0.0), ("t2".into(), 3.0)],
            resource_key: "r1".into(),
            cost: -100.0,
            reduced_cost: 0.0,
        }];

        let structure = compile_structure(&problem, &columns).unwrap();
        let blocked = structure
            .rows
            .iter()
            .find(|row| row.name == "blocked_mixed")
            .unwrap();
        assert_eq!(blocked.terms, BTreeMap::from([("bunch_mixed".into(), 1.0)]));
        assert_eq!(blocked.relation, ConstraintRelation::LessEqual);
        assert_eq!(blocked.rhs, 0.0);
    }

    #[test]
    fn recovery_validates_only_selected_columns() {
        let problem = problem();
        let mut columns = columns();
        columns.push(BunchCompilationColumn {
            bunch_key: "late".into(),
            task_assignments: vec![("t1".into(), 8.0)],
            resource_key: "r1".into(),
            cost: -100.0,
            reduced_cost: 0.0,
        });
        let structure = compile_structure(&problem, &columns).unwrap();
        let mut values = vec![0.0; structure.variables.len()];
        for (index, variable) in structure.variables.iter().enumerate() {
            if matches!(
                variable.name.as_str(),
                "start_t1"
                    | "covered_t1"
                    | "covered_t2"
                    | "cover_mode_0_0"
                    | "cover_mode_1_1"
                    | "bunch_serial"
            ) {
                values[index] = 1.0;
            } else if variable.name == "start_t2" {
                values[index] = 3.0;
            }
        }

        let selected = select_model_columns(&problem, &columns, &values).unwrap();
        assert_eq!(selected.columns, vec![columns[1].clone()]);

        let late_index = structure
            .variables
            .iter()
            .position(|variable| variable.name == "bunch_late")
            .unwrap();
        values[late_index] = 1.0;
        assert!(matches!(
            select_model_columns(&problem, &columns, &values),
            Err(crate::domain::bare_recovery::BareRecoveryError::Compilation(_))
        ));
    }

    #[test]
    fn publication_validation_rejects_infeasible_candidates() {
        let problem = problem();
        let mut columns = columns();
        columns.push(BunchCompilationColumn {
            bunch_key: "late".into(),
            task_assignments: vec![("t1".into(), 8.0)],
            resource_key: "r1".into(),
            cost: -100.0,
            reduced_cost: 0.0,
        });

        compile_structure(&problem, &columns).unwrap();
        assert!(matches!(
            validate_columns(&problem, &columns),
            Err(BareCompilationError::InvalidInput { .. })
        ));
    }
    #[test]
    fn builds_mode_rows_and_coverage_order() {
        let structure = compile_structure(&problem(), &columns()).unwrap();
        assert_eq!(
            structure
                .variables
                .iter()
                .map(|variable| variable.name.as_str())
                .collect::<Vec<_>>(),
            vec![
                "start_t1",
                "start_t2",
                "covered_t1",
                "covered_t2",
                "cover_mode_0_0",
                "cover_mode_1_0",
                "cover_mode_1_1",
                "bunch_both",
                "bunch_serial",
            ]
        );
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();
        assert_eq!(
            rows["cover_presence_0"].terms,
            BTreeMap::from([("covered_t1".into(), 1.0), ("cover_mode_0_0".into(), -1.0),])
        );
        assert_eq!(
            rows["cover_mode_exclusive_1"].terms,
            BTreeMap::from([
                ("cover_mode_1_0".into(), 1.0),
                ("cover_mode_1_1".into(), 1.0),
            ])
        );
        assert_eq!(
            rows["start_bridge_1"].terms,
            BTreeMap::from([
                ("start_t2".into(), 1.0),
                ("cover_mode_1_0".into(), -1.0),
                ("cover_mode_1_1".into(), -3.0),
            ])
        );
    }

    #[test]
    fn registers_objective_and_demand_weighted_capacity() {
        let mut model = MetaModel::new("bunch-model");
        register_model(&mut model, &problem(), &columns()).unwrap();
        let snapshot = model.linear_model_snapshot().unwrap();
        let variable_ids: BTreeMap<_, _> = snapshot
            .variables
            .iter()
            .map(|variable| (variable.name.as_str(), variable.variable))
            .collect();
        assert_eq!(snapshot.objective[&variable_ids["bunch_both"]], 7.0);
        assert_eq!(snapshot.objective[&variable_ids["bunch_serial"]], 3.0);
        let rows: BTreeMap<_, _> = snapshot
            .rows
            .iter()
            .map(|row| (row.source_name.as_str(), row))
            .collect();
        assert_eq!(
            rows["demand_t1"].coefficients[&variable_ids["bunch_both"]],
            1.0
        );
        assert_eq!(
            rows["cap_r1_1_3"].coefficients[&variable_ids["bunch_both"]],
            2.0
        );
    }

    #[test]
    fn joint_requirements_contribute_to_every_capacity_row() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].resource_requirements = vec![
            ("machine".into(), 2.0),
            ("crew".into(), 0.25),
            ("crew".into(), 0.5),
        ];
        problem.resources = vec![
            BareResource {
                resource_key: "machine".into(),
                capacity: 3.0,
                availability: Vec::new(),
                capacities: Vec::new(),
            },
            BareResource {
                resource_key: "crew".into(),
                capacity: 1.0,
                availability: Vec::new(),
                capacities: Vec::new(),
            },
        ];
        problem.precedence_relations.clear();
        let columns = vec![BunchCompilationColumn {
            bunch_key: "joint".into(),
            task_assignments: vec![("t1".into(), 0.0)],
            resource_key: "machine".into(),
            cost: 1.0,
            reduced_cost: 0.0,
        }];

        let structure = compile_structure(&problem, &columns).unwrap();
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();

        assert_eq!(rows["cap_machine_0_3"].terms["bunch_joint"], 2.0);
        assert_eq!(rows["cap_crew_0_3"].terms["bunch_joint"], 0.75);
    }

    #[test]
    fn capacity_rows_use_host_resource_totals() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].resource_requirements =
            vec![("r1".into(), 1e16), ("r1".into(), 1.0), ("r1".into(), 1.0)];
        problem.tasks[0].resource_demand_totals = Some(ResourceDemandTotals::new(
            &problem.tasks[0].resource_requirements,
            vec![("r1".into(), 1.000_000_000_000_000_2e16)],
        ));
        problem.precedence_relations.clear();
        let columns = vec![BunchCompilationColumn {
            bunch_key: "precise".into(),
            task_assignments: vec![("t1".into(), 0.0)],
            resource_key: "r1".into(),
            cost: 1.0,
            reduced_cost: 0.0,
        }];

        let structure = compile_structure(&problem, &columns).unwrap();
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();

        assert_eq!(
            rows["cap_r1_0_3"].terms["bunch_precise"],
            1.000_000_000_000_000_2e16
        );
    }

    #[test]
    fn compatible_columns_share_one_mode() {
        let columns = vec![
            BunchCompilationColumn {
                bunch_key: "first".into(),
                task_assignments: vec![("t1".into(), 0.0)],
                resource_key: "r1".into(),
                cost: 1.0,
                reduced_cost: 0.0,
            },
            BunchCompilationColumn {
                bunch_key: "second".into(),
                task_assignments: vec![("t1".into(), 0.0)],
                resource_key: "r1".into(),
                cost: 1.0,
                reduced_cost: 0.0,
            },
        ];
        let structure = compile_structure(&problem(), &columns).unwrap();
        let names = structure
            .variables
            .iter()
            .map(|variable| variable.name.as_str())
            .collect::<Vec<_>>();
        assert!(names.contains(&"cover_mode_0_0"));
        assert!(!names.contains(&"cover_mode_0_1"));
        let members = structure
            .rows
            .iter()
            .find(|row| row.name == "cover_mode_members_0_0")
            .unwrap();
        assert_eq!(members.terms["bunch_first"], -1.0);
        assert_eq!(members.terms["bunch_second"], -1.0);
    }

    #[test]
    fn validation_rejects_unknown_resource_and_bad_start() {
        let mut invalid = columns();
        invalid[0].resource_key = "missing".into();
        assert!(matches!(
            validate_columns(&problem(), &invalid),
            Err(BareCompilationError::ResourceNotFound { .. })
        ));

        let mut invalid = columns();
        invalid[0].task_assignments[1].1 = f64::NAN;
        assert!(matches!(
            validate_columns(&problem(), &invalid),
            Err(BareCompilationError::InvalidInput { .. })
        ));
    }

    #[test]
    fn member_starts_are_per_task_not_shared_across_the_bunch() {
        let columns = vec![BunchCompilationColumn {
            bunch_key: "serial".into(),
            task_assignments: vec![("t1".into(), 0.0), ("t2".into(), 3.0)],
            resource_key: "r1".into(),
            cost: 1.0,
            reduced_cost: 0.0,
        }];
        validate_columns(&problem(), &columns).unwrap();

        let repeated = vec![BunchCompilationColumn {
            bunch_key: "ambiguous".into(),
            task_assignments: vec![("t1".into(), 0.0), ("t1".into(), 1.0)],
            resource_key: "r1".into(),
            cost: 1.0,
            reduced_cost: 0.0,
        }];
        assert!(matches!(
            validate_columns(&problem(), &repeated),
            Err(BareCompilationError::InvalidInput { .. })
        ));
    }

    #[test]
    fn duplicate_resources_keep_one_capacity_row_from_the_first_entry() {
        let expected = compile_structure(&problem(), &columns()).unwrap();
        let mut problem = problem();
        problem.resources.push(BareResource {
            resource_key: "r1".into(),
            capacity: 9.0,
            availability: Vec::new(),
            capacities: Vec::new(),
        });

        let structure = compile_structure(&problem, &columns()).unwrap();
        assert_eq!(structure, expected);
    }

    #[test]
    fn recover_model_values_selects_source_columns_and_recovers_schedule() {
        let problem = problem();
        let columns = columns();
        let structure = compile_structure(&problem, &columns).unwrap();
        let mut values = vec![0.0; structure.variables.len()];
        for (index, variable) in structure.variables.iter().enumerate() {
            let value = match variable.name.as_str() {
                "start_t1" => 0.0,
                "start_t2" => 3.0,
                "covered_t1" | "covered_t2" | "cover_mode_0_0" | "cover_mode_1_1" => 1.0,
                "bunch_serial" => 1.0,
                _ => 0.0,
            };
            values[index] = value;
        }

        let recovered = recover_model_values(&problem, &columns, &values).unwrap();

        assert_eq!(
            recovered
                .columns
                .iter()
                .map(|column| column.bunch_key.as_str())
                .collect::<Vec<_>>(),
            vec!["serial"]
        );
        assert_eq!(recovered.recovered.makespan, 5.0);
        assert_eq!(
            recovered
                .recovered
                .schedule
                .iter()
                .map(|entry| (entry.task_key.as_str(), entry.start_time))
                .collect::<Vec<_>>(),
            vec![("t1", 0.0), ("t2", 3.0)]
        );
    }

    #[test]
    fn recover_model_values_rejects_wrong_count_and_nonfinite_values() {
        let problem = problem();
        let columns = columns();
        assert!(matches!(
            recover_model_values(&problem, &columns, &[]),
            Err(crate::domain::bare_recovery::BareRecoveryError::Application { .. })
        ));

        let structure = compile_structure(&problem, &columns).unwrap();
        let mut values = vec![0.0; structure.variables.len()];
        values[0] = f64::NAN;
        assert!(matches!(
            recover_model_values(&problem, &columns, &values),
            Err(crate::domain::bare_recovery::BareRecoveryError::Application { .. })
        ));
    }

    fn valid_report(
        problem: &BareSchedulingProblem,
        columns: &[BunchCompilationColumn],
    ) -> SolveReport<f64, u64> {
        let structure = compile_structure(problem, columns).unwrap();
        let mut values = vec![0.0; structure.variables.len()];
        for (index, variable) in structure.variables.iter().enumerate() {
            values[index] = match variable.name.as_str() {
                "start_t2" => 3.0,
                "covered_t1" | "covered_t2" | "cover_mode_0_0" | "cover_mode_1_1"
                | "bunch_serial" => 1.0,
                _ => 0.0,
            }
        }
        let model_name = format!("bunch_cg_{}", problem.name);
        let mut model = MetaModel::new(&model_name);
        register_model(&mut model, problem, columns).unwrap();
        let linear = model.try_to_linear_triad_model().unwrap();
        let mapping = linear_model_mapping(&linear).unwrap();
        let stable_values = mapping
            .variables_by_column
            .iter()
            .cloned()
            .zip(values.iter().copied())
            .collect();
        let objective = linear
            .c
            .iter()
            .zip(&values)
            .map(|(coefficient, value)| coefficient * value)
            .sum();
        let mut solution = SolveSolution::vector(values);
        solution.stable_values = stable_values;
        solution.objective_value = Some(objective);
        let report = SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .fingerprints(ospf_rust_core::solver::SolveFingerprints {
                model: Some(linear_model_fingerprint(&linear).unwrap()),
                ..Default::default()
            })
            .model_mapping(Some(mapping))
            .build()
            .unwrap();
        serde_json::to_string(&report)
            .and_then(|raw| serde_json::from_str(&raw))
            .unwrap()
    }

    #[test]
    fn report_validation_binds_model_mapping_values_bounds_objective_and_status() {
        let problem = problem();
        let columns = columns();
        let report = valid_report(&problem, &columns);

        let values = validate_report_values(&problem, &columns, &report).unwrap();
        assert_eq!(report.solution.as_ref().unwrap().objective_value, Some(3.0));
        assert_eq!(
            values.len(),
            compile_structure(&problem, &columns)
                .unwrap()
                .variables
                .len()
        );
        let recovered = recover_solve(&problem, &columns, values).unwrap();
        assert_eq!(recovered.columns, vec![columns[1].clone()]);
        assert_eq!(
            recovered
                .recovered
                .schedule
                .iter()
                .map(|entry| (entry.task_key.as_str(), entry.start_time, entry.end_time))
                .collect::<Vec<_>>(),
            vec![("t1", 0.0, 3.0), ("t2", 3.0, 5.0)]
        );

        let mut changed_problem = problem.clone();
        changed_problem.tasks[0].duration = 2.5;
        assert_eq!(
            validate_report_values(&changed_problem, &columns, &report),
            Err(BunchReportValidationError::ModelMismatch)
        );

        let mut changed_columns = columns.clone();
        changed_columns[1].cost = 4.0;
        assert_eq!(
            validate_report_values(&problem, &changed_columns, &report),
            Err(BunchReportValidationError::ModelMismatch)
        );

        let mut report = report;
        report
            .solution
            .as_mut()
            .unwrap()
            .values
            .iter_mut()
            .for_each(|value| *value = -1.0);
        assert!(matches!(
            validate_report_values(&problem, &columns, &report),
            Err(BunchReportValidationError::InvalidSolution(_))
        ));
    }

    #[test]
    fn report_validation_rejects_missing_and_non_feasible_incumbents() {
        let problem = problem();
        let columns = columns();
        let mut report = valid_report(&problem, &columns);
        report.solution = None;
        report.solution_presence = SolutionPresence::None;
        assert!(matches!(
            validate_report_values(&problem, &columns, &report),
            Err(BunchReportValidationError::InvalidReport(_))
        ));

        let mut report = valid_report(&problem, &columns);
        report.problem_status = ProblemStatus::Infeasible;
        assert!(matches!(
            validate_report_values(&problem, &columns, &report),
            Err(BunchReportValidationError::InvalidReport(_))
        ));
    }

    #[test]
    fn select_model_columns_keeps_source_columns_unchanged() {
        let problem = problem();
        let columns = columns();
        let structure = compile_structure(&problem, &columns).unwrap();
        let mut values = vec![0.0; structure.variables.len()];
        for (index, variable) in structure.variables.iter().enumerate() {
            if matches!(
                variable.name.as_str(),
                "covered_t1" | "covered_t2" | "cover_mode_0_0" | "cover_mode_1_1" | "bunch_serial"
            ) {
                values[index] = 1.0;
            }
        }

        let selected = select_model_columns(&problem, &columns, &values).unwrap();

        assert_eq!(selected.columns, vec![columns[1].clone()]);
    }
}
