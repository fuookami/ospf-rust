//! 裸值甘特解恢复 / Bare-value Gantt solution recovery.
//!
//! Python 题目和列对象在边界转换为快照；排程顺序、资源选择、完工时间和
//! 利用率均由 Rust 计算。该模块不持有 Python 对象，也不回调 Python 算法。
//! Python problems and columns become snapshots at the boundary. Rust owns
//! schedule ordering, resource selection, makespan and utilization calculations.

use std::collections::{BTreeMap, HashMap};
use std::fmt::{Display, Formatter};

use crate::domain::bare_compilation::{BareCompilationError, BareSchedulingProblem};
use crate::domain::bunch_compilation::BunchCompilationColumn;
use crate::domain::task_compilation::TaskCompilationColumn;

/// 解恢复失败 / Solution-recovery failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BareRecoveryError {
    /// 输入问题不符合共享业务合同 / The input problem violates the shared contract.
    Compilation(BareCompilationError),
    /// 已选结果不能唯一恢复为业务排程 / Selected results cannot recover one business schedule.
    Application { message: String },
}

impl BareRecoveryError {
    /// 创建应用级恢复错误 / Create an application-level recovery error.
    pub fn application(message: impl Into<String>) -> Self {
        Self::Application {
            message: message.into(),
        }
    }
}

impl From<BareCompilationError> for BareRecoveryError {
    fn from(error: BareCompilationError) -> Self {
        Self::Compilation(error)
    }
}

impl Display for BareRecoveryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Compilation(error) => Display::fmt(error, formatter),
            Self::Application { message } => formatter.write_str(message),
        }
    }
}

impl std::error::Error for BareRecoveryError {}

/// 恢复后的任务排程条目 / Recovered task-schedule entry.
#[derive(Clone, Debug, PartialEq)]
pub struct BareScheduleEntry {
    pub task_key: String,
    pub start_time: f64,
    pub end_time: f64,
    pub assigned_resource: String,
}

/// 恢复后的资源利用率 / Recovered resource utilization.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceUtilization {
    pub resource_key: String,
    pub time_range_start: f64,
    pub time_range_end: f64,
    pub total_capacity: f64,
    pub used_capacity: f64,
    pub peak_usage: f64,
}

/// 一次完整排程恢复结果 / One complete schedule-recovery result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareScheduleRecovery {
    pub schedule: Vec<BareScheduleEntry>,
    pub makespan: f64,
    pub resource_utilizations: Vec<BareResourceUtilization>,
}

fn python_max_end(entries: &[BareScheduleEntry]) -> f64 {
    let Some(first) = entries.first() else {
        return 0.0;
    };
    let mut maximum = first.end_time;
    for entry in &entries[1..] {
        if entry.end_time > maximum {
            maximum = entry.end_time;
        }
    }
    maximum
}

fn resource_utilizations(
    problem: &BareSchedulingProblem,
    schedule: &[BareScheduleEntry],
    makespan: f64,
) -> Vec<BareResourceUtilization> {
    if makespan <= 0.0 {
        return Vec::new();
    }

    problem
        .resources
        .iter()
        .map(|resource| {
            // `1171a211` 统计分配到资源的任务条目数，不累加任务需求。 /
            // `1171a211` counts assigned schedule entries instead of summing task demand.
            let used_capacity = schedule
                .iter()
                .filter(|entry| entry.assigned_resource == resource.resource_key)
                .count() as f64;
            BareResourceUtilization {
                resource_key: resource.resource_key.clone(),
                time_range_start: 0.0,
                time_range_end: makespan,
                // 恢复 KPI 沿用资源默认容量；时变覆盖只约束排程可行性。
                // Recovery KPIs retain the default capacity; time-varying overrides only constrain feasibility.
                total_capacity: resource.capacity,
                used_capacity,
                peak_usage: used_capacity,
            }
        })
        .collect()
}

fn validate_schedule_capacity(
    problem: &BareSchedulingProblem,
    schedule: &[BareScheduleEntry],
) -> Result<(), BareRecoveryError> {
    for resource in problem.resources_by_first_key() {
        let loads = schedule
            .iter()
            .filter(|entry| entry.assigned_resource == resource.resource_key)
            .filter_map(|entry| {
                let task = problem.task(&entry.task_key)?;
                let demand = task.resource_demand(&entry.assigned_resource);
                (demand != 0.0 && entry.end_time > entry.start_time).then_some((
                    entry.start_time,
                    entry.end_time,
                    demand,
                ))
            })
            .collect::<Vec<_>>();
        let mut points = loads
            .iter()
            .flat_map(|(start, end, _)| [*start, *end])
            .collect::<Vec<_>>();
        points.extend(
            resource
                .capacities
                .iter()
                .flat_map(|(start, end, _)| [*start, *end]),
        );
        points.sort_by(f64::total_cmp);
        points.dedup_by(|left, right| left.total_cmp(right).is_eq());

        for (start, end) in points.iter().copied().zip(points.iter().copied().skip(1)) {
            if end <= start {
                continue;
            }
            let total = loads
                .iter()
                .filter(|(load_start, load_end, _)| *load_start <= start && end <= *load_end)
                .map(|(_, _, demand)| *demand)
                .sum::<f64>();
            if total > resource.capacity_during(start, end) {
                return Err(BareRecoveryError::application(format!(
                    "已选排程超出资源容量 / Selected schedule exceeds resource capacity: {} during [{start}, {end})",
                    resource.resource_key
                )));
            }
        }
    }
    Ok(())
}

fn recovery(
    problem: &BareSchedulingProblem,
    schedule: Vec<BareScheduleEntry>,
) -> BareScheduleRecovery {
    let makespan = python_max_end(&schedule);
    let resource_utilizations = resource_utilizations(problem, &schedule, makespan);
    BareScheduleRecovery {
        schedule,
        makespan,
        resource_utilizations,
    }
}

/// 从 Task 原生模型变量恢复按问题顺序排列的排程 / Recover a problem-ordered task schedule from native values.
pub fn recover_task_from_values(
    problem: &BareSchedulingProblem,
    values: &BTreeMap<String, f64>,
) -> Result<BareScheduleRecovery, BareRecoveryError> {
    let schedule = problem
        .tasks
        .iter()
        .map(|task| {
            let start_time = values
                .get(&format!("start_{}", task.task_key))
                .copied()
                .unwrap_or(0.0);
            let mut assigned_resource = "";
            let mut best_value = 0.0;
            for (resource_key, _) in &task.resource_requirements {
                let value = values
                    .get(&format!("assign_{}_{}", task.task_key, resource_key))
                    .copied()
                    .unwrap_or(0.0);
                if value > best_value {
                    best_value = value;
                    assigned_resource = resource_key;
                }
            }
            BareScheduleEntry {
                task_key: task.task_key.clone(),
                start_time,
                end_time: start_time + task.duration,
                assigned_resource: assigned_resource.into(),
            }
        })
        .collect::<Vec<_>>();
    validate_schedule_capacity(problem, &schedule)?;
    Ok(recovery(problem, schedule))
}

/// 从选中的 Task 列恢复唯一排程 / Recover one unique schedule from selected task columns.
pub fn recover_task_from_columns(
    problem: &BareSchedulingProblem,
    columns: &[TaskCompilationColumn],
) -> Result<BareScheduleRecovery, BareRecoveryError> {
    problem.validate()?;
    let mut selected: HashMap<&str, (f64, &str)> = HashMap::new();
    for column in columns {
        for (task_key, resource_key, start_time) in &column.task_assignments {
            if problem.task(task_key).is_none() || !problem.has_resource(resource_key) {
                return Err(BareRecoveryError::application(
                    "已选任务列引用未知任务或资源 / Selected task column references an unknown task or resource",
                ));
            }
            if let Some(previous) = selected.get(task_key.as_str()) {
                if previous.0 != *start_time {
                    return Err(BareRecoveryError::application(
                        "同一任务在已选列中的开始时间不一致 / Selected columns disagree on a task start time",
                    ));
                }
                continue;
            }
            selected.insert(task_key, (*start_time, resource_key));
        }
    }

    let schedule = problem
        .tasks
        .iter()
        .map(|task| {
            let (start_time, resource_key) = selected
                .get(task.task_key.as_str())
                .copied()
                .ok_or_else(|| {
                    BareRecoveryError::application(format!(
                        "已选任务列未覆盖任务: {} / Selected task columns do not cover task: {}",
                        task.task_key, task.task_key
                    ))
                })?;
            Ok(BareScheduleEntry {
                task_key: task.task_key.clone(),
                start_time,
                end_time: start_time + task.duration,
                assigned_resource: resource_key.into(),
            })
        })
        .collect::<Result<Vec<_>, BareRecoveryError>>()?;
    validate_schedule_capacity(problem, &schedule)?;
    Ok(recovery(problem, schedule))
}

/// 束列选中阈值，使用严格大于比较 / Strict threshold for selecting a bunch column.
pub const BUNCH_SELECTION_THRESHOLD: f64 = 0.5;

fn bunch_is_selected(value: f64) -> bool {
    value > BUNCH_SELECTION_THRESHOLD
}

/// 束列对应的模型变量名 / Model variable name for a bunch column.
pub fn bunch_variable_name(key: &str) -> String {
    format!("bunch_{key}")
}

/// 按输入顺序返回选中束列的位置 / Return selected bunch-column indices in input order.
pub fn select_bunch_column_indices(
    columns: &[BunchCompilationColumn],
    values: &BTreeMap<String, f64>,
) -> Vec<usize> {
    columns
        .iter()
        .enumerate()
        .filter_map(|(index, column)| {
            values
                .get(&bunch_variable_name(&column.bunch_key))
                .copied()
                .is_some_and(bunch_is_selected)
                .then_some(index)
        })
        .collect()
}

/// 按原生 MIP 变量值筛选束列，保持输入顺序 / Select bunch columns from native MIP values while preserving input order.
pub fn select_bunch_columns(
    columns: &[BunchCompilationColumn],
    values: &BTreeMap<String, f64>,
) -> Vec<BunchCompilationColumn> {
    select_bunch_column_indices(columns, values)
        .into_iter()
        .map(|index| columns[index].clone())
        .collect()
}

/// 从 Bunch 原生模型变量恢复排程，缺失任务保留零时段 / Recover a bunch schedule, retaining zero-time placeholders for uncovered tasks.
pub fn recover_bunch_from_values(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
    values: &BTreeMap<String, f64>,
) -> Result<BareScheduleRecovery, BareRecoveryError> {
    let mut selected: HashMap<&str, (f64, &str)> = HashMap::new();
    for column in columns {
        let value = values
            .get(&bunch_variable_name(&column.bunch_key))
            .copied()
            .unwrap_or(0.0);
        if !bunch_is_selected(value) {
            continue;
        }
        for (task_key, start_time) in &column.task_assignments {
            selected
                .entry(task_key.as_str())
                .or_insert((*start_time, column.resource_key.as_str()));
        }
    }

    let schedule = problem
        .tasks
        .iter()
        .map(|task| {
            let (start_time, assigned_resource) = selected
                .get(task.task_key.as_str())
                .copied()
                .unwrap_or((0.0, ""));
            BareScheduleEntry {
                task_key: task.task_key.clone(),
                start_time,
                end_time: start_time + task.duration,
                assigned_resource: assigned_resource.into(),
            }
        })
        .collect::<Vec<_>>();
    validate_schedule_capacity(problem, &schedule)?;
    Ok(recovery(problem, schedule))
}

/// 从选中的 Bunch 列恢复按问题顺序排列的排程 / Recover a problem-ordered schedule from selected bunch columns.
pub fn recover_bunch_from_columns(
    problem: &BareSchedulingProblem,
    columns: &[BunchCompilationColumn],
) -> Result<BareScheduleRecovery, BareRecoveryError> {
    problem.validate()?;
    let mut selected: HashMap<&str, (f64, &str)> = HashMap::new();
    for column in columns {
        for (task_key, start_time) in &column.task_assignments {
            if selected.get(task_key.as_str()).is_some_and(|previous| {
                previous.0 != *start_time || previous.1 != column.resource_key
            }) {
                return Err(BareRecoveryError::application(
                    "任务被不同束列重复覆盖 / Task is covered by different bunch modes",
                ));
            }
            selected.insert(
                task_key.as_str(),
                (*start_time, column.resource_key.as_str()),
            );
        }
    }

    let schedule = problem
        .tasks
        .iter()
        .filter_map(|task| {
            selected
                .get(task.task_key.as_str())
                .copied()
                .map(|(start_time, assigned_resource)| BareScheduleEntry {
                    task_key: task.task_key.clone(),
                    start_time,
                    end_time: start_time + task.duration,
                    assigned_resource: assigned_resource.into(),
                })
        })
        .collect::<Vec<_>>();
    validate_schedule_capacity(problem, &schedule)?;
    Ok(recovery(problem, schedule))
}

/// 从已有排程恢复完工时间和资源利用率 / Recover makespan and resource utilization from an existing schedule.
pub fn recover_metrics(
    problem: &BareSchedulingProblem,
    schedule: &[BareScheduleEntry],
    makespan: f64,
) -> Result<BareScheduleRecovery, BareRecoveryError> {
    problem.validate()?;
    validate_schedule_capacity(problem, schedule)?;
    Ok(BareScheduleRecovery {
        schedule: schedule.to_vec(),
        makespan,
        resource_utilizations: resource_utilizations(problem, schedule, makespan),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::bare_compilation::{BareResource, BareTask};

    fn problem() -> BareSchedulingProblem {
        BareSchedulingProblem {
            name: "recovery".into(),
            tasks: vec![
                BareTask {
                    task_key: "first".into(),
                    duration: 2.0,
                    earliest_start: 0.0,
                    deadline: None,
                    resource_requirements: vec![
                        ("worker".into(), 1.0),
                        ("worker".into(), 3.0),
                        ("machine".into(), 4.0),
                    ],
                    resource_demand_totals: None,
                },
                BareTask {
                    task_key: "second".into(),
                    duration: 3.0,
                    earliest_start: 1.0,
                    deadline: None,
                    resource_requirements: vec![("worker".into(), 2.0)],
                    resource_demand_totals: None,
                },
            ],
            resources: vec![
                BareResource {
                    resource_key: "worker".into(),
                    capacity: 5.0,
                    availability: Vec::new(),
                    capacities: Vec::new(),
                },
                BareResource {
                    resource_key: "machine".into(),
                    capacity: 10.0,
                    availability: Vec::new(),
                    capacities: Vec::new(),
                },
            ],
            precedence_relations: Vec::new(),
            time_horizon: None,
        }
    }

    fn task_columns() -> Vec<TaskCompilationColumn> {
        vec![
            TaskCompilationColumn {
                column_key: "first".into(),
                task_assignments: vec![
                    ("first".into(), "machine".into(), 2.0),
                    ("second".into(), "worker".into(), 4.0),
                ],
                cost: 0.5,
                reduced_cost: 0.0,
            },
            TaskCompilationColumn {
                column_key: "duplicate".into(),
                task_assignments: vec![
                    ("first".into(), "worker".into(), 2.0),
                    ("second".into(), "worker".into(), 4.0),
                ],
                cost: 1.5,
                reduced_cost: 0.0,
            },
        ]
    }

    fn bunch_columns() -> Vec<BunchCompilationColumn> {
        vec![
            BunchCompilationColumn {
                bunch_key: "worker".into(),
                task_assignments: vec![("first".into(), 1.0), ("second".into(), 3.0)],
                resource_key: "worker".into(),
                cost: 2.0,
                reduced_cost: 0.0,
            },
            BunchCompilationColumn {
                bunch_key: "machine".into(),
                task_assignments: vec![("first".into(), 1.0)],
                resource_key: "machine".into(),
                cost: 1.0,
                reduced_cost: 0.0,
            },
        ]
    }

    #[test]
    fn task_values_preserve_problem_order_and_count_assigned_entries() {
        let values = BTreeMap::from([
            ("assign_first_machine".into(), 0.25),
            ("assign_first_worker".into(), 1.0),
            ("assign_second_worker".into(), 1.0),
            ("start_first".into(), 2.0),
            ("start_second".into(), 4.0),
        ]);

        let recovered = recover_task_from_values(&problem(), &values).unwrap();

        assert_eq!(
            recovered
                .schedule
                .iter()
                .map(|entry| (
                    entry.task_key.as_str(),
                    entry.start_time,
                    entry.end_time,
                    entry.assigned_resource.as_str(),
                ))
                .collect::<Vec<_>>(),
            vec![
                ("first", 2.0, 4.0, "worker"),
                ("second", 4.0, 7.0, "worker"),
            ]
        );
        assert_eq!(recovered.makespan, 7.0);
        assert_eq!(recovered.resource_utilizations[0].used_capacity, 2.0);
        assert_eq!(recovered.resource_utilizations[0].peak_usage, 2.0);
        assert_eq!(recovered.resource_utilizations[1].used_capacity, 0.0);
        assert_eq!(recovered.resource_utilizations[1].peak_usage, 0.0);
    }

    #[test]
    fn value_recovery_retains_legacy_schedule_snapshot_semantics_for_partial_problems() {
        let mut partial = problem();
        partial.resources.clear();
        let values = BTreeMap::from([
            ("assign_first_worker".into(), 1.0),
            ("start_first".into(), 2.0),
        ]);

        let recovered = recover_task_from_values(&partial, &values).unwrap();

        assert_eq!(recovered.schedule.len(), 2);
        assert_eq!(recovered.schedule[0].assigned_resource, "worker");
        assert!(recovered.resource_utilizations.is_empty());
    }

    #[test]
    fn task_columns_keep_first_same_start_resource_and_reject_disagreement() {
        let recovered = recover_task_from_columns(&problem(), &task_columns()).unwrap();
        assert_eq!(recovered.schedule[0].assigned_resource, "machine");
        assert_eq!(recovered.schedule[1].assigned_resource, "worker");

        let mut conflicting = task_columns();
        conflicting[1].task_assignments[0].2 = 3.0;
        assert!(matches!(
            recover_task_from_columns(&problem(), &conflicting),
            Err(BareRecoveryError::Application { .. })
        ));
    }

    #[test]
    fn bunch_values_keep_first_cover_and_render_missing_tasks_as_placeholders() {
        let values = BTreeMap::from([("bunch_machine".into(), 0.0), ("bunch_worker".into(), 1.0)]);
        let recovered = recover_bunch_from_values(&problem(), &bunch_columns(), &values).unwrap();
        assert_eq!(recovered.schedule[0].start_time, 1.0);
        assert_eq!(recovered.schedule[0].assigned_resource, "worker");
        assert_eq!(recovered.schedule[1].start_time, 3.0);

        let mut missing_problem = problem();
        missing_problem.tasks[1].task_key = "uncovered".into();
        let recovered =
            recover_bunch_from_values(&missing_problem, &bunch_columns(), &values).unwrap();
        assert_eq!(recovered.schedule[1].start_time, 0.0);
        assert_eq!(recovered.schedule[1].end_time, 3.0);
        assert_eq!(recovered.schedule[1].assigned_resource, "");
    }

    #[test]
    fn bunch_selection_uses_strict_half_threshold_and_input_order() {
        let values = BTreeMap::from([
            ("bunch_machine".into(), 0.5),
            ("bunch_worker".into(), 0.500_000_000_1),
        ]);

        let selected = select_bunch_columns(&bunch_columns(), &values);

        assert_eq!(
            selected
                .iter()
                .map(|column| column.bunch_key.as_str())
                .collect::<Vec<_>>(),
            vec!["worker"]
        );
    }

    #[test]
    fn bunch_selection_and_recovery_agree_on_float_boundaries() {
        for (value, selected) in [
            (f64::NEG_INFINITY, false),
            (-0.0, false),
            (0.5, false),
            (0.500_000_000_1, true),
            (f64::INFINITY, true),
            (f64::NAN, false),
        ] {
            let values = BTreeMap::from([("bunch_worker".into(), value)]);
            let columns = bunch_columns();
            assert_eq!(
                select_bunch_column_indices(&columns, &values),
                if selected { vec![0] } else { vec![] },
            );
            assert_eq!(
                select_bunch_columns(&columns, &values).len(),
                usize::from(selected)
            );
            let recovered = recover_bunch_from_values(&problem(), &columns, &values).unwrap();
            assert_eq!(
                recovered.schedule[0].start_time,
                if selected { 1.0 } else { 0.0 }
            );
            assert_eq!(
                recovered.schedule[0].assigned_resource,
                if selected { "worker" } else { "" }
            );
        }
    }

    #[test]
    fn selected_bunch_columns_reject_different_modes_but_accept_same_cover() {
        let recovered = recover_bunch_from_columns(&problem(), &bunch_columns()[..1]).unwrap();
        assert_eq!(recovered.schedule.len(), 2);
        assert!(matches!(
            recover_bunch_from_columns(&problem(), &bunch_columns()),
            Err(BareRecoveryError::Application { .. })
        ));

        let same = vec![bunch_columns()[0].clone(), bunch_columns()[0].clone()];
        assert!(recover_bunch_from_columns(&problem(), &same).is_ok());
    }

    #[test]
    fn makespan_matches_python_max_nan_order() {
        let nan_first = vec![
            BareScheduleEntry {
                task_key: "nan".into(),
                start_time: f64::NAN,
                end_time: f64::NAN,
                assigned_resource: String::new(),
            },
            BareScheduleEntry {
                task_key: "finite".into(),
                start_time: 0.0,
                end_time: 2.0,
                assigned_resource: String::new(),
            },
        ];
        assert!(python_max_end(&nan_first).is_nan());

        let nan_last = vec![nan_first[1].clone(), nan_first[0].clone()];
        assert_eq!(python_max_end(&nan_last), 2.0);
    }

    #[test]
    fn recovery_rejects_aggregate_load_above_a_capacity_override() {
        let mut input = problem();
        input.tasks.truncate(2);
        input.tasks[0].resource_requirements = vec![("worker".into(), 2.0)];
        input.tasks[1].resource_requirements = vec![("worker".into(), 2.0)];
        input.resources.truncate(1);
        input.resources[0].capacity = 4.0;
        input.resources[0].capacities = vec![(0.0, 2.0, 3.0)];
        let schedule = vec![
            BareScheduleEntry {
                task_key: "first".into(),
                start_time: 0.0,
                end_time: 2.0,
                assigned_resource: "worker".into(),
            },
            BareScheduleEntry {
                task_key: "second".into(),
                start_time: 0.0,
                end_time: 2.0,
                assigned_resource: "worker".into(),
            },
        ];

        assert!(matches!(
            recover_metrics(&input, &schedule, 2.0),
            Err(BareRecoveryError::Application { .. })
        ));

        input.resources[0].capacities[0].2 = 4.0;
        assert!(recover_metrics(&input, &schedule, 2.0).is_ok());
    }

    #[test]
    fn recovery_metrics_keep_default_capacity_with_capacity_overrides() {
        let mut input = problem();
        input.tasks.truncate(1);
        input.tasks[0].resource_requirements = vec![("worker".into(), 1.0)];
        input.resources.truncate(1);
        input.resources[0].capacity = 5.0;
        input.resources[0].capacities = vec![(1.0, 2.0, 2.0)];
        let schedule = vec![BareScheduleEntry {
            task_key: "first".into(),
            start_time: 0.0,
            end_time: 2.0,
            assigned_resource: "worker".into(),
        }];

        let recovered = recover_metrics(&input, &schedule, 3.0).unwrap();

        assert_eq!(recovered.resource_utilizations[0].total_capacity, 5.0);
    }
}
