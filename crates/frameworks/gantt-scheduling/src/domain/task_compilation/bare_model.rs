//! 裸值时隙任务编译模型 / Bare-time-slot task-compilation model.
//!
//! Python 公共对象只在边界转换成快照；变量、容量窗口、约束系数和目标均由
//! Rust 计算并注册到 `MetaModel<f64>`。该模块不回调 Python 求值或装配模型。
//! Python public objects become snapshots at the boundary; Rust computes and
//! registers variables, capacity windows, constraint coefficients and objectives.

use std::collections::{BTreeMap, HashMap, HashSet};

use ospf_rust_core::model::{ConstraintRelation, LinearObjectiveInput, MetaModel};
use ospf_rust_core::variable::{Binary, Continuous, VariableRange};

pub use super::objective::TaskCompilationObjective;
use crate::domain::bare_compilation::{
    BareCompilationError, BareSchedulingProblem, ColumnFeasibilityPolicy, CompilationConstraintRow,
    CompilationVariableKind, CompilationVariableSpec, event_windows, overlaps, python_general,
    starts_are_close,
};
use crate::domain::column_state::merge_task_columns;

const START_TOLERANCE: f64 = 1e-9;

/// 任务列快照 / Task-column snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskCompilationColumn {
    pub column_key: String,
    pub task_assignments: Vec<(String, String, f64)>,
    pub cost: f64,
    pub reduced_cost: f64,
}

/// 一次完整任务编译结构 / One complete task-compilation structure.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskCompilationStructure {
    pub variables: Vec<CompilationVariableSpec>,
    pub rows: Vec<CompilationConstraintRow>,
    pub capacity_windows: BTreeMap<String, Vec<(f64, f64)>>,
    /// 本结构采用的唯一目标口径 / The sole objective mode used by this structure.
    pub objective: TaskCompilationObjective,
}

/// 从完整任务模型值恢复的源列选择 / Source-column selection recovered from complete task-model values.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskCompilationSelection {
    pub columns: Vec<TaskCompilationColumn>,
}

/// 有限候选池的一次只读列生成规划 / One read-only planning result for a finite task-column pool.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskColumnGenerationPlan {
    pub remaining_columns: Vec<TaskCompilationColumn>,
    pub window_columns: Vec<TaskCompilationColumn>,
    pub coefficients: BTreeMap<String, (f64, BTreeMap<String, f64>)>,
}

fn push_candidate_point(points: &mut Vec<f64>, value: f64) {
    if value.is_finite() {
        // 消除 -0.0 与 0.0 的表示差异。 / Remove the -0.0 versus 0.0 representation difference.
        points.push(value + 0.0);
    }
}

fn sort_candidate_points(points: &mut Vec<f64>) {
    points.sort_by(f64::total_cmp);
    points.dedup();
}

fn first_resource<'a>(
    problem: &'a BareSchedulingProblem,
    resource_key: &str,
) -> Option<&'a crate::domain::bare_compilation::BareResource> {
    problem
        .resources
        .iter()
        .find(|resource| resource.resource_key == resource_key)
}

fn candidate_assignment_is_feasible(
    problem: &BareSchedulingProblem,
    task: &crate::domain::bare_compilation::BareTask,
    resource_keys: &[&str],
    start_time: f64,
) -> bool {
    if !start_time.is_finite()
        || start_time < 0.0
        || start_time < task.earliest_start
        || task
            .deadline
            .is_some_and(|deadline| start_time + task.duration > deadline)
        || problem
            .time_horizon
            .is_some_and(|horizon| start_time + task.duration > horizon)
    {
        return false;
    }
    let end_time = start_time + task.duration;
    resource_keys.iter().all(|resource_key| {
        first_resource(problem, resource_key).is_some_and(|resource| {
            resource.available_during(start_time, end_time)
                && resource
                    .capacity_segments(start_time, end_time)
                    .into_iter()
                    .all(|(segment_start, segment_end)| {
                        task.resource_demand(resource_key)
                            <= resource.capacity_during(segment_start, segment_end)
                    })
        })
    })
}

fn initial_candidate_points(
    problem: &BareSchedulingProblem,
    task: &crate::domain::bare_compilation::BareTask,
    resource_keys: &[&str],
) -> Vec<f64> {
    let mut points = vec![task.earliest_start];
    for resource_key in resource_keys {
        let Some(resource) = first_resource(problem, resource_key) else {
            continue;
        };
        for (window_start, window_end) in &resource.availability {
            push_candidate_point(&mut points, *window_start);
            push_candidate_point(&mut points, *window_end - task.duration);
        }
        for (override_start, override_end, _) in &resource.capacities {
            push_candidate_point(&mut points, *override_start);
            push_candidate_point(&mut points, *override_end - task.duration);
        }
    }
    if let Some(deadline) = task.deadline {
        push_candidate_point(&mut points, deadline - task.duration);
    }
    if let Some(horizon) = problem.time_horizon {
        push_candidate_point(&mut points, horizon - task.duration);
    }
    sort_candidate_points(&mut points);
    points
}

/// 由任务、资源日历、时间范围与优先级生成确定性有限候选池。
/// Generate a deterministic finite candidate pool from tasks, resource calendars,
/// horizon and precedence relations.
///
/// 显式声明资源需求的任务会把同一开始时间下的全部需求资源放入同一列；
/// 未声明资源需求的任务会为每个有效资源生成独立列。返回顺序固定为任务输入
/// 顺序、开始时间升序和资源替代顺序。
/// Tasks with explicit resource requirements place every required resource at
/// the same start in one column. Tasks without explicit requirements produce one
/// column per effective resource. Output order follows task input order, ascending
/// start time and resource-alternative order.
pub fn generate_task_candidates(
    problem: &BareSchedulingProblem,
    max_candidates: usize,
) -> Result<Vec<TaskCompilationColumn>, BareCompilationError> {
    if max_candidates == 0 {
        return Err(BareCompilationError::invalid(
            "候选预算必须为正 / Candidate budget must be positive",
        ));
    }
    problem.validate()?;

    let effective_resources = problem.resources_by_first_key();
    if effective_resources.is_empty() {
        return Err(BareCompilationError::invalid(
            "候选生成需要至少一个资源 / Candidate generation requires at least one resource",
        ));
    }
    let task_indices: HashMap<&str, usize> = problem
        .tasks
        .iter()
        .enumerate()
        .map(|(index, task)| (task.task_key.as_str(), index))
        .collect();

    let task_resource_keys = problem
        .tasks
        .iter()
        .map(|task| {
            if task.resource_requirements.is_empty() {
                effective_resources
                    .iter()
                    .map(|resource| resource.resource_key.as_str())
                    .collect::<Vec<_>>()
            } else {
                task.resource_keys()
            }
        })
        .collect::<Vec<_>>();
    let mut points = problem
        .tasks
        .iter()
        .zip(&task_resource_keys)
        .map(|(task, resource_keys)| initial_candidate_points(problem, task, resource_keys))
        .collect::<Vec<_>>();

    // 传播每个前驱候选结束点，确保固定列仍能表达优先级后的开始时间。
    // Propagate predecessor completion points so fixed columns can represent starts after precedence.
    for _ in 0..problem.tasks.len() {
        let snapshot = points.clone();
        let mut changed = false;
        for relation in &problem.precedence_relations {
            let predecessor_index = task_indices[relation.predecessor_key.as_str()];
            let successor_index = task_indices[relation.successor_key.as_str()];
            let predecessor = &problem.tasks[predecessor_index];
            for start_time in &snapshot[predecessor_index] {
                let next = *start_time + predecessor.duration + relation.min_gap;
                if !next.is_finite() {
                    continue;
                }
                let next = next + 0.0;
                if !points[successor_index].contains(&next) {
                    points[successor_index].push(next);
                    changed = true;
                }
            }
            if points[successor_index].len() > max_candidates {
                return Err(BareCompilationError::resource_exhausted(format!(
                    "候选起点超过预算 / Candidate start points exceed the budget: {}",
                    problem.tasks[successor_index].task_key
                )));
            }
        }
        if !changed {
            break;
        }
        for task_points in &mut points {
            sort_candidate_points(task_points);
        }
    }

    let mut candidates = Vec::new();
    for (task_index, task) in problem.tasks.iter().enumerate() {
        let assignment_options = if task.resource_requirements.is_empty() {
            task_resource_keys[task_index]
                .iter()
                .map(|resource_key| vec![*resource_key])
                .collect::<Vec<_>>()
        } else {
            vec![task_resource_keys[task_index].clone()]
        };
        let before_task = candidates.len();
        let mut feasible_start_index = 0;
        for start_time in points[task_index].iter().copied() {
            let before_start = candidates.len();
            for (option_index, resource_keys) in assignment_options.iter().enumerate() {
                if !candidate_assignment_is_feasible(problem, task, resource_keys, start_time) {
                    continue;
                }
                if candidates.len() == max_candidates {
                    return Err(BareCompilationError::resource_exhausted(format!(
                        "生成候选超过预算 / Generated candidates exceed the budget: {max_candidates}"
                    )));
                }
                let column_key = if assignment_options.len() == 1 {
                    format!("generated_task_{task_index}_start_{feasible_start_index}")
                } else {
                    format!(
                        "generated_task_{task_index}_resource_{option_index}_start_{feasible_start_index}"
                    )
                };
                candidates.push(TaskCompilationColumn {
                    column_key,
                    task_assignments: resource_keys
                        .iter()
                        .map(|resource_key| {
                            (task.task_key.clone(), (*resource_key).into(), start_time)
                        })
                        .collect(),
                    cost: 0.0,
                    reduced_cost: 0.0,
                });
            }
            if candidates.len() > before_start {
                feasible_start_index += 1;
            }
        }
        if candidates.len() == before_task {
            let resource_keys = task_resource_keys[task_index]
                .iter()
                .map(|resource_key| format!("{resource_key:?}"))
                .collect::<Vec<_>>();
            return Err(BareCompilationError::invalid(format!(
                "任务没有可行候选 / Task has no feasible candidate: {} resources={}",
                task.task_key,
                resource_keys.join(",")
            )));
        }
    }
    Ok(candidates)
}

fn add_term(terms: &mut BTreeMap<String, f64>, variable: &str, coefficient: f64) {
    if coefficient != 0.0 {
        *terms.entry(variable.into()).or_default() += coefficient;
    }
}

fn variable_specs(
    problem: &BareSchedulingProblem,
    active_columns: &[TaskCompilationColumn],
    objective: TaskCompilationObjective,
) -> Vec<CompilationVariableSpec> {
    let mut variables = Vec::new();
    for task in &problem.tasks {
        variables.push(CompilationVariableSpec {
            name: format!("start_{}", task.task_key),
            kind: CompilationVariableKind::Continuous {
                lower: task.earliest_start,
                upper: task.latest_start(),
            },
        });
        variables.extend(task.resource_keys().into_iter().map(|resource_key| {
            CompilationVariableSpec {
                name: format!("assign_{}_{}", task.task_key, resource_key),
                kind: CompilationVariableKind::Binary,
            }
        }));
    }
    if objective == TaskCompilationObjective::Rank {
        variables.push(CompilationVariableSpec {
            name: "makespan".into(),
            kind: CompilationVariableKind::Continuous {
                lower: 0.0,
                upper: Some(completion_levels(active_columns, problem).len() as f64),
            },
        });
        variables.extend(
            (0..completion_levels(active_columns, problem).len()).map(|index| {
                CompilationVariableSpec {
                    name: format!("level_{index}"),
                    kind: CompilationVariableKind::Binary,
                }
            }),
        );
    } else {
        variables.push(CompilationVariableSpec {
            name: "makespan".into(),
            kind: CompilationVariableKind::Continuous {
                lower: 0.0,
                upper: None,
            },
        });
    }
    variables.extend(active_columns.iter().map(|column| CompilationVariableSpec {
        name: format!("col_{}", column.column_key),
        kind: CompilationVariableKind::Binary,
    }));
    variables
}

fn task_windows(
    problem: &BareSchedulingProblem,
    resource_key: &str,
    window_columns: &[TaskCompilationColumn],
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
    if let Some(resource) = first_resource(problem, resource_key) {
        for (override_start, override_end, _) in &resource.capacities {
            points.push(*override_start);
            points.push(*override_end);
        }
    }
    for column in window_columns {
        for (task_key, assignment_resource, start_time) in &column.task_assignments {
            let Some(task) = problem.task(task_key) else {
                continue;
            };
            if assignment_resource != resource_key || !task.requires_resource(resource_key) {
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
    task: &crate::domain::bare_compilation::BareTask,
    assigned_resource: &str,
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
            .member_requirements(assigned_resource)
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

/// 计算完整任务编译结构，不注册模型 / Compute the complete task structure without registering a model.
pub fn compile_structure(
    problem: &BareSchedulingProblem,
    active_columns: &[TaskCompilationColumn],
    window_columns: Option<&[TaskCompilationColumn]>,
    objective: TaskCompilationObjective,
) -> Result<TaskCompilationStructure, BareCompilationError> {
    compile_structure_with_policy(
        problem,
        active_columns,
        window_columns,
        objective,
        ColumnFeasibilityPolicy::BlockInfeasible,
    )
}

/// 按指定列可行性合同构建任务结构 / Build task structure using the specified column-feasibility contract.
pub fn compile_structure_with_policy(
    problem: &BareSchedulingProblem,
    active_columns: &[TaskCompilationColumn],
    window_columns: Option<&[TaskCompilationColumn]>,
    objective: TaskCompilationObjective,
    policy: ColumnFeasibilityPolicy,
) -> Result<TaskCompilationStructure, BareCompilationError> {
    problem.validate()?;
    validate_columns(problem, active_columns)?;
    let window_columns = window_columns.unwrap_or(active_columns);
    validate_columns(problem, window_columns)?;

    let task_indices: HashMap<&str, usize> = problem
        .tasks
        .iter()
        .enumerate()
        .map(|(index, task)| (task.task_key.as_str(), index))
        .collect();
    let mut capacity_windows = BTreeMap::new();
    let mut rows = Vec::new();

    for (index, _) in problem.tasks.iter().enumerate() {
        rows.push(CompilationConstraintRow {
            name: format!("task_compilation_{index}"),
            terms: BTreeMap::new(),
            relation: ConstraintRelation::Equal,
            rhs: 1.0,
        });
    }

    for resource in problem.resources_by_first_key() {
        let windows = task_windows(problem, &resource.resource_key, window_columns);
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

    if objective == TaskCompilationObjective::MakespanCost {
        for (index, task) in problem.tasks.iter().enumerate() {
            let mut terms = BTreeMap::new();
            add_term(&mut terms, "makespan", 1.0);
            add_term(&mut terms, &format!("start_{}", task.task_key), -1.0);
            rows.push(CompilationConstraintRow {
                name: format!("makespan_task_{index}"),
                terms,
                relation: ConstraintRelation::GreaterEqual,
                rhs: task.duration,
            });
        }
    }

    for task in &problem.tasks {
        rows.push(CompilationConstraintRow {
            name: format!("start_link_{}", task.task_key),
            terms: BTreeMap::from([(format!("start_{}", task.task_key), 1.0)]),
            relation: ConstraintRelation::Equal,
            rhs: 0.0,
        });
        for resource_key in task.resource_keys() {
            rows.push(CompilationConstraintRow {
                name: format!("assign_link_{}_{}", task.task_key, resource_key),
                terms: BTreeMap::from([(
                    format!("assign_{}_{}", task.task_key, resource_key),
                    1.0,
                )]),
                relation: ConstraintRelation::Equal,
                rhs: 0.0,
            });
        }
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
        let variable_name = format!("col_{}", column.column_key);
        if policy == ColumnFeasibilityPolicy::BlockInfeasible
            && column
                .task_assignments
                .iter()
                .any(|(task_key, resource_key, start_time)| {
                    problem.task(task_key).is_some_and(|task| {
                        !member_is_allowed(problem, task, resource_key, *start_time)
                    })
                })
        {
            rows.push(CompilationConstraintRow {
                name: format!("blocked_{}", column.column_key),
                terms: BTreeMap::from([(format!("col_{}", column.column_key), 1.0)]),
                relation: ConstraintRelation::LessEqual,
                rhs: 0.0,
            });
        }
        let mut seen_tasks = HashSet::new();
        for (task_key, resource_key, start_time) in &column.task_assignments {
            let Some(task_index) = task_indices.get(task_key.as_str()).copied() else {
                continue;
            };
            let task = &problem.tasks[task_index];
            let first_task_assignment = seen_tasks.insert(task_key.as_str());
            if first_task_assignment {
                add_term(&mut rows[task_index].terms, &variable_name, 1.0);
                if *start_time != 0.0 {
                    let row = row_index[&format!("start_link_{task_key}")];
                    add_term(&mut rows[row].terms, &variable_name, -*start_time);
                }
            }

            let assignment_name = format!("assign_link_{task_key}_{resource_key}");
            if let Some(&row) = row_index.get(&assignment_name) {
                add_term(&mut rows[row].terms, &variable_name, -1.0);
            }

            // 显式需求每列每任务只应用一次且覆盖全部声明资源；无显式需求时
            // 不生成容量占用。
            // Apply explicit requirements once per task and column across every
            // declared resource; explicit-free tasks create no capacity usage.
            let requirements = if task.resource_requirements.is_empty() {
                Vec::new()
            } else if first_task_assignment {
                task.member_resource_demands()
            } else {
                Vec::new()
            };
            for (requirement_resource, demand) in requirements {
                if let Some(row_indices) = capacity_row_indices.get(requirement_resource) {
                    for (&row_index, &window) in row_indices
                        .iter()
                        .zip(&capacity_windows[requirement_resource])
                    {
                        if overlaps(*start_time, task.duration, window) && demand != 0.0 {
                            add_term(&mut rows[row_index].terms, &variable_name, demand);
                        }
                    }
                }
            }
        }
    }

    if objective == TaskCompilationObjective::Rank {
        let levels = completion_levels(active_columns, problem);
        if levels.is_empty() {
            rows.push(CompilationConstraintRow {
                name: "makespan_task_0".into(),
                terms: BTreeMap::from([("makespan".into(), 1.0)]),
                relation: ConstraintRelation::Equal,
                rhs: 0.0,
            });
        }
        for index in 0..levels.len() {
            if index > 0 {
                let mut terms = BTreeMap::new();
                add_term(&mut terms, &format!("level_{index}"), 1.0);
                add_term(&mut terms, &format!("level_{}", index - 1), -1.0);
                rows.push(CompilationConstraintRow {
                    name: format!("level_prefix_{index}"),
                    terms,
                    relation: ConstraintRelation::LessEqual,
                    rhs: 0.0,
                });
            }
        }
        let mut rank_terms = BTreeMap::from([("makespan".into(), 1.0)]);
        for index in 0..levels.len() {
            add_term(&mut rank_terms, &format!("level_{index}"), -1.0);
        }
        rows.push(CompilationConstraintRow {
            name: "makespan_rank_link".into(),
            terms: rank_terms,
            relation: ConstraintRelation::Equal,
            rhs: 0.0,
        });
        for (index, column) in active_columns.iter().enumerate() {
            for (member_index, (task_key, _, start_time)) in
                column.task_assignments.iter().enumerate()
            {
                let Some(task) = problem.task(task_key) else {
                    continue;
                };
                let end_time = start_time + task.duration;
                if end_time <= 0.0 {
                    continue;
                }
                rows.push(CompilationConstraintRow {
                    name: format!("finish_{index}_{member_index}"),
                    terms: BTreeMap::from([
                        (format!("col_{}", column.column_key), 1.0),
                        (level_index(&levels, end_time), -1.0),
                    ]),
                    relation: ConstraintRelation::LessEqual,
                    rhs: 0.0,
                });
            }
        }
    }

    Ok(TaskCompilationStructure {
        variables: variable_specs(problem, active_columns, objective),
        rows,
        capacity_windows,
        objective,
    })
}

fn completion_levels(
    columns: &[TaskCompilationColumn],
    problem: &BareSchedulingProblem,
) -> Vec<f64> {
    let mut levels = columns
        .iter()
        .flat_map(|column| column.task_assignments.iter())
        .filter_map(|(task_key, _, start_time)| {
            let task = problem.task(task_key)?;
            let end_time = start_time + task.duration;
            (end_time > 0.0).then_some(end_time)
        })
        .collect::<Vec<_>>();
    levels.sort_by(f64::total_cmp);
    levels.dedup();
    levels
}

fn level_index(levels: &[f64], end_time: f64) -> String {
    levels
        .iter()
        .position(|level| *level == end_time)
        .map(|index| format!("level_{index}"))
        .unwrap_or_else(|| {
            panic!("completion level must be drawn from candidate columns: {end_time}")
        })
}

fn validate_column_batch_impl<F>(
    problem: &BareSchedulingProblem,
    existing_keys: &[String],
    columns: &[TaskCompilationColumn],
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
        if column.column_key.is_empty()
            || existing_keys.contains(column.column_key.as_str())
            || !column_keys.insert(column.column_key.as_str())
        {
            return Err(BareCompilationError::already_exists(format!(
                "列已存在或列键为空 / Column already exists or has an empty key: {:?}",
                column.column_key
            )));
        }
        if !column.cost.is_finite() || (validate_reduced_cost && !column.reduced_cost.is_finite()) {
            return Err(BareCompilationError::invalid(format!(
                "列成本必须有限 / Column cost must be finite: {}",
                column.column_key
            )));
        }
        let mut assignments = HashSet::new();
        let mut task_starts: HashMap<&str, f64> = HashMap::new();
        for (task_key, resource_key, start_time) in &column.task_assignments {
            if checkpoint() {
                return Err(BareCompilationError::Cancelled);
            }
            let task = problem.task(task_key).ok_or_else(|| {
                BareCompilationError::task_not_found(format!(
                    "列引用了未知任务 / Column references unknown task: {task_key}"
                ))
            })?;
            if !problem.has_resource(resource_key) {
                return Err(BareCompilationError::resource_not_found(format!(
                    "列引用了未知资源 / Column references unknown resource: {resource_key}"
                )));
            }
            if !task.resource_requirements.is_empty() && !task.requires_resource(resource_key) {
                return Err(BareCompilationError::resource_not_found(format!(
                    "列引用了任务不使用的资源 / Column references a resource not required by the task: {task_key}, {resource_key}"
                )));
            }
            if !assignments.insert((task_key.as_str(), resource_key.as_str())) {
                return Err(BareCompilationError::already_exists(format!(
                    "列内任务资源重复 / Duplicate task-resource assignment: {task_key}, {resource_key}"
                )));
            }
            if !start_time.is_finite() {
                return Err(BareCompilationError::invalid(format!(
                    "列开始时间必须有限 / Column start time must be finite: {}",
                    column.column_key
                )));
            }
            let previous = task_starts.entry(task_key).or_insert(*start_time);
            if !starts_are_close(*previous, *start_time) {
                return Err(BareCompilationError::invalid(format!(
                    "同一列内任务开始时间不一致 / Task start times differ within column: {task_key}"
                )));
            }
            if *start_time < task.earliest_start - START_TOLERANCE {
                return Err(BareCompilationError::invalid(format!(
                    "列开始时间早于最早开始时间 / Column starts before earliest start: {task_key}"
                )));
            }
            if task
                .deadline
                .is_some_and(|deadline| *start_time + task.duration > deadline + START_TOLERANCE)
            {
                return Err(BareCompilationError::invalid(format!(
                    "列结束时间晚于截止时间 / Column ends after deadline: {task_key}"
                )));
            }
        }
    }
    if checkpoint() {
        return Err(BareCompilationError::Cancelled);
    }
    Ok(())
}

/// 原子校验一批待发布任务列 / Atomically validate a batch of task columns awaiting publication.
pub fn validate_column_batch(
    problem: &BareSchedulingProblem,
    existing_keys: &[String],
    columns: &[TaskCompilationColumn],
) -> Result<(), BareCompilationError> {
    validate_column_batch_impl(problem, existing_keys, columns, false, || false)
}

/// 原子校验任务列批次并观察取消 / Atomically validate a task-column batch with cancellation observation.
pub fn validate_column_batch_with_cancellation<F>(
    problem: &BareSchedulingProblem,
    existing_keys: &[String],
    columns: &[TaskCompilationColumn],
    checkpoint: F,
) -> Result<(), BareCompilationError>
where
    F: FnMut() -> bool,
{
    validate_column_batch_impl(problem, existing_keys, columns, false, checkpoint)
}

/// 校验任务列集合 / Validate a task-column collection.
pub fn validate_columns(
    problem: &BareSchedulingProblem,
    columns: &[TaskCompilationColumn],
) -> Result<(), BareCompilationError> {
    validate_column_batch_impl(problem, &[], columns, true, || false)
}

/// 校验定价列是否属于当前任务资源域 / Validate pricing columns against the current task-resource domain.
pub fn validate_pricing_columns(
    problem: &BareSchedulingProblem,
    columns: &[TaskCompilationColumn],
) -> Result<(), BareCompilationError> {
    validate_pricing_columns_with_cancellation(problem, columns, || false)
}

/// 将稳定任务/执行器索引解析为定价列并校验资源域 / Resolve stable task/executor indices into pricing columns and validate their resource domain.
pub fn validate_pricing_indices(
    problem: &BareSchedulingProblem,
    indices: &[(usize, usize)],
) -> Result<(), BareCompilationError> {
    validate_pricing_indices_with_cancellation(problem, indices, || false)
}

/// 解析并校验定价索引，逐列观察取消 / Resolve and validate pricing indices while observing cancellation per column.
pub fn validate_pricing_indices_with_cancellation<F>(
    problem: &BareSchedulingProblem,
    indices: &[(usize, usize)],
    mut checkpoint: F,
) -> Result<(), BareCompilationError>
where
    F: FnMut() -> bool,
{
    if checkpoint() {
        return Err(BareCompilationError::Cancelled);
    }
    let mut columns = Vec::with_capacity(indices.len());
    for (position, (task_index, executor_index)) in indices.iter().copied().enumerate() {
        if checkpoint() {
            return Err(BareCompilationError::Cancelled);
        }
        let task = problem.tasks.get(task_index).ok_or_else(|| {
            BareCompilationError::task_not_found(format!(
                "任务定价列[{position}]引用了不存在的任务索引: {task_index} / \
                 Task-pricing column[{position}] references an unknown task index: {task_index}"
            ))
        })?;
        let resource = problem.resources.get(executor_index).ok_or_else(|| {
            BareCompilationError::resource_not_found(format!(
                "任务定价列[{position}]引用了不存在的执行器索引: {executor_index} / \
                 Task-pricing column[{position}] references an unknown executor index: {executor_index}"
            ))
        })?;
        columns.push(TaskCompilationColumn {
            column_key: format!("pricing-{position}"),
            task_assignments: vec![(task.task_key.clone(), resource.resource_key.clone(), 0.0)],
            cost: 0.0,
            reduced_cost: 0.0,
        });
    }
    validate_pricing_columns_with_cancellation(problem, &columns, checkpoint)
}

/// 逐列校验定价列并观察取消 / Validate pricing columns per column while observing cancellation.
pub fn validate_pricing_columns_with_cancellation<F>(
    problem: &BareSchedulingProblem,
    columns: &[TaskCompilationColumn],
    mut checkpoint: F,
) -> Result<(), BareCompilationError>
where
    F: FnMut() -> bool,
{
    if checkpoint() {
        return Err(BareCompilationError::Cancelled);
    }
    problem.validate()?;
    for column in columns {
        if checkpoint() {
            return Err(BareCompilationError::Cancelled);
        }
        for (task_key, resource_key, _) in &column.task_assignments {
            if checkpoint() {
                return Err(BareCompilationError::Cancelled);
            }
            let task = problem.task(task_key).ok_or_else(|| {
                BareCompilationError::task_not_found(format!(
                    "定价列引用了不存在的任务 / Pricing column references an unknown task: {task_key}"
                ))
            })?;
            if !problem.has_resource(resource_key) {
                return Err(BareCompilationError::resource_not_found(format!(
                    "定价列引用了不存在的资源 / Pricing column references an unknown resource: {resource_key}"
                )));
            }
            if !task.resource_requirements.is_empty() && !task.requires_resource(resource_key) {
                return Err(BareCompilationError::resource_not_found(format!(
                    "任务定价列引用了任务不使用的执行器资源 / Task-pricing column references an executor resource not required by the task: {task_key}, {resource_key}"
                )));
            }
        }
    }
    if checkpoint() {
        return Err(BareCompilationError::Cancelled);
    }
    Ok(())
}

/// 计算一个任务列在固定行结构中的系数 / Compute a task column's coefficients in the fixed row structure.
pub fn task_column_coefficients(
    problem: &BareSchedulingProblem,
    column: &TaskCompilationColumn,
    window_columns: &[TaskCompilationColumn],
) -> Result<BTreeMap<String, f64>, BareCompilationError> {
    let structure = compile_structure(
        problem,
        std::slice::from_ref(column),
        Some(window_columns),
        TaskCompilationObjective::MakespanCost,
    )?;
    let variable_name = format!("col_{}", column.column_key);
    Ok(structure
        .rows
        .into_iter()
        .filter_map(|row| {
            row.terms
                .get(&variable_name)
                .map(|value| (row.name, *value))
        })
        .collect())
}

/// 规划有限候选池的剩余列、固定窗口列和有序定价系数 / Plan remaining finite-pool columns, fixed windows, and ordered pricing coefficients.
pub fn plan_column_generation(
    problem: &BareSchedulingProblem,
    active_columns: &[TaskCompilationColumn],
    window_columns: &[TaskCompilationColumn],
    candidates: &[TaskCompilationColumn],
) -> Result<TaskColumnGenerationPlan, BareCompilationError> {
    problem.validate()?;

    let mut candidate_keys = HashSet::new();
    let mut active_by_key = HashMap::new();
    for column in active_columns {
        if !active_by_key
            .insert(column.column_key.as_str(), column)
            .is_none()
        {
            return Err(BareCompilationError::already_exists(format!(
                "活跃任务列键重复 / Duplicate active task-column key: {}",
                column.column_key
            )));
        }
    }

    let mut remaining_columns = Vec::new();
    for candidate in candidates {
        if !candidate_keys.insert(candidate.column_key.as_str()) {
            return Err(BareCompilationError::already_exists(format!(
                "候选列键重复 / Duplicate candidate column key: {}",
                candidate.column_key
            )));
        }
        if let Some(active) = active_by_key.get(candidate.column_key.as_str()) {
            if *active != candidate {
                return Err(BareCompilationError::already_exists(format!(
                    "候选列与活跃列内容不一致 / Candidate differs from active column: {}",
                    candidate.column_key
                )));
            }
            continue;
        }
        remaining_columns.push(candidate.clone());
    }

    let merged_window_columns = merge_task_columns(
        window_columns
            .iter()
            .chain(active_columns)
            .chain(candidates.iter())
            .cloned(),
    );
    let mut coefficients = BTreeMap::new();
    for column in &remaining_columns {
        let values = task_column_coefficients(problem, column, &merged_window_columns)?;
        if coefficients
            .insert(column.column_key.clone(), (column.cost, values))
            .is_some()
        {
            return Err(BareCompilationError::already_exists(format!(
                "候选列键重复 / Duplicate candidate column key: {}",
                column.column_key
            )));
        }
    }

    Ok(TaskColumnGenerationPlan {
        remaining_columns,
        window_columns: merged_window_columns,
        coefficients,
    })
}

/// 按当前活跃集和给定固定窗口批量计算候选系数 / Batch-compute candidate coefficients for the current active set and supplied fixed windows.
pub fn task_column_coefficients_batch(
    problem: &BareSchedulingProblem,
    window_columns: &[TaskCompilationColumn],
    candidates: &[TaskCompilationColumn],
) -> Result<BTreeMap<String, (f64, BTreeMap<String, f64>)>, BareCompilationError> {
    problem.validate()?;
    let mut coefficients = BTreeMap::new();
    for column in candidates {
        let values = task_column_coefficients(problem, column, window_columns)?;
        if coefficients
            .insert(column.column_key.clone(), (column.cost, values))
            .is_some()
        {
            return Err(BareCompilationError::already_exists(format!(
                "候选列键重复 / Duplicate candidate column key: {}",
                column.column_key
            )));
        }
    }
    Ok(coefficients)
}

/// 注册任务编译模型 / Register the task-compilation model.
pub fn register_model(
    model: &mut MetaModel<f64>,
    problem: &BareSchedulingProblem,
    active_columns: &[TaskCompilationColumn],
    window_columns: Option<&[TaskCompilationColumn]>,
    objective: TaskCompilationObjective,
) -> Result<TaskCompilationStructure, BareCompilationError> {
    register_model_with_policy(
        model,
        problem,
        active_columns,
        window_columns,
        objective,
        ColumnFeasibilityPolicy::BlockInfeasible,
    )
}

/// 按指定列可行性合同注册任务模型 / Register a task model with the specified column-feasibility contract.
pub fn register_model_with_policy(
    model: &mut MetaModel<f64>,
    problem: &BareSchedulingProblem,
    active_columns: &[TaskCompilationColumn],
    window_columns: Option<&[TaskCompilationColumn]>,
    objective: TaskCompilationObjective,
    policy: ColumnFeasibilityPolicy,
) -> Result<TaskCompilationStructure, BareCompilationError> {
    let structure =
        compile_structure_with_policy(problem, active_columns, window_columns, objective, policy)?;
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
                "任务变量注册失败 / Task variable registration failed: {}: {error}",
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
                            "任务约束引用了未知变量 / Task row references unknown variable: {} -> {name}",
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
                    "任务约束注册失败 / Task constraint registration failed: {}: {error}",
                    row.name
                ))
            })?;
    }

    let mut objective_terms = vec![(variables["makespan"], 1.0)];
    if objective == TaskCompilationObjective::MakespanCost {
        for column in active_columns {
            let name = format!("col_{}", column.column_key);
            objective_terms.push((variables[name.as_str()], column.cost));
        }
    }
    model.set_linear_objective_input(
        LinearObjectiveInput::minimize(if objective == TaskCompilationObjective::Rank {
            "minimize_makespan_rank"
        } else {
            "minimize_makespan_cost"
        })
        .terms(objective_terms),
    );
    Ok(structure)
}

/// 从完整任务模型值选择源列，不导出模型内部开始坐标 /
/// Select source columns from complete task-model values without exporting internal start coordinates.
pub fn select_model_columns(
    problem: &BareSchedulingProblem,
    columns: &[TaskCompilationColumn],
    values: &[f64],
    objective: TaskCompilationObjective,
) -> Result<TaskCompilationSelection, crate::domain::bare_recovery::BareRecoveryError> {
    let structure = compile_structure(problem, columns, None, objective)?;
    if values.len() != structure.variables.len() {
        return Err(
            crate::domain::bare_recovery::BareRecoveryError::application(
                "任务列求解值数量与模型变量数量不一致 / Task-column solve value count differs from model variable count",
            ),
        );
    }
    let by_key = columns
        .iter()
        .map(|column| (column.column_key.as_str(), column))
        .collect::<HashMap<_, _>>();
    let selected = structure
        .variables
        .iter()
        .zip(values)
        .filter_map(|(variable, value)| -> Option<TaskCompilationColumn> {
            let key = variable.name.strip_prefix("col_")?;
            if *value <= 0.5 {
                return None;
            }
            by_key.get(key).map(|column| (*column).clone())
        })
        .collect();
    Ok(TaskCompilationSelection { columns: selected })
}

/// 从完整稳定变量表选择源列，不依赖求解器向量顺序 /
/// Select source columns from a complete stable-variable map without relying on solver-vector order.
pub fn select_stable_model_columns(
    problem: &BareSchedulingProblem,
    columns: &[TaskCompilationColumn],
    values: &BTreeMap<String, f64>,
    objective: TaskCompilationObjective,
) -> Result<TaskCompilationSelection, crate::domain::bare_recovery::BareRecoveryError> {
    let structure = compile_structure(problem, columns, None, objective)?;
    if values.len() != structure.variables.len()
        || structure
            .variables
            .iter()
            .any(|variable| !values.contains_key(&variable.name))
    {
        return Err(
            crate::domain::bare_recovery::BareRecoveryError::application(
                "任务列稳定变量表与模型变量集合不一致 / Task-column stable-variable map differs from the model-variable set",
            ),
        );
    }
    if values.values().any(|value| !value.is_finite()) {
        return Err(
            crate::domain::bare_recovery::BareRecoveryError::application(
                "任务列求解值必须有限 / Task-column solve values must be finite",
            ),
        );
    }
    let selected = structure
        .variables
        .iter()
        .filter_map(|variable| {
            let key = variable.name.strip_prefix("col_")?;
            if values.get(&variable.name).copied().unwrap_or(0.0) <= 0.5 {
                return None;
            }
            columns
                .iter()
                .find(|column| column.column_key == key)
                .cloned()
        })
        .collect();
    Ok(TaskCompilationSelection { columns: selected })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::bare_compilation::{
        BarePrecedence, BareResource, BareSchedulingProblem, BareTask, ResourceDemandTotals,
    };

    fn problem() -> BareSchedulingProblem {
        BareSchedulingProblem {
            name: "task".into(),
            tasks: vec![
                BareTask {
                    task_key: "t1".into(),
                    duration: 3.0,
                    earliest_start: 0.0,
                    deadline: None,
                    resource_requirements: vec![("r1".into(), 2.0)],
                    resource_demand_totals: None,
                },
                BareTask {
                    task_key: "t2".into(),
                    duration: 2.0,
                    earliest_start: 0.0,
                    deadline: None,
                    resource_requirements: vec![("r1".into(), 2.0)],
                    resource_demand_totals: None,
                },
            ],
            resources: vec![BareResource {
                resource_key: "r1".into(),
                capacity: 3.0,
                availability: Vec::new(),
                capacities: Vec::new(),
            }],
            precedence_relations: vec![BarePrecedence {
                predecessor_key: "t1".into(),
                successor_key: "t2".into(),
                min_gap: 0.0,
            }],
            time_horizon: Some(10.0),
        }
    }

    fn columns() -> Vec<TaskCompilationColumn> {
        vec![
            TaskCompilationColumn {
                column_key: "capacity_bad".into(),
                task_assignments: vec![
                    ("t1".into(), "r1".into(), 0.0),
                    ("t2".into(), "r1".into(), 0.0),
                ],
                cost: 0.0,
                reduced_cost: 0.0,
            },
            TaskCompilationColumn {
                column_key: "serial_ok".into(),
                task_assignments: vec![
                    ("t1".into(), "r1".into(), 0.0),
                    ("t2".into(), "r1".into(), 3.0),
                ],
                cost: 1.0,
                reduced_cost: 0.0,
            },
        ]
    }

    #[test]
    fn validated_service_columns_keep_historical_feasibility_contract() {
        let mut problem = problem();
        problem.tasks[0].earliest_start = 0.5e-9;
        let columns = columns();
        let strict =
            compile_structure(&problem, &columns, None, TaskCompilationObjective::Rank).unwrap();
        let service = compile_structure_with_policy(
            &problem,
            &columns,
            None,
            TaskCompilationObjective::Rank,
            ColumnFeasibilityPolicy::ValidatedServiceColumns,
        )
        .unwrap();
        assert!(
            strict
                .rows
                .iter()
                .any(|row| row.name == "blocked_serial_ok")
        );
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
                None,
                TaskCompilationObjective::Rank,
                ColumnFeasibilityPolicy::ValidatedServiceColumns,
            )
            .is_err()
        );
    }

    #[test]
    fn builds_ordered_variables_rows_and_capacity_windows() {
        let structure =
            compile_structure(&problem(), &columns(), None, TaskCompilationObjective::Rank)
                .unwrap();
        assert_eq!(
            structure
                .variables
                .iter()
                .map(|variable| variable.name.as_str())
                .collect::<Vec<_>>(),
            vec![
                "start_t1",
                "assign_t1_r1",
                "start_t2",
                "assign_t2_r1",
                "makespan",
                "level_0",
                "level_1",
                "level_2",
                "col_capacity_bad",
                "col_serial_ok",
            ]
        );
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();
        assert_eq!(
            rows["task_compilation_0"].terms,
            BTreeMap::from([
                ("col_capacity_bad".into(), 1.0),
                ("col_serial_ok".into(), 1.0),
            ])
        );
        assert_eq!(rows["cap_r1_0_2"].terms["col_capacity_bad"], 4.0);
        assert_eq!(rows["cap_r1_0_2"].terms["col_serial_ok"], 2.0);
        assert_eq!(
            rows["start_link_t2"].terms,
            BTreeMap::from([("start_t2".into(), 1.0), ("col_serial_ok".into(), -3.0),])
        );
    }

    #[test]
    fn joint_requirements_contribute_to_every_capacity_row() {
        let problem = BareSchedulingProblem {
            name: "joint".into(),
            tasks: vec![BareTask {
                task_key: "t1".into(),
                duration: 3.0,
                earliest_start: 0.0,
                deadline: None,
                resource_requirements: vec![
                    ("machine".into(), 2.0),
                    ("crew".into(), 0.25),
                    ("crew".into(), 0.5),
                ],
                resource_demand_totals: None,
            }],
            resources: vec![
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
            ],
            precedence_relations: Vec::new(),
            time_horizon: Some(3.0),
        };
        let columns = vec![TaskCompilationColumn {
            column_key: "joint".into(),
            task_assignments: vec![("t1".into(), "machine".into(), 0.0)],
            cost: 1.0,
            reduced_cost: 0.0,
        }];

        let structure =
            compile_structure(&problem, &columns, None, TaskCompilationObjective::Rank).unwrap();
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();

        assert_eq!(rows["cap_machine_0_3"].terms["col_joint"], 2.0);
        assert_eq!(rows["cap_crew_0_3"].terms["col_joint"], 0.75);
    }

    #[test]
    fn capacity_rows_use_host_resource_totals() {
        let mut task = BareTask {
            task_key: "t1".into(),
            duration: 3.0,
            earliest_start: 0.0,
            deadline: None,
            resource_requirements: vec![
                ("r1".into(), 1e16),
                ("r1".into(), 1.0),
                ("r1".into(), 1.0),
            ],
            resource_demand_totals: None,
        };
        task.resource_demand_totals = Some(ResourceDemandTotals::new(
            &task.resource_requirements,
            vec![("r1".into(), 1.000_000_000_000_000_2e16)],
        ));
        let problem = BareSchedulingProblem {
            name: "precise".into(),
            tasks: vec![task],
            resources: vec![BareResource {
                resource_key: "r1".into(),
                capacity: 2e16,
                availability: Vec::new(),
                capacities: Vec::new(),
            }],
            precedence_relations: Vec::new(),
            time_horizon: Some(3.0),
        };
        let columns = vec![TaskCompilationColumn {
            column_key: "precise".into(),
            task_assignments: vec![("t1".into(), "r1".into(), 0.0)],
            cost: 1.0,
            reduced_cost: 0.0,
        }];

        let structure =
            compile_structure(&problem, &columns, None, TaskCompilationObjective::Rank).unwrap();
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();

        assert_eq!(
            rows["cap_r1_0_3"].terms["col_precise"],
            1.000_000_000_000_000_2e16
        );
    }

    #[test]
    fn availability_blocks_columns_that_cross_calendar_windows() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].duration = 0.5;
        problem.tasks[0].deadline = Some(2.0);
        problem.resources.truncate(1);
        problem.resources[0].availability = vec![(0.0, 1.0), (1.0, 2.0)];
        problem.precedence_relations.clear();
        let columns = vec![
            TaskCompilationColumn {
                column_key: "inside".into(),
                task_assignments: vec![("t1".into(), "r1".into(), 0.25)],
                cost: 1.0,
                reduced_cost: 0.0,
            },
            TaskCompilationColumn {
                column_key: "outside".into(),
                task_assignments: vec![("t1".into(), "r1".into(), 0.75)],
                cost: -1.0,
                reduced_cost: 0.0,
            },
        ];

        let structure =
            compile_structure(&problem, &columns, None, TaskCompilationObjective::Rank).unwrap();
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();

        // 日历内任务列正常建模，跨相邻窗口的任务列由 Rust 固定为不可选。
        // Calendar-contained task columns remain selectable while adjacent-window crossings are blocked.
        assert!(!rows.contains_key("blocked_inside"));
        assert_eq!(
            rows["blocked_outside"].terms,
            BTreeMap::from([("col_outside".into(), 1.0)])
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
    fn capacity_overrides_split_windows_and_change_rhs_and_candidate_starts() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].resource_requirements = vec![("r1".into(), 1.0)];
        problem.tasks[0].duration = 1.0;
        problem.tasks[0].deadline = Some(4.0);
        problem.resources.truncate(1);
        problem.resources[0].capacity = 2.0;
        problem.resources[0].capacities = vec![(0.0, 2.0, 1.0)];
        problem.precedence_relations.clear();
        problem.time_horizon = Some(4.0);

        let mut unrestricted = problem.clone();
        unrestricted.resources[0].capacities.clear();
        assert_eq!(
            generate_task_candidates(&problem, 10)
                .unwrap()
                .iter()
                .map(|column| column.task_assignments[0].2)
                .collect::<Vec<_>>(),
            vec![0.0, 1.0, 3.0]
        );
        assert_eq!(
            generate_task_candidates(&unrestricted, 10)
                .unwrap()
                .iter()
                .map(|column| column.task_assignments[0].2)
                .collect::<Vec<_>>(),
            vec![0.0, 3.0]
        );

        problem.tasks[0].duration = 2.0;
        problem.tasks[0].deadline = Some(4.0);
        assert_eq!(
            generate_task_candidates(&problem, 10)
                .unwrap()
                .iter()
                .map(|column| column.task_assignments[0].2)
                .collect::<Vec<_>>(),
            vec![0.0, 2.0]
        );
        problem.tasks[0].duration = 1.0;

        let columns = vec![
            TaskCompilationColumn {
                column_key: "reduced".into(),
                task_assignments: vec![("t1".into(), "r1".into(), 0.0)],
                cost: 1.0,
                reduced_cost: 0.0,
            },
            TaskCompilationColumn {
                column_key: "default".into(),
                task_assignments: vec![("t1".into(), "r1".into(), 2.0)],
                cost: 1.0,
                reduced_cost: 0.0,
            },
        ];
        let structure =
            compile_structure(&problem, &columns, None, TaskCompilationObjective::Rank).unwrap();
        let rows: BTreeMap<_, _> = structure
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row))
            .collect();

        assert_eq!(rows["cap_r1_0_1"].rhs, 1.0);
        assert_eq!(rows["cap_r1_1_2"].rhs, 1.0);
        assert_eq!(rows["cap_r1_2_3"].rhs, 2.0);
        assert_eq!(rows["cap_r1_3_4"].rhs, 2.0);
        assert!(rows["cap_r1_0_1"].terms.contains_key("col_reduced"));
        assert!(!rows["cap_r1_0_1"].terms.contains_key("col_default"));
    }

    #[test]
    fn capacity_override_blocks_columns_whose_joint_demand_exceeds_the_window() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].resource_requirements = vec![("r1".into(), 1.0)];
        problem.tasks[0].duration = 1.0;
        problem.tasks[0].deadline = Some(2.0);
        problem.resources.truncate(1);
        problem.resources[0].capacity = 2.0;
        problem.resources[0].capacities = vec![(0.0, 1.0, 0.5)];
        problem.precedence_relations.clear();
        problem.time_horizon = Some(2.0);
        let columns = vec![TaskCompilationColumn {
            column_key: "over-reduced-capacity".into(),
            task_assignments: vec![("t1".into(), "r1".into(), 0.0)],
            cost: 0.0,
            reduced_cost: 0.0,
        }];

        let structure =
            compile_structure(&problem, &columns, None, TaskCompilationObjective::Rank).unwrap();
        let blocked = structure
            .rows
            .iter()
            .find(|row| row.name == "blocked_over-reduced-capacity")
            .unwrap();
        assert_eq!(
            blocked.terms,
            BTreeMap::from([("col_over-reduced-capacity".into(), 1.0)])
        );
    }

    #[test]
    fn capacity_override_member_feasibility_checks_the_reduced_segment() {
        let mut problem = problem();
        problem.tasks.truncate(1);
        problem.tasks[0].resource_requirements = vec![("r1".into(), 2.0)];
        problem.tasks[0].duration = 2.0;
        problem.tasks[0].deadline = Some(4.0);
        problem.resources.truncate(1);
        problem.resources[0].capacity = 2.0;
        problem.resources[0].capacities = vec![(0.0, 1.0, 1.0)];
        problem.precedence_relations.clear();
        problem.time_horizon = Some(4.0);
        let columns = vec![
            TaskCompilationColumn {
                column_key: "crosses-reduced-capacity".into(),
                task_assignments: vec![("t1".into(), "r1".into(), 0.0)],
                cost: 0.0,
                reduced_cost: 0.0,
            },
            TaskCompilationColumn {
                column_key: "default-capacity".into(),
                task_assignments: vec![("t1".into(), "r1".into(), 2.0)],
                cost: 1.0,
                reduced_cost: 0.0,
            },
        ];

        let structure =
            compile_structure(&problem, &columns, None, TaskCompilationObjective::Rank).unwrap();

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
                .any(|row| row.name == "blocked_default-capacity")
        );
    }

    #[test]
    fn registers_exact_task_model_objective_and_detached_windows() {
        let mut model = MetaModel::new("cg_task");
        register_model(
            &mut model,
            &problem(),
            &columns(),
            None,
            TaskCompilationObjective::MakespanCost,
        )
        .unwrap();
        let snapshot = model.linear_model_snapshot().unwrap();
        let variable_ids: BTreeMap<_, _> = snapshot
            .variables
            .iter()
            .map(|variable| (variable.name.as_str(), variable.variable))
            .collect();
        assert_eq!(snapshot.objective[&variable_ids["makespan"]], 1.0);
        assert_eq!(snapshot.objective[&variable_ids["col_serial_ok"]], 1.0);
        let rows: BTreeMap<_, _> = snapshot
            .rows
            .iter()
            .map(|row| (row.source_name.as_str(), row))
            .collect();
        assert_eq!(
            rows["task_compilation_0"].coefficients[&variable_ids["col_capacity_bad"]],
            1.0
        );
        assert_eq!(
            rows["cap_r1_0_2"].coefficients[&variable_ids["col_capacity_bad"]],
            4.0
        );
    }

    #[test]
    fn makespan_cost_rows_precede_task_links() {
        let structure = compile_structure(
            &problem(),
            &columns(),
            None,
            TaskCompilationObjective::MakespanCost,
        )
        .unwrap();
        let rows: Vec<_> = structure.rows.iter().map(|row| row.name.as_str()).collect();
        let position = |name| rows.iter().position(|row| *row == name).unwrap();
        assert!(position("prec_t1_t2") < position("makespan_task_0"));
        assert!(position("makespan_task_0") < position("makespan_task_1"));
        assert!(position("makespan_task_1") < position("start_link_t1"));
        assert!(position("start_link_t1") < position("assign_link_t1_r1"));
    }

    #[test]
    fn rank_uses_completion_levels_instead_of_physical_time() {
        let problem = BareSchedulingProblem {
            name: "rank".into(),
            tasks: vec![BareTask {
                task_key: "t1".into(),
                duration: 1.0,
                earliest_start: 0.0,
                deadline: None,
                resource_requirements: vec![("r1".into(), 1.0)],
                resource_demand_totals: None,
            }],
            resources: vec![BareResource {
                resource_key: "r1".into(),
                capacity: 1.0,
                availability: Vec::new(),
                capacities: Vec::new(),
            }],
            precedence_relations: Vec::new(),
            time_horizon: Some(1_000_000.0),
        };
        let columns = vec![
            TaskCompilationColumn {
                column_key: "early".into(),
                task_assignments: vec![("t1".into(), "r1".into(), 1.0)],
                cost: 1000.0,
                reduced_cost: 0.0,
            },
            TaskCompilationColumn {
                column_key: "late".into(),
                task_assignments: vec![("t1".into(), "r1".into(), 1_000.0)],
                cost: -1000.0,
                reduced_cost: 0.0,
            },
        ];

        let mut model = MetaModel::new("rank_levels");
        register_model(
            &mut model,
            &problem,
            &columns,
            None,
            TaskCompilationObjective::Rank,
        )
        .unwrap();
        let snapshot = model.linear_model_snapshot().unwrap();
        let variable_ids: BTreeMap<_, _> = snapshot
            .variables
            .iter()
            .map(|variable| (variable.name.as_str(), variable.variable))
            .collect();

        assert_eq!(snapshot.objective[&variable_ids["makespan"]], 1.0);
        assert_eq!(
            snapshot
                .objective
                .get(&variable_ids["level_0"])
                .copied()
                .unwrap_or(0.0),
            0.0
        );
        assert_eq!(
            snapshot
                .objective
                .get(&variable_ids["level_1"])
                .copied()
                .unwrap_or(0.0),
            0.0
        );
        let rows: BTreeMap<_, _> = snapshot
            .rows
            .iter()
            .map(|row| (row.source_name.as_str(), row))
            .collect();
        assert_eq!(
            rows["finish_1_0"].coefficients[&variable_ids["level_1"]],
            -1.0
        );
        assert_eq!(
            rows["finish_1_0"].coefficients[&variable_ids["col_late"]],
            1.0
        );
        assert_eq!(
            rows["level_prefix_1"].coefficients[&variable_ids["level_1"]],
            1.0
        );
        assert_eq!(
            rows["level_prefix_1"].coefficients[&variable_ids["level_0"]],
            -1.0
        );
    }

    #[test]
    fn column_coefficients_use_the_same_structure() {
        let columns = columns();
        let coefficients = task_column_coefficients(&problem(), &columns[1], &columns).unwrap();
        assert_eq!(coefficients["task_compilation_0"], 1.0);
        assert_eq!(coefficients["start_link_t2"], -3.0);
        assert_eq!(coefficients["cap_r1_0_2"], 2.0);
    }

    #[test]
    fn stable_model_dictionary_selects_columns_without_vector_order() {
        let problem = problem();
        let columns = columns();
        let values = BTreeMap::from([
            ("start_t1".into(), 0.0),
            ("assign_t1_r1".into(), 1.0),
            ("start_t2".into(), 3.0),
            ("assign_t2_r1".into(), 1.0),
            ("makespan".into(), 2.0),
            ("level_0".into(), 1.0),
            ("level_1".into(), 1.0),
            ("level_2".into(), 0.0),
            ("col_capacity_bad".into(), 0.0),
            ("col_serial_ok".into(), 1.0),
        ]);

        let selected = select_stable_model_columns(
            &problem,
            &columns,
            &values,
            TaskCompilationObjective::Rank,
        )
        .unwrap();
        assert_eq!(selected.columns, vec![columns[1].clone()]);
    }

    #[test]
    fn stable_model_dictionary_rejects_missing_unknown_and_non_finite_values() {
        let columns = columns();
        let values = BTreeMap::from([
            ("start_t1".into(), 0.0),
            ("assign_t1_r1".into(), 1.0),
            ("start_t2".into(), 3.0),
            ("assign_t2_r1".into(), 1.0),
            ("makespan".into(), 2.0),
            ("level_0".into(), 1.0),
            ("level_1".into(), 1.0),
            ("level_2".into(), 0.0),
            ("col_capacity_bad".into(), 0.0),
            ("col_serial_ok".into(), 1.0),
        ]);

        let mut missing = values.clone();
        missing.remove("col_serial_ok");
        assert!(matches!(
            select_stable_model_columns(
                &problem(),
                &columns,
                &missing,
                TaskCompilationObjective::Rank
            ),
            Err(crate::domain::bare_recovery::BareRecoveryError::Application { .. })
        ));

        let mut unknown = values.clone();
        unknown.insert("ghost".into(), 1.0);
        assert!(matches!(
            select_stable_model_columns(
                &problem(),
                &columns,
                &unknown,
                TaskCompilationObjective::Rank
            ),
            Err(crate::domain::bare_recovery::BareRecoveryError::Application { .. })
        ));

        let mut non_finite = values;
        non_finite.insert("col_serial_ok".into(), f64::NAN);
        assert!(matches!(
            select_stable_model_columns(
                &problem(),
                &columns,
                &non_finite,
                TaskCompilationObjective::Rank
            ),
            Err(crate::domain::bare_recovery::BareRecoveryError::Application { .. })
        ));
    }

    #[test]
    fn validation_preserves_duplicate_and_range_errors() {
        let mut duplicate = columns();
        duplicate.push(duplicate[0].clone());
        assert!(matches!(
            validate_columns(&problem(), &duplicate),
            Err(BareCompilationError::AlreadyExists { .. })
        ));

        let mut early = columns();
        early[0].task_assignments[0].2 = -1.0;
        assert!(matches!(
            validate_columns(&problem(), &early),
            Err(BareCompilationError::InvalidInput { .. })
        ));
    }

    #[test]
    fn pricing_validation_uses_task_resource_semantics() {
        let problem = problem();
        let compatible = TaskCompilationColumn {
            column_key: "compatible".into(),
            task_assignments: vec![
                ("t1".into(), "r1".into(), 0.0),
                ("t1".into(), "missing".into(), 0.0),
            ],
            cost: 1.0,
            reduced_cost: 0.0,
        };
        assert!(matches!(
            validate_pricing_columns(&problem, &[compatible]),
            Err(BareCompilationError::ResourceNotFound { .. })
        ));

        let mut taskless = problem;
        taskless.tasks[0].resource_requirements.clear();
        let broad = TaskCompilationColumn {
            column_key: "broad".into(),
            task_assignments: vec![("t1".into(), "r1".into(), 0.0)],
            cost: 1.0,
            reduced_cost: 0.0,
        };
        assert!(validate_pricing_columns(&taskless, &[broad]).is_ok());
    }

    #[test]
    fn pricing_index_validation_resolves_keys_and_observes_cancellation() {
        let problem = problem();
        assert!(validate_pricing_indices(&problem, &[(0, 0), (1, 0)]).is_ok());
        assert!(matches!(
            validate_pricing_indices(&problem, &[(2, 0)]),
            Err(BareCompilationError::TaskNotFound { .. })
        ));
        assert!(matches!(
            validate_pricing_indices(&problem, &[(0, 1)]),
            Err(BareCompilationError::ResourceNotFound { .. })
        ));

        let mut checks = 0;
        let result =
            validate_pricing_indices_with_cancellation(&problem, &[(0, 0), (1, 0)], || {
                checks += 1;
                checks >= 4
            });
        assert!(matches!(result, Err(BareCompilationError::Cancelled)));
        assert_eq!(checks, 4);
    }

    #[test]
    fn pricing_validation_observes_cancellation_before_and_between_columns() {
        let problem = problem();
        let first = TaskCompilationColumn {
            column_key: "first".into(),
            task_assignments: vec![("t1".into(), "r1".into(), 0.0)],
            cost: 1.0,
            reduced_cost: 0.0,
        };
        let second = TaskCompilationColumn {
            column_key: "second".into(),
            task_assignments: vec![("t2".into(), "r1".into(), 0.0)],
            cost: 1.0,
            reduced_cost: 0.0,
        };

        assert!(matches!(
            validate_pricing_columns_with_cancellation(&problem, &[first.clone(), second], || true,),
            Err(BareCompilationError::Cancelled)
        ));

        let mut checks = 0;
        let result = validate_pricing_columns_with_cancellation(&problem, &[first], || {
            checks += 1;
            checks >= 3
        });
        assert!(matches!(result, Err(BareCompilationError::Cancelled)));
        assert_eq!(checks, 3);
    }

    #[test]
    fn zero_starts_do_not_add_an_empty_term() {
        let structure =
            compile_structure(&problem(), &columns(), None, TaskCompilationObjective::Rank)
                .unwrap();
        let row = structure
            .rows
            .iter()
            .find(|row| row.name == "start_link_t1")
            .unwrap();
        assert_eq!(row.terms, BTreeMap::from([("start_t1".into(), 1.0)]));
    }

    #[test]
    fn duplicate_resources_keep_one_capacity_row_from_the_first_entry() {
        let expected =
            compile_structure(&problem(), &columns(), None, TaskCompilationObjective::Rank)
                .unwrap();
        let mut problem = problem();
        problem.resources.push(BareResource {
            resource_key: "r1".into(),
            capacity: 9.0,
            availability: Vec::new(),
            capacities: Vec::new(),
        });

        let structure =
            compile_structure(&problem, &columns(), None, TaskCompilationObjective::Rank).unwrap();
        assert_eq!(structure, expected);
    }

    #[test]
    fn finite_pool_plan_preserves_order_and_merges_windows_by_first_position() {
        let problem = problem();
        let active = vec![columns()[1].clone()];
        let older = TaskCompilationColumn {
            column_key: "older".into(),
            task_assignments: vec![("t1".into(), "r1".into(), 0.0)],
            cost: 5.0,
            reduced_cost: 0.0,
        };
        let repeated_active = active[0].clone();
        let remaining = TaskCompilationColumn {
            column_key: "remaining".into(),
            task_assignments: vec![("t2".into(), "r1".into(), 0.0)],
            cost: 2.0,
            reduced_cost: 0.0,
        };

        let plan = plan_column_generation(
            &problem,
            &active,
            &[older],
            &[repeated_active, remaining.clone()],
        )
        .unwrap();

        assert_eq!(plan.remaining_columns, vec![remaining.clone()]);
        assert_eq!(
            plan.window_columns
                .iter()
                .map(|column| column.column_key.as_str())
                .collect::<Vec<_>>(),
            vec!["older", "serial_ok", "remaining"]
        );
        assert_eq!(plan.window_columns[1].cost, 1.0);
        assert_eq!(
            plan.coefficients.get("remaining").map(|(cost, _)| *cost),
            Some(2.0)
        );
        assert!(
            plan.coefficients["remaining"]
                .1
                .contains_key("task_compilation_1")
        );
    }

    #[test]
    fn finite_pool_plan_distinguishes_duplicate_and_active_conflicts() {
        let problem = problem();
        let active = vec![columns()[1].clone()];
        let duplicate = plan_column_generation(
            &problem,
            &active,
            &active,
            &[columns()[0].clone(), columns()[0].clone()],
        )
        .unwrap_err();
        assert!(matches!(
            duplicate,
            BareCompilationError::AlreadyExists { message }
                if message == "候选列键重复 / Duplicate candidate column key: capacity_bad"
        ));

        let conflict = plan_column_generation(
            &problem,
            &active,
            &active,
            &[TaskCompilationColumn {
                cost: 9.0,
                ..active[0].clone()
            }],
        )
        .unwrap_err();
        assert!(matches!(
            conflict,
            BareCompilationError::AlreadyExists { message }
                if message == "候选列与活跃列内容不一致 / Candidate differs from active column: serial_ok"
        ));
    }

    #[test]
    fn finite_pool_plan_accepts_empty_candidates_and_overwrites_window_values() {
        let problem = problem();
        let active = vec![columns()[1].clone()];
        let empty = plan_column_generation(&problem, &active, &active, &[]).unwrap();
        assert!(empty.remaining_columns.is_empty());
        assert!(empty.coefficients.is_empty());
        assert_eq!(empty.window_columns, active);

        let old_active = TaskCompilationColumn {
            cost: 7.0,
            ..active[0].clone()
        };
        let plan = plan_column_generation(&problem, &active, &[old_active], &[]).unwrap();
        assert_eq!(plan.window_columns.len(), 1);
        assert_eq!(plan.window_columns[0].cost, active[0].cost);
    }

    #[test]
    fn finite_pool_plan_deduplicates_an_identical_active_candidate() {
        let problem = problem();
        let active = vec![columns()[1].clone()];
        let plan =
            plan_column_generation(&problem, &active, &active, &[active[0].clone()]).unwrap();

        assert!(plan.remaining_columns.is_empty());
        assert!(plan.coefficients.is_empty());
        assert_eq!(plan.window_columns, active);
    }

    #[test]
    fn current_window_batch_coefficients_follow_the_supplied_active_structure() {
        let problem = problem();
        let seed = columns()[1].clone();
        let cheap = TaskCompilationColumn {
            column_key: "cheap".into(),
            task_assignments: vec![("t1".into(), "r1".into(), 1.0)],
            cost: 1.0,
            reduced_cost: 0.0,
        };
        let late = TaskCompilationColumn {
            column_key: "late".into(),
            task_assignments: vec![("t2".into(), "r1".into(), 4.0)],
            cost: 0.5,
            reduced_cost: 0.0,
        };
        let initial = plan_column_generation(
            &problem,
            std::slice::from_ref(&seed),
            &[],
            &[cheap.clone(), late.clone()],
        )
        .unwrap();
        assert_eq!(initial.remaining_columns, vec![cheap.clone(), late.clone()]);
        assert_eq!(initial.coefficients.len(), 2);

        let second = plan_column_generation(
            &problem,
            &[seed.clone(), cheap.clone()],
            &initial.window_columns,
            &[cheap.clone(), late.clone()],
        )
        .unwrap();
        assert_eq!(second.remaining_columns, vec![late.clone()]);
        let batch = task_column_coefficients_batch(
            &problem,
            &second.window_columns,
            &second.remaining_columns,
        )
        .unwrap();
        assert_eq!(batch, second.coefficients);
        assert!(!batch.contains_key(&cheap.column_key));
        assert!(batch.contains_key(&late.column_key));
    }

    #[test]
    fn generated_candidates_group_required_resources_and_respect_calendars() {
        let problem = BareSchedulingProblem {
            name: "generated-calendar".into(),
            tasks: vec![BareTask {
                task_key: "a".into(),
                duration: 1.0,
                earliest_start: 1.0,
                deadline: Some(4.0),
                resource_requirements: vec![("r".into(), 1.0), ("s".into(), 0.5)],
                resource_demand_totals: None,
            }],
            resources: vec![
                BareResource {
                    resource_key: "r".into(),
                    capacity: 2.0,
                    availability: vec![(0.0, 2.0), (3.0, 5.0)],
                    capacities: Vec::new(),
                },
                BareResource {
                    resource_key: "s".into(),
                    capacity: 1.0,
                    availability: vec![(0.0, 2.0), (3.0, 5.0)],
                    capacities: Vec::new(),
                },
            ],
            precedence_relations: Vec::new(),
            time_horizon: Some(5.0),
        };

        let generated = generate_task_candidates(&problem, 10).unwrap();

        assert_eq!(
            generated
                .iter()
                .map(|column| {
                    column
                        .task_assignments
                        .iter()
                        .map(|(_, resource, start)| (resource.as_str(), *start))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>(),
            vec![vec![("r", 1.0), ("s", 1.0)], vec![("r", 3.0), ("s", 3.0)],]
        );
        assert_eq!(
            generated
                .iter()
                .map(|column| column.column_key.as_str())
                .collect::<Vec<_>>(),
            vec!["generated_task_0_start_0", "generated_task_0_start_1",]
        );
    }

    #[test]
    fn generated_candidates_propagate_precedence_starts() {
        let mut problem = problem();
        problem.tasks[0].deadline = None;
        problem.tasks[1].deadline = None;
        problem.tasks[0].duration = 1.0;
        problem.tasks[1].duration = 1.0;
        problem.precedence_relations[0].min_gap = 0.5;
        problem.time_horizon = None;

        let generated = generate_task_candidates(&problem, 20).unwrap();
        let successor_starts = generated
            .iter()
            .filter(|column| column.task_assignments[0].0 == "t2")
            .map(|column| column.task_assignments[0].2)
            .collect::<Vec<_>>();

        assert_eq!(successor_starts, vec![0.0, 1.5]);
    }

    #[test]
    fn generated_candidates_fail_when_budget_or_feasibility_is_exhausted() {
        let mut budget_problem = problem();
        budget_problem.precedence_relations.clear();
        budget_problem.tasks.truncate(1);
        budget_problem.tasks[0].duration = 1.0;
        budget_problem.tasks[0].deadline = Some(2.0);
        budget_problem.time_horizon = Some(2.0);
        assert!(matches!(
            generate_task_candidates(&budget_problem, 1),
            Err(BareCompilationError::ResourceExhausted { .. })
        ));
        assert!(matches!(
            generate_task_candidates(&budget_problem, 0),
            Err(BareCompilationError::InvalidInput { .. })
        ));

        let mut cross_window = budget_problem;
        cross_window.tasks[0].duration = 2.0;
        cross_window.resources[0].availability = vec![(0.0, 1.0), (1.0, 2.0)];
        assert!(matches!(
            generate_task_candidates(&cross_window, 10),
            Err(BareCompilationError::InvalidInput { .. })
        ));
    }
}
