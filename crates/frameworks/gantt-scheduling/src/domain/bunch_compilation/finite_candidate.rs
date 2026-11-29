//! 有限束列输入和成员准备 / Finite bunch-column inputs and member preparation.
//!
//! 每个输入成员独立保留；整数与浮点数在时间计算前不合并为 Float64。
//! Each input member remains distinct; integers and floats are not collapsed
//! to Float64 before time calculations.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
use ospf_rust_core::model::{ConstraintRelation, LinearObjectiveInput, MetaModel};
use ospf_rust_core::solver::SolveReport;
use ospf_rust_core::variable::{Binary, VariableRange};

use super::bare_model::{
    BunchReportValidationError, validate_compiled_report_identity_values,
    validate_compiled_report_values,
};
use super::finite_work::{FiniteBunchWorkError, FiniteBunchWorkShape};

/// 保留输入数值类型的有限候选数值 / A finite-candidate number retaining its input type.
#[derive(Clone, Debug, PartialEq)]
pub enum FiniteBunchNumber {
    /// 任意精度整数 / Arbitrary-precision integer.
    Integer(BigInt),
    /// IEEE 754 浮点数 / IEEE 754 floating-point value.
    Float(f64),
}

impl FiniteBunchNumber {
    fn finite(&self) -> bool {
        match self {
            Self::Integer(_) => true,
            Self::Float(value) => value.is_finite(),
        }
    }

    fn ordered(&self) -> bool {
        match self {
            Self::Integer(_) => true,
            Self::Float(value) => !value.is_nan(),
        }
    }

    fn infinity(&self) -> Option<Ordering> {
        match self {
            Self::Float(value) if *value == f64::INFINITY => Some(Ordering::Greater),
            Self::Float(value) if *value == f64::NEG_INFINITY => Some(Ordering::Less),
            _ => None,
        }
    }

    pub(crate) fn rational(&self) -> Option<BigRational> {
        match self {
            Self::Integer(value) => Some(BigRational::from_integer(value.clone())),
            Self::Float(value) => BigRational::from_float(*value),
        }
    }

    pub(crate) fn compare(&self, other: &Self) -> Ordering {
        match (self.infinity(), other.infinity()) {
            (Some(left), Some(right)) => left.cmp(&right),
            (Some(left), None) => left,
            (None, Some(right)) => right.reverse(),
            (None, None) => {
                let left = self.rational().expect("finite ordered number");
                let right = other.rational().expect("finite ordered number");
                (left.numer() * right.denom()).cmp(&(right.numer() * left.denom()))
            }
        }
    }

    fn as_finite_float(&self) -> Option<f64> {
        match self {
            Self::Integer(value) => value.to_f64().filter(|number| number.is_finite()),
            Self::Float(value) => value.is_finite().then_some(*value),
        }
    }

    fn add(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::Integer(left), Self::Integer(right)) => Some(Self::Integer(left + right)),
            _ => {
                let value = self.as_finite_float()? + other.as_finite_float()?;
                value.is_finite().then_some(Self::Float(value))
            }
        }
    }
}

/// 有限束候选使用的任务 / A task used by finite bunch candidates.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchTask {
    /// 非空且唯一的业务键 / Nonempty unique business key.
    pub key: String,
    /// 是否为固定时长任务 / Whether the task has a fixed duration.
    pub fixed: bool,
    /// 任务时长 / Task duration.
    pub duration: FiniteBunchNumber,
    /// 最早开始时间 / Earliest start.
    pub earliest_start: FiniteBunchNumber,
    /// 截止时间 / Deadline.
    pub deadline: FiniteBunchNumber,
    /// 按输入顺序列出的资源需求 / Resource requirements in input order.
    pub requirements: Vec<(String, FiniteBunchNumber)>,
}

/// 有限束候选使用的资源 / A resource used by finite bunch candidates.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchResource {
    /// 非空且唯一的业务键 / Nonempty unique business key.
    pub key: String,
    /// 可用容量 / Available capacity.
    pub capacity: FiniteBunchNumber,
    /// 可用时间窗；空表示不受限制 / Availability windows; empty means unrestricted.
    pub availability: Vec<(FiniteBunchNumber, FiniteBunchNumber)>,
    /// 非重叠半开容量覆盖 / Non-overlapping half-open capacity overrides.
    pub capacities: Vec<(FiniteBunchNumber, FiniteBunchNumber, FiniteBunchNumber)>,
}

/// 有限束成员之间的先后关系 / A precedence relation between finite bunch members.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchPrecedence {
    /// 前驱任务键 / Predecessor task key.
    pub predecessor: String,
    /// 后继任务键 / Successor task key.
    pub successor: String,
    /// 最小时间间隔 / Minimum time gap.
    pub gap: FiniteBunchNumber,
}

/// 有限束候选的问题快照 / Problem snapshot for finite bunch candidates.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchProblem {
    /// 问题名称 / Problem name.
    pub name: String,
    /// 按输入顺序排列的任务 / Tasks in input order.
    pub tasks: Vec<FiniteBunchTask>,
    /// 按输入顺序排列的资源 / Resources in input order.
    pub resources: Vec<FiniteBunchResource>,
    /// 按输入顺序排列的先后关系 / Precedence relations in input order.
    pub precedences: Vec<FiniteBunchPrecedence>,
    /// 调度时间范围 / Scheduling horizon.
    pub horizon: FiniteBunchNumber,
}

/// 一个有限束列的原始快照 / Original snapshot of one finite bunch column.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchColumn {
    /// 非空且唯一的列键 / Nonempty unique column key.
    pub key: String,
    /// 按输入顺序排列的任务键和开始时间 / Task keys and starts in input order.
    pub assignments: Vec<(String, FiniteBunchNumber)>,
    /// 列指定的资源键 / Resource assigned to the column.
    pub resource: String,
    /// 精确保留的列成本 / Column cost retained exactly.
    pub cost: FiniteBunchNumber,
    /// 精确保留的定价成本 / Reduced cost retained exactly.
    pub reduced_cost: FiniteBunchNumber,
}

/// 有限束列准备失败 / Failure preparing a finite bunch-column model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FiniteBunchError {
    /// 输入不符合旧合同 / Input violates the legacy contract.
    Invalid,
    /// 输入属于明确不支持的业务域 / Input belongs to an explicitly unsupported domain.
    Unsupported,
    /// 同一任务的资源分配重复 / A task-resource assignment is duplicated.
    DuplicateTaskResource,
    /// 数值计算或转换丢失了业务信息 / Numeric operations or conversion lose business information.
    DataLoss,
    /// 工作预算不足 / Work budget exhausted.
    ResourceExhausted,
    /// 模型注册失败 / Model registration failed.
    Modeling,
    /// 求解结果不能通过原域复核 / A solver selection fails source-domain validation.
    InvalidSelection,
}

/// 一个独立的已准备成员 / One independently prepared member.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchMember {
    /// 原始列下标 / Original column index.
    pub column_index: usize,
    /// 原始成员下标；空列的占位成员为 `None` / Original member index, or `None` for an empty-column placeholder.
    pub member_index: Option<usize>,
    /// 问题任务下标；空列为 `None` / Problem task index, or `None` for an empty column.
    pub task_index: Option<usize>,
    /// 原始开始时间 / Original start time.
    pub start: FiniteBunchNumber,
    /// 按 Python 数值规则得到的结束时间 / End computed using Python numeric rules.
    pub end: FiniteBunchNumber,
    /// 按输入顺序保留的资源下标与精确用量 / Resource indices and exact amounts in input order.
    pub requirements: Vec<(usize, BigRational)>,
    /// 是否满足任务窗口、范围及全部资源的可用窗口 / Whether all task and resource windows allow the member.
    pub allowed: bool,
}

/// 已验证的有限束列及成员快照 / Validated finite bunch columns and member snapshots.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedFiniteBunch {
    /// 不可变的问题快照 / Immutable problem snapshot.
    problem: FiniteBunchProblem,
    /// 按输入顺序保留的列 / Original columns in input order.
    columns: Vec<FiniteBunchColumn>,
    /// 每列独立成员的下标；空列含一个占位成员 / Member indices per column; empty columns have one placeholder.
    groups: Vec<Vec<usize>>,
    /// 按列及成员顺序保留的全部成员 / All members in column/member order.
    members: Vec<FiniteBunchMember>,
    /// 不能同时选择的成员对；自反对表示该成员不可选 / Incompatible member pairs; a self-pair blocks that member.
    incompatible: Vec<(usize, usize)>,
}

impl PreparedFiniteBunch {
    /// 读取不可变问题快照 / Read the immutable problem snapshot.
    pub fn problem(&self) -> &FiniteBunchProblem {
        &self.problem
    }

    /// 按输入顺序读取原始列 / Read original columns in input order.
    pub fn columns(&self) -> &[FiniteBunchColumn] {
        &self.columns
    }

    /// 按列读取成员下标 / Read member indices grouped by column.
    pub fn groups(&self) -> &[Vec<usize>] {
        &self.groups
    }

    /// 按输入顺序读取已准备成员 / Read prepared members in input order.
    pub fn members(&self) -> &[FiniteBunchMember] {
        &self.members
    }
}

fn nonnegative(value: &FiniteBunchNumber) -> bool {
    value.ordered() && value.compare(&FiniteBunchNumber::Integer(BigInt::zero())) != Ordering::Less
}

fn resource_capacity_during(
    resource: &FiniteBunchResource,
    start: &FiniteBunchNumber,
    end: &FiniteBunchNumber,
) -> FiniteBunchNumber {
    if start.compare(end) != Ordering::Less {
        return FiniteBunchNumber::Integer(BigInt::zero());
    }
    resource
        .capacities
        .iter()
        .filter(|(override_start, override_end, _)| {
            override_start.compare(end) == Ordering::Less
                && start.compare(override_end) == Ordering::Less
        })
        .fold(
            resource.capacity.clone(),
            |capacity, (_, _, override_capacity)| {
                if override_capacity.compare(&capacity) == Ordering::Less {
                    override_capacity.clone()
                } else {
                    capacity
                }
            },
        )
}

fn member_allowed(
    task: &FiniteBunchTask,
    resources: &[FiniteBunchResource],
    requirements: &[(usize, BigRational)],
    start: &FiniteBunchNumber,
    end: &FiniteBunchNumber,
    horizon: &FiniteBunchNumber,
) -> bool {
    nonnegative(start)
        && start.compare(&task.earliest_start) != Ordering::Less
        && end.compare(&task.deadline) != Ordering::Greater
        && end.compare(horizon) != Ordering::Greater
        && requirements.iter().all(|(index, demand)| {
            let resource = &resources[*index];
            let windows = &resource.availability;
            let available = windows.is_empty()
                || windows.iter().any(|(window_start, window_end)| {
                    window_start.compare(start) != Ordering::Greater
                        && end.compare(window_end) != Ordering::Greater
                });
            available
                && capacity_segments(resource, start, end).iter().all(
                    |(segment_start, segment_end)| {
                        ratio_order(
                            demand,
                            &resource_capacity_during(resource, segment_start, segment_end)
                                .rational()
                                .expect("validated finite capacity"),
                        ) != Ordering::Greater
                    },
                )
        })
}

/// 校验原始有限束列并保留每个成员 / Validate finite bunch inputs and retain each member.
pub fn prepare_finite_bunch(
    problem: FiniteBunchProblem,
    columns: Vec<FiniteBunchColumn>,
    max_work: u64,
) -> Result<PreparedFiniteBunch, FiniteBunchError> {
    prepare_finite_bunch_with_column_shape(problem, columns, true, max_work)
}

/// 校验传输形状并按旧合同顺序准备有限束列 / Validate the transport shape in legacy domain order.
pub fn prepare_finite_bunch_with_column_shape(
    problem: FiniteBunchProblem,
    columns: Vec<FiniteBunchColumn>,
    columns_shape_valid: bool,
    max_work: u64,
) -> Result<PreparedFiniteBunch, FiniteBunchError> {
    prepare_finite_candidates(problem, columns, None, columns_shape_valid, max_work)
}

/// 有限任务列的目标口径 / Objective mode for finite task candidates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FiniteTaskMode {
    Rank,
    MakespanCost,
}

/// 与束列共享的成员准备逻辑 / Shared member preparation for bunch and task candidates.
pub(crate) fn prepare_finite_candidates(
    problem: FiniteBunchProblem,
    columns: Vec<FiniteBunchColumn>,
    task_resources: Option<(&[Vec<String>], FiniteTaskMode)>,
    columns_shape_valid: bool,
    max_work: u64,
) -> Result<PreparedFiniteBunch, FiniteBunchError> {
    if problem.tasks.is_empty() || !nonnegative(&problem.horizon) {
        return Err(FiniteBunchError::Invalid);
    }
    let mut tasks = HashMap::new();
    for (index, task) in problem.tasks.iter().enumerate() {
        if task.key.is_empty() || tasks.insert(task.key.as_str(), index).is_some() {
            return Err(FiniteBunchError::Invalid);
        }
    }
    let mut resources = HashMap::new();
    for (index, resource) in problem.resources.iter().enumerate() {
        if resource.key.is_empty() || resources.insert(resource.key.as_str(), index).is_some() {
            return Err(FiniteBunchError::Invalid);
        }
    }
    for task in &problem.tasks {
        if !task.fixed {
            return Err(FiniteBunchError::Unsupported);
        }
        if !task.duration.finite()
            || !nonnegative(&task.duration)
            || !task.earliest_start.ordered()
            || !task.deadline.ordered()
        {
            return Err(FiniteBunchError::Invalid);
        }
        for (key, amount) in &task.requirements {
            if !resources.contains_key(key.as_str()) || !amount.finite() || !nonnegative(amount) {
                return Err(FiniteBunchError::Invalid);
            }
        }
    }
    for resource in &problem.resources {
        if !resource.capacity.finite() || !nonnegative(&resource.capacity) {
            return Err(FiniteBunchError::Invalid);
        }
        if resource.availability.iter().any(|(start, end)| {
            !start.ordered() || !end.ordered() || start.compare(end) == Ordering::Greater
        }) {
            return Err(FiniteBunchError::Invalid);
        }
        let windows = resource.availability.iter().collect::<Vec<_>>();
        let covers = |start: &FiniteBunchNumber, end: &FiniteBunchNumber| {
            windows.is_empty()
                || windows.iter().any(|(window_start, window_end)| {
                    window_start.compare(start) != Ordering::Greater
                        && end.compare(window_end) != Ordering::Greater
                })
        };
        let mut previous_end = None;
        for (start, end, capacity) in &resource.capacities {
            if !start.finite()
                || !end.finite()
                || !capacity.finite()
                || !nonnegative(capacity)
                || start.compare(end) != Ordering::Less
                || previous_end
                    .as_ref()
                    .is_some_and(|previous| start.compare(previous) == Ordering::Less)
            {
                return Err(FiniteBunchError::Invalid);
            }
            if !covers(start, end) {
                return Err(FiniteBunchError::Invalid);
            }
            previous_end = Some(end.clone());
        }
    }
    for relation in &problem.precedences {
        if !tasks.contains_key(relation.predecessor.as_str())
            || !tasks.contains_key(relation.successor.as_str())
            || !relation.gap.finite()
        {
            return Err(FiniteBunchError::Invalid);
        }
    }
    if !columns_shape_valid {
        return Err(FiniteBunchError::Invalid);
    }
    if task_resources.is_some_and(|(assignments, _)| {
        assignments.len() != columns.len()
            || assignments
                .iter()
                .zip(&columns)
                .any(|(resources, column)| resources.len() != column.assignments.len())
    }) {
        return Err(FiniteBunchError::Invalid);
    }
    let shape = FiniteBunchWorkShape {
        members_per_column: columns
            .iter()
            .map(|column| column.assignments.len())
            .collect(),
        requirements_per_task: problem
            .tasks
            .iter()
            .map(|task| task.requirements.len())
            .collect(),
        windows_per_resource: problem
            .resources
            .iter()
            .map(|resource| {
                resource
                    .availability
                    .len()
                    .saturating_add(resource.capacities.len())
            })
            .collect(),
        precedence_count: problem.precedences.len(),
    };
    let budget = if task_resources.is_some() {
        shape.validate_task_budget(max_work)
    } else {
        shape.validate_budget(max_work)
    };
    budget.map_err(|error| match error {
        FiniteBunchWorkError::InvalidBudget => FiniteBunchError::Invalid,
        FiniteBunchWorkError::Exhausted => FiniteBunchError::ResourceExhausted,
    })?;

    let max_float = BigRational::from_float(f64::MAX).expect("finite maximum");
    let mut seen = HashSet::new();
    let mut groups = Vec::with_capacity(columns.len());
    let mut members = Vec::new();
    for (column_index, column) in columns.iter().enumerate() {
        if column.key.is_empty()
            || !seen.insert(column.key.as_str())
            || !column.cost.finite()
            || !column.reduced_cost.finite()
        {
            return Err(FiniteBunchError::Invalid);
        }
        let bunch_resource = if task_resources.is_none() {
            Some(
                *resources
                    .get(column.resource.as_str())
                    .ok_or(FiniteBunchError::Invalid)?,
            )
        } else {
            None
        };
        let mut group = Vec::with_capacity(column.assignments.len().max(1));
        for (member_index, (key, start)) in column.assignments.iter().enumerate() {
            let task_index = *tasks.get(key.as_str()).ok_or(FiniteBunchError::Invalid)?;
            let assigned = task_resources
                .map(|(assignments, _)| assignments[column_index][member_index].as_str())
                .unwrap_or(column.resource.as_str());
            let resource_index = if let Some(index) = bunch_resource {
                index
            } else {
                *resources.get(assigned).ok_or(FiniteBunchError::Invalid)?
            };
            if !start.finite() {
                return Err(FiniteBunchError::Invalid);
            }
            let task = &problem.tasks[task_index];
            if !task.requirements.is_empty()
                && !task.requirements.iter().any(|(key, _)| key == assigned)
            {
                return Err(FiniteBunchError::Unsupported);
            }
            let end = start.add(&task.duration).ok_or(FiniteBunchError::Invalid)?;
            let duration_order = task
                .duration
                .compare(&FiniteBunchNumber::Integer(BigInt::zero()));
            if (duration_order == Ordering::Equal && end.compare(start) != Ordering::Equal)
                || (duration_order == Ordering::Greater && end.compare(start) != Ordering::Greater)
            {
                return Err(FiniteBunchError::DataLoss);
            }
            let requirements = if task.requirements.is_empty() {
                vec![(resource_index, BigRational::from_integer(BigInt::from(1)))]
            } else {
                task.requirements
                    .iter()
                    .map(|(key, amount)| {
                        (
                            resources[key.as_str()],
                            amount.rational().expect("finite requirement"),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            let mut totals: HashMap<usize, BigRational> = HashMap::new();
            for (resource, amount) in &requirements {
                if amount.numer() * max_float.denom() > max_float.numer() * amount.denom() {
                    return Err(FiniteBunchError::DataLoss);
                }
                if end.compare(start) == Ordering::Greater {
                    let total = totals.entry(*resource).or_insert_with(BigRational::zero);
                    *total += amount;
                    if total.numer() * max_float.denom() > max_float.numer() * total.denom() {
                        return Err(FiniteBunchError::DataLoss);
                    }
                }
            }
            group.push(members.len());
            members.push(FiniteBunchMember {
                column_index,
                member_index: Some(member_index),
                task_index: Some(task_index),
                start: start.clone(),
                allowed: member_allowed(
                    task,
                    &problem.resources,
                    &requirements,
                    start,
                    &end,
                    &problem.horizon,
                ),
                end,
                requirements,
            });
        }
        if group.is_empty() {
            group.push(members.len());
            members.push(FiniteBunchMember {
                column_index,
                member_index: None,
                task_index: None,
                start: FiniteBunchNumber::Integer(BigInt::zero()),
                end: FiniteBunchNumber::Integer(BigInt::zero()),
                requirements: Vec::new(),
                allowed: true,
            });
        }
        groups.push(group);
    }
    if task_resources.is_some_and(|(_, mode)| mode == FiniteTaskMode::MakespanCost) {
        let mut merged_members: Vec<FiniteBunchMember> = Vec::with_capacity(members.len());
        let mut merged_groups = Vec::with_capacity(groups.len());
        for group in &groups {
            let mut merged_group = Vec::with_capacity(group.len());
            let mut task_indices = HashMap::new();
            for &index in group {
                let member = &members[index];
                let Some(task_index) = member.task_index else {
                    merged_group.push(merged_members.len());
                    merged_members.push(member.clone());
                    continue;
                };
                if let Some(&prior_index) = task_indices.get(&task_index) {
                    let prior: &mut FiniteBunchMember = &mut merged_members[prior_index];
                    if prior.start.compare(&member.start) != Ordering::Equal
                        || prior.end.compare(&member.end) != Ordering::Equal
                    {
                        return Err(FiniteBunchError::Invalid);
                    }
                    if !problem.tasks[task_index].requirements.is_empty()
                        || member.requirements.iter().any(|(resource, _)| {
                            prior
                                .requirements
                                .iter()
                                .any(|(existing, _)| existing == resource)
                        })
                    {
                        return Err(FiniteBunchError::DuplicateTaskResource);
                    }
                    prior
                        .requirements
                        .extend(member.requirements.iter().cloned());
                    prior.allowed &= member.allowed;
                } else {
                    task_indices.insert(task_index, merged_members.len());
                    merged_group.push(merged_members.len());
                    merged_members.push(member.clone());
                }
            }
            merged_groups.push(merged_group);
        }
        members = merged_members;
        groups = merged_groups;
    }
    let mut incompatible = Vec::new();
    for relation in &problem.precedences {
        let predecessor = tasks[relation.predecessor.as_str()];
        let successor = tasks[relation.successor.as_str()];
        for (left_index, left) in members
            .iter()
            .enumerate()
            .filter(|(_, member)| member.task_index == Some(predecessor))
        {
            let end_with_gap = left
                .end
                .add(&relation.gap)
                .ok_or(FiniteBunchError::Invalid)?;
            let gap_order = relation
                .gap
                .compare(&FiniteBunchNumber::Integer(BigInt::zero()));
            let result_order = end_with_gap.compare(&left.end);
            if (gap_order == Ordering::Equal && result_order != Ordering::Equal)
                || (gap_order == Ordering::Greater && result_order != Ordering::Greater)
                || (gap_order == Ordering::Less && result_order != Ordering::Less)
            {
                return Err(FiniteBunchError::DataLoss);
            }
            for (right_index, right) in members
                .iter()
                .enumerate()
                .filter(|(_, member)| member.task_index == Some(successor))
            {
                if end_with_gap.compare(&right.start) == Ordering::Greater {
                    incompatible.push((left_index, right_index));
                }
            }
        }
    }
    let prepared = PreparedFiniteBunch {
        problem,
        columns,
        groups,
        members,
        incompatible,
    };
    if legacy_activity_work(&prepared, task_resources.is_some()).is_none_or(|work| work > max_work)
    {
        return Err(FiniteBunchError::ResourceExhausted);
    }
    Ok(prepared)
}

// 旧有限候选还经过活动模型预算检查；保留该独立门限及溢出行为。
// The legacy finite-candidate path also applied the activity-model budget.
fn legacy_activity_work(prepared: &PreparedFiniteBunch, task_columns: bool) -> Option<u64> {
    let members = u64::try_from(prepared.members.len()).ok()?;
    let resources = u64::try_from(prepared.problem.resources.len()).ok()?;
    let tasks = u64::try_from(prepared.problem.tasks.len()).ok()?;
    let groups = u64::try_from(prepared.groups.len()).ok()?;
    let levels = if task_columns {
        u64::try_from(task_completion_levels(prepared).len()).ok()?
    } else {
        0
    };
    let activities = members.checked_add(levels)?;
    let choices = activities.checked_mul(2)?;
    let uses = prepared.members.iter().try_fold(0_u64, |total, member| {
        total.checked_add(
            u64::try_from(member.requirements.len())
                .ok()?
                .checked_mul(2)?,
        )
    })?;
    let events = uses.checked_mul(2)?.checked_add(2)?;
    let resource_work = resources
        .checked_mul(events)?
        .checked_mul(choices.checked_add(1)?)?;
    let links = members.checked_sub(groups)?;
    let blocked = u64::try_from(
        prepared
            .groups
            .iter()
            .filter(|group| group.iter().any(|index| !prepared.members[*index].allowed))
            .count(),
    )
    .ok()?;
    let incompatible = u64::try_from(prepared.incompatible.len()).ok()?;
    let finishes = if task_columns {
        u64::try_from(
            prepared
                .members
                .iter()
                .filter(|member| {
                    member.task_index.is_some()
                        && member
                            .end
                            .compare(&FiniteBunchNumber::Integer(BigInt::zero()))
                            == Ordering::Greater
                })
                .count(),
        )
        .ok()?
    } else {
        0
    };
    let prefixes = levels.saturating_sub(1);
    let rows = links
        .checked_add(blocked)?
        .checked_add(tasks)?
        .checked_add(incompatible)?
        .checked_add(finishes)?
        .checked_add(prefixes)?;
    let covered_members = u64::try_from(
        prepared
            .members
            .iter()
            .filter(|member| member.task_index.is_some())
            .count(),
    )
    .ok()?;
    let conflict_terms = prepared
        .incompatible
        .iter()
        .try_fold(0_u64, |total, (left, right)| {
            total.checked_add(if left == right { 1 } else { 2 })
        })?;
    let row_terms = links
        .checked_mul(2)?
        .checked_add(blocked)?
        .checked_add(covered_members)?
        .checked_add(conflict_terms)?
        .checked_add(finishes.checked_mul(2)?)?
        .checked_add(prefixes.checked_mul(2)?)?;
    let row_work = rows
        .checked_mul(choices.checked_add(1)?)?
        .checked_mul(2)?
        .checked_add(row_terms.checked_mul(2)?)?;
    resource_work
        .checked_add(row_work)?
        .checked_add(choices)?
        .checked_add(activities)? // modes
        .checked_add(uses)?
        .checked_add(activities)?
        .checked_add(resources)
}

pub(crate) fn task_completion_levels(prepared: &PreparedFiniteBunch) -> Vec<FiniteBunchNumber> {
    let zero = FiniteBunchNumber::Integer(BigInt::zero());
    let mut levels = prepared
        .members
        .iter()
        .filter(|member| {
            member.task_index.is_some() && member.end.compare(&zero) == Ordering::Greater
        })
        .map(|member| member.end.clone())
        .collect::<Vec<_>>();
    levels.sort_by(FiniteBunchNumber::compare);
    levels.dedup_by(|left, right| left.compare(right) == Ordering::Equal);
    levels
}

/// 一条保留精确系数的有限束列约束 / One finite-bunch row retaining exact coefficients.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchRow {
    /// 约束名称 / Row name.
    pub name: String,
    /// 成员变量下标与精确系数 / Member-variable indices and exact coefficients.
    pub terms: Vec<(usize, BigRational)>,
    /// 比较关系 / Constraint relation.
    pub relation: ConstraintRelation,
    /// 精确右端值 / Exact right-hand side.
    pub rhs: BigRational,
}

/// 不依赖求解器的有限束列结构 / Solver-independent finite bunch structure.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchStructure {
    /// 与成员一一对应的目标系数 / Objective coefficients in member order.
    pub objective: Vec<BigRational>,
    /// 列同步、覆盖、窗口、先后关系及容量约束 / Synchronization, coverage, window, precedence and capacity rows.
    pub rows: Vec<FiniteBunchRow>,
}

fn integer(value: i64) -> BigRational {
    BigRational::from_integer(BigInt::from(value))
}

fn ratio_order(left: &BigRational, right: &BigRational) -> Ordering {
    (left.numer() * right.denom()).cmp(&(right.numer() * left.denom()))
}

fn member_active(member: &FiniteBunchMember, point: &FiniteBunchNumber) -> bool {
    member.task_index.is_some()
        && member.start.compare(point) != Ordering::Greater
        && point.compare(&member.end) == Ordering::Less
}

fn event_points(prepared: &PreparedFiniteBunch) -> Vec<FiniteBunchNumber> {
    let mut points = prepared
        .members
        .iter()
        .filter(|member| {
            member.task_index.is_some() && member.start.compare(&member.end) == Ordering::Less
        })
        .map(|member| member.start.clone())
        .collect::<Vec<_>>();
    points.extend(prepared.problem.resources.iter().flat_map(|resource| {
        resource
            .capacities
            .iter()
            .flat_map(|(start, end, _)| [start.clone(), end.clone()])
    }));
    points.sort_by(FiniteBunchNumber::compare);
    points.dedup_by(|left, right| left.compare(right) == Ordering::Equal);
    points
}

fn capacity_segments(
    resource: &FiniteBunchResource,
    start: &FiniteBunchNumber,
    end: &FiniteBunchNumber,
) -> Vec<(FiniteBunchNumber, FiniteBunchNumber)> {
    if start.compare(end) != Ordering::Less {
        return Vec::new();
    }
    let mut points = vec![start.clone()];
    points.extend(
        resource
            .capacities
            .iter()
            .flat_map(|(override_start, override_end, _)| {
                [override_start.clone(), override_end.clone()]
            })
            .filter(|point| {
                start.compare(point) == Ordering::Less && point.compare(end) == Ordering::Less
            }),
    );
    points.push(end.clone());
    points.sort_by(FiniteBunchNumber::compare);
    points.dedup_by(|left, right| left.compare(right) == Ordering::Equal);
    points
        .iter()
        .cloned()
        .zip(points.iter().skip(1).cloned())
        .collect()
}

/// 生成有限束列模型结构，不改变通用排程模型 / Compile a finite-bunch structure without modifying the general scheduling model.
pub fn compile_finite_bunch(prepared: &PreparedFiniteBunch) -> FiniteBunchStructure {
    let mut objective = vec![integer(0); prepared.members.len()];
    let mut rows = Vec::new();
    for (column_index, group) in prepared.groups.iter().enumerate() {
        let anchor = group[0];
        objective[anchor] = prepared.columns[column_index]
            .cost
            .rational()
            .expect("validated finite cost");
        for (offset, member) in group.iter().copied().enumerate().skip(1) {
            rows.push(FiniteBunchRow {
                name: format!("finite_link_{column_index}_{offset}"),
                terms: vec![(anchor, integer(1)), (member, integer(-1))],
                relation: ConstraintRelation::Equal,
                rhs: integer(0),
            });
        }
        if group.iter().any(|index| !prepared.members[*index].allowed) {
            rows.push(FiniteBunchRow {
                name: format!("finite_blocked_{column_index}"),
                terms: vec![(anchor, integer(1))],
                relation: ConstraintRelation::LessEqual,
                rhs: integer(0),
            });
        }
    }
    for task_index in 0..prepared.problem.tasks.len() {
        rows.push(FiniteBunchRow {
            name: format!("finite_coverage_{task_index}"),
            terms: prepared
                .members
                .iter()
                .enumerate()
                .filter_map(|(index, member)| {
                    (member.task_index == Some(task_index)).then(|| (index, integer(1)))
                })
                .collect(),
            relation: ConstraintRelation::GreaterEqual,
            rhs: integer(1),
        });
    }
    for (index, &(left, right)) in prepared.incompatible.iter().enumerate() {
        let (terms, rhs) = if left == right {
            (vec![(left, integer(1))], integer(0))
        } else {
            (vec![(left, integer(1)), (right, integer(1))], integer(1))
        };
        rows.push(FiniteBunchRow {
            name: format!("finite_precedence_{index}"),
            terms,
            relation: ConstraintRelation::LessEqual,
            rhs,
        });
    }
    let points = event_points(prepared);
    for (resource_index, resource) in prepared.problem.resources.iter().enumerate() {
        for (point_index, point) in points.iter().enumerate() {
            let mut terms: BTreeMap<usize, BigRational> = BTreeMap::new();
            for (member_index, member) in prepared.members.iter().enumerate() {
                if member_active(member, point) {
                    for (_, amount) in member
                        .requirements
                        .iter()
                        .filter(|(index, _)| *index == resource_index)
                    {
                        *terms.entry(member_index).or_insert_with(BigRational::zero) += amount;
                    }
                }
            }
            terms.retain(|_, amount| !amount.is_zero());
            if !terms.is_empty() {
                rows.push(FiniteBunchRow {
                    name: format!("finite_capacity_{resource_index}_{point_index}"),
                    terms: terms.into_iter().collect(),
                    relation: ConstraintRelation::LessEqual,
                    rhs: resource
                        .capacities
                        .iter()
                        .filter(|(start, end, _)| {
                            start.compare(point) != Ordering::Greater
                                && point.compare(end) == Ordering::Less
                        })
                        .map(|(_, _, capacity)| capacity)
                        .fold(resource.capacity.clone(), |capacity, override_capacity| {
                            if override_capacity.compare(&capacity) == Ordering::Less {
                                override_capacity.clone()
                            } else {
                                capacity
                            }
                        })
                        .rational()
                        .expect("validated finite capacity"),
                });
            }
        }
    }
    FiniteBunchStructure { objective, rows }
}

fn exact_solver_value(value: &BigRational) -> Result<f64, FiniteBunchError> {
    let converted = value
        .to_f64()
        .filter(|value| value.is_finite())
        .ok_or(FiniteBunchError::DataLoss)?;
    let roundtrip = BigRational::from_float(converted).ok_or(FiniteBunchError::DataLoss)?;
    if ratio_order(value, &roundtrip) != Ordering::Equal {
        return Err(FiniteBunchError::DataLoss);
    }
    Ok(converted)
}

/// 把已准备的有限束列结构注册到唯一 Rust 模型 / Register prepared finite bunch rows in the Rust-owned model.
pub fn register_finite_bunch(
    model: &mut MetaModel<f64>,
    prepared: &PreparedFiniteBunch,
) -> Result<FiniteBunchStructure, FiniteBunchError> {
    let structure = compile_finite_bunch(prepared);
    register_finite_structure(model, &structure, "minimize_finite_bunch_cost")?;
    Ok(structure)
}

pub(crate) fn register_finite_structure(
    model: &mut MetaModel<f64>,
    structure: &FiniteBunchStructure,
    objective_name: &str,
) -> Result<(), FiniteBunchError> {
    let objective = structure
        .objective
        .iter()
        .map(exact_solver_value)
        .collect::<Result<Vec<_>, _>>()?;
    let rows = structure
        .rows
        .iter()
        .map(|row| {
            let terms = row
                .terms
                .iter()
                .map(|(index, value)| Ok((*index, exact_solver_value(value)?)))
                .collect::<Result<Vec<_>, FiniteBunchError>>()?;
            Ok((terms, exact_solver_value(&row.rhs)?))
        })
        .collect::<Result<Vec<_>, FiniteBunchError>>()?;
    let variables = (0..structure.objective.len())
        .map(|index| {
            model
                .register_auto_variable_with_range::<Binary>(
                    &format!("finite_member_{index}"),
                    VariableRange::bounded(0.0, 1.0),
                )
                .map_err(|_| FiniteBunchError::Modeling)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (row, (terms, rhs)) in structure.rows.iter().zip(rows) {
        let terms = terms
            .into_iter()
            .map(|(index, value)| (variables[index], value))
            .collect::<Vec<_>>();
        model
            .add_linear_constraint(&terms, row.relation, rhs, &row.name)
            .map_err(|_| FiniteBunchError::Modeling)?;
    }
    model.set_linear_objective_input(
        LinearObjectiveInput::minimize(objective_name).terms(variables.into_iter().zip(objective)),
    );
    Ok(())
}

/// 原始有限列选择及其精确费用 / Source-column selection and its exact cost.
#[derive(Clone, Debug, PartialEq)]
pub struct FiniteBunchSelection {
    /// 所选列在输入中的下标，保持输入顺序 / Input indices of selected columns, in input order.
    pub column_indices: Vec<usize>,
    /// 精确费用 / Exact cost.
    pub cost: BigRational,
}

/// 使用原始成员和精确容量独立复核选中的有限列 / Independently validate selected columns against original members and exact capacities.
pub fn validate_finite_bunch_selection(
    prepared: &PreparedFiniteBunch,
    selected: &[bool],
) -> Result<FiniteBunchSelection, FiniteBunchError> {
    if selected.len() != prepared.columns.len() {
        return Err(FiniteBunchError::InvalidSelection);
    }
    let chosen = prepared
        .members
        .iter()
        .map(|member| selected[member.column_index])
        .collect::<Vec<_>>();
    if prepared
        .members
        .iter()
        .zip(&chosen)
        .any(|(member, chosen)| *chosen && !member.allowed)
        || (0..prepared.problem.tasks.len()).any(|task| {
            !prepared
                .members
                .iter()
                .zip(&chosen)
                .any(|(member, chosen)| *chosen && member.task_index == Some(task))
        })
        || prepared
            .incompatible
            .iter()
            .any(|(left, right)| chosen[*left] && chosen[*right])
    {
        return Err(FiniteBunchError::InvalidSelection);
    }
    for point in event_points(prepared) {
        for (resource_index, resource) in prepared.problem.resources.iter().enumerate() {
            let mut segments = Vec::new();
            for (member, chosen) in prepared.members.iter().zip(&chosen) {
                if *chosen && member_active(member, &point) {
                    for (segment_start, segment_end) in
                        capacity_segments(resource, &member.start, &member.end)
                    {
                        segments.push((
                            segment_start,
                            segment_end,
                            member
                                .requirements
                                .iter()
                                .filter(|(index, _)| *index == resource_index)
                                .map(|(_, amount)| amount.clone())
                                .sum::<BigRational>(),
                        ));
                    }
                }
            }
            let mut boundaries = segments
                .iter()
                .flat_map(|(start, end, _)| [start.clone(), end.clone()])
                .collect::<Vec<_>>();
            boundaries.sort_by(FiniteBunchNumber::compare);
            boundaries.dedup_by(|left, right| left.compare(right) == Ordering::Equal);
            for (segment_start, segment_end) in boundaries
                .iter()
                .cloned()
                .zip(boundaries.iter().skip(1).cloned())
            {
                let total = segments
                    .iter()
                    .filter(|(start, end, _)| {
                        start.compare(&segment_start) != Ordering::Greater
                            && segment_end.compare(end) != Ordering::Greater
                    })
                    .map(|(_, _, amount)| amount.clone())
                    .sum::<BigRational>();
                if ratio_order(
                    &total,
                    &resource_capacity_during(resource, &segment_start, &segment_end)
                        .rational()
                        .expect("validated finite capacity"),
                ) == Ordering::Greater
                {
                    return Err(FiniteBunchError::InvalidSelection);
                }
            }
        }
    }
    let mut cost = BigRational::zero();
    let mut column_indices = Vec::new();
    for (index, (column, selected)) in prepared.columns.iter().zip(selected).enumerate() {
        if *selected {
            column_indices.push(index);
            cost += column.cost.rational().expect("validated finite cost");
        }
    }
    Ok(FiniteBunchSelection {
        column_indices,
        cost,
    })
}

/// 校验有限束列报告并按原域恢复选择 / Validate a finite-bunch report and recover its source-domain selection.
pub fn recover_finite_bunch_report(
    prepared: &PreparedFiniteBunch,
    report: &SolveReport<f64, u64>,
) -> Result<FiniteBunchSelection, BunchReportValidationError> {
    let mut model = MetaModel::new(&format!("bunch_cg_{}", prepared.problem.name));
    register_finite_bunch(&mut model, prepared).map_err(|error| {
        BunchReportValidationError::InvalidReport(format!(
            "finite bunch model cannot be reconstructed: {error:?}"
        ))
    })?;
    let values = validate_compiled_report_identity_values(&model, report)?;
    let selected = finite_column_flags(prepared, &values)?;
    let selection = validate_finite_bunch_selection(prepared, &selected).map_err(|_| {
        BunchReportValidationError::InvalidSourceSelection(
            "finite bunch selection violates the source-domain contract".into(),
        )
    })?;
    validate_compiled_report_values(&model, report)?;
    Ok(selection)
}

pub(crate) fn finite_column_flags(
    prepared: &PreparedFiniteBunch,
    values: &BTreeMap<String, f64>,
) -> Result<Vec<bool>, BunchReportValidationError> {
    let mut member_flags = Vec::with_capacity(prepared.members.len());
    for index in 0..prepared.members.len() {
        let value = values
            .get(&format!("finite_member_{index}"))
            .copied()
            .ok_or_else(|| {
                BunchReportValidationError::InvalidSolution(format!(
                    "finite bunch member {index} is missing"
                ))
            })?;
        if value.abs().min((value - 1.0).abs()) > 1e-7 {
            return Err(BunchReportValidationError::InvalidSolution(format!(
                "finite bunch member {index} is not binary"
            )));
        }
        member_flags.push(value > 0.5);
    }
    let mut selected = Vec::with_capacity(prepared.groups.len());
    for group in &prepared.groups {
        let flag = member_flags[group[0]];
        if group.iter().any(|index| member_flags[*index] != flag) {
            return Err(BunchReportValidationError::InvalidSourceSelection(
                "finite bunch members are not synchronized".into(),
            ));
        }
        selected.push(flag);
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(value: i64) -> FiniteBunchNumber {
        FiniteBunchNumber::Integer(BigInt::from(value))
    }

    fn float(value: f64) -> FiniteBunchNumber {
        FiniteBunchNumber::Float(value)
    }

    fn problem() -> FiniteBunchProblem {
        FiniteBunchProblem {
            name: "finite".into(),
            tasks: vec![
                FiniteBunchTask {
                    key: "a".into(),
                    fixed: true,
                    duration: float(0.1),
                    earliest_start: int(0),
                    deadline: int(1),
                    requirements: Vec::new(),
                },
                FiniteBunchTask {
                    key: "b".into(),
                    fixed: true,
                    duration: float(0.2),
                    earliest_start: int(0),
                    deadline: int(1),
                    requirements: Vec::new(),
                },
            ],
            resources: vec![
                FiniteBunchResource {
                    key: "r".into(),
                    capacity: int(2),
                    availability: vec![(int(0), float(0.3)), (float(0.3), int(1))],
                    capacities: Vec::new(),
                },
                FiniteBunchResource {
                    key: "s".into(),
                    capacity: int(2),
                    availability: Vec::new(),
                    capacities: Vec::new(),
                },
            ],
            precedences: vec![FiniteBunchPrecedence {
                predecessor: "a".into(),
                successor: "b".into(),
                gap: int(0),
            }],
            horizon: int(1),
        }
    }

    fn column(
        key: &str,
        resource: &str,
        assignments: Vec<(&str, FiniteBunchNumber)>,
    ) -> FiniteBunchColumn {
        FiniteBunchColumn {
            key: key.into(),
            assignments: assignments
                .into_iter()
                .map(|(key, start)| (key.into(), start))
                .collect(),
            resource: resource.into(),
            cost: int(-1),
            reduced_cost: int(0),
        }
    }

    #[test]
    fn members_remain_distinct_across_columns_and_within_one_column() {
        let columns = vec![
            column("one", "r", vec![("a", float(-0.0)), ("a", float(0.2))]),
            column("two", "s", vec![("a", float(0.0)), ("b", float(0.1))]),
            column("empty", "r", Vec::new()),
        ];
        let prepared = prepare_finite_bunch(problem(), columns.clone(), 500_000).unwrap();
        assert_eq!(prepared.columns, columns);
        assert_eq!(prepared.groups, vec![vec![0, 1], vec![2, 3], vec![4]]);
        assert_eq!(prepared.members[0].task_index, Some(0));
        assert_eq!(prepared.members[1].task_index, Some(0));
        assert_eq!(prepared.members[4].task_index, None);
        assert!(
            matches!(prepared.members[0].start, FiniteBunchNumber::Float(value) if value.to_bits() == (-0.0_f64).to_bits())
        );
        assert!(prepared.incompatible.contains(&(1, 3)));
        assert!(!prepared.incompatible.contains(&(0, 3)));
    }

    #[test]
    fn float_endpoints_and_all_required_resource_windows_are_checked() {
        let mut input = problem();
        input.tasks[1].requirements = vec![("r".into(), int(1)), ("s".into(), int(1))];
        let columns = vec![column("b", "r", vec![("b", float(0.1))])];
        let prepared = prepare_finite_bunch(input, columns, 500_000).unwrap();
        assert_eq!(prepared.members[0].requirements.len(), 2);
        assert!(!prepared.members[0].allowed);
        assert!(matches!(prepared.members[0].end, FiniteBunchNumber::Float(value) if value > 0.3));
    }

    #[test]
    fn adjacent_windows_do_not_form_a_union_for_exact_finite_members() {
        let mut input = problem();
        input.tasks.truncate(1);
        input.tasks[0].duration = int(3);
        input.tasks[0].deadline = int(4);
        input.tasks[0].requirements = vec![("r".into(), int(1))];
        input.resources.truncate(1);
        input.resources[0].availability = vec![(int(0), int(2)), (int(2), int(4))];
        input.precedences.clear();
        input.horizon = int(4);

        let cross = prepare_finite_bunch(
            input.clone(),
            vec![column("cross", "r", vec![("a", int(0))])],
            500_000,
        )
        .unwrap();
        assert!(!cross.members[0].allowed);

        input.tasks[0].duration = int(1);
        let inside_second = prepare_finite_bunch(
            input,
            vec![column("inside-second", "r", vec![("a", int(2))])],
            500_000,
        )
        .unwrap();
        assert!(inside_second.members[0].allowed);
    }

    #[test]
    fn mixed_integer_float_end_and_gap_reject_lost_integer_identity() {
        let mut input = problem();
        input.tasks[0].duration = float(0.0);
        let large = FiniteBunchNumber::Integer((BigInt::from(1) << 53) + 1);
        let columns = vec![column("a", "r", vec![("a", large.clone())])];
        assert!(matches!(
            prepare_finite_bunch(input.clone(), columns.clone(), 500_000),
            Err(FiniteBunchError::DataLoss)
        ));
        input.tasks[0].duration = int(0);
        input.precedences[0].gap = float(0.0);
        assert!(matches!(
            prepare_finite_bunch(input, columns, 500_000),
            Err(FiniteBunchError::DataLoss)
        ));
    }

    #[test]
    fn assigned_resource_and_duplicate_identity_are_validated_before_modeling() {
        let mut input = problem();
        input.tasks[0].requirements = vec![("s".into(), int(1))];
        let columns = vec![column("a", "r", vec![("a", float(0.0))])];
        assert!(matches!(
            prepare_finite_bunch(input.clone(), columns.clone(), 500_000),
            Err(FiniteBunchError::Unsupported)
        ));
        input.resources.push(input.resources[0].clone());
        assert!(matches!(
            prepare_finite_bunch(input, columns, 500_000),
            Err(FiniteBunchError::Invalid)
        ));
    }

    #[test]
    fn finite_selection_allows_different_resource_coverages_and_empty_columns() {
        let mut input = problem();
        input.tasks.truncate(1);
        input.precedences.clear();
        let mut columns = vec![
            column("first", "r", vec![("a", float(0.0))]),
            column("second", "s", vec![("a", float(0.0))]),
            column("empty", "s", Vec::new()),
        ];
        columns[0].cost = int(-2);
        columns[1].cost = int(-3);
        let prepared = prepare_finite_bunch(input, columns, 500_000).unwrap();
        let selection = validate_finite_bunch_selection(&prepared, &[true, true, true]).unwrap();
        assert_eq!(selection.column_indices, vec![0, 1, 2]);
        assert_eq!(selection.cost, integer(-6));
        let structure = compile_finite_bunch(&prepared);
        let coverage = structure
            .rows
            .iter()
            .find(|row| row.name == "finite_coverage_0")
            .unwrap();
        assert_eq!(coverage.terms, vec![(0, integer(1)), (1, integer(1))]);
        assert!(
            !structure
                .rows
                .iter()
                .any(|row| row.name.contains("exclusive"))
        );
        let mut model = MetaModel::new("finite-test");
        register_finite_bunch(&mut model, &prepared).unwrap();
        assert!(model.try_to_linear_triad_model().is_ok());
    }

    #[test]
    fn duplicate_members_obey_their_own_intervals_and_capacity() {
        let mut input = problem();
        input.tasks.truncate(1);
        input.resources.truncate(1);
        input.resources[0].capacity = int(1);
        input.resources[0].availability.clear();
        input.precedences.clear();
        let columns = vec![
            column("overlap", "r", vec![("a", float(0.0)), ("a", float(0.0))]),
            column("serial", "r", vec![("a", float(0.0)), ("a", float(0.2))]),
        ];
        let prepared = prepare_finite_bunch(input, columns, 500_000).unwrap();
        assert_eq!(
            validate_finite_bunch_selection(&prepared, &[true, false]),
            Err(FiniteBunchError::InvalidSelection)
        );
        assert!(validate_finite_bunch_selection(&prepared, &[false, true]).is_ok());
        assert!(
            compile_finite_bunch(&prepared)
                .rows
                .iter()
                .any(|row| row.name == "finite_link_1_1")
        );
    }

    #[test]
    fn capacity_overrides_change_finite_rhs_and_require_every_member_segment() {
        let mut input = problem();
        input.tasks.truncate(1);
        input.tasks[0].duration = int(2);
        input.tasks[0].deadline = int(3);
        input.tasks[0].requirements = vec![("r".into(), int(1))];
        input.resources.truncate(1);
        input.resources[0].capacity = int(2);
        input.resources[0].availability.clear();
        input.resources[0].capacities = vec![(int(0), int(1), int(1))];
        input.precedences.clear();
        input.horizon = int(3);
        let columns = vec![column("crosses-reduced-capacity", "r", vec![("a", int(0))])];

        let prepared = prepare_finite_bunch(input, columns, 500_000).unwrap();
        assert_eq!(prepared.members[0].end, int(2));
        assert_eq!(prepared.members[0].requirements, vec![(0, integer(1))]);
        assert!(prepared.members[0].allowed);
        let structure = compile_finite_bunch(&prepared);
        assert!(structure.rows.iter().any(|row| {
            row.name == "finite_capacity_0_0"
                && row.rhs == integer(1)
                && row.terms == vec![(0, integer(1))]
        }));
        assert!(structure.rows.iter().any(|row| {
            row.name == "finite_capacity_0_1"
                && row.rhs == integer(2)
                && row.terms == vec![(0, integer(1))]
        }));
    }

    #[test]
    fn finite_member_itself_must_fit_each_capacity_segment() {
        let mut input = problem();
        input.tasks.truncate(1);
        input.tasks[0].duration = int(2);
        input.tasks[0].deadline = int(3);
        input.tasks[0].requirements = vec![("r".into(), int(2))];
        input.resources.truncate(1);
        input.resources[0].capacity = int(2);
        input.resources[0].availability.clear();
        input.resources[0].capacities = vec![(int(0), int(1), int(1))];
        input.precedences.clear();
        let columns = vec![column("blocked", "r", vec![("a", int(0))])];

        let prepared = prepare_finite_bunch(input, columns, 500_000).unwrap();

        assert!(!prepared.members[0].allowed);
        assert_eq!(
            validate_finite_bunch_selection(&prepared, &[true]),
            Err(FiniteBunchError::InvalidSelection)
        );
    }

    #[test]
    fn finite_selection_rejects_joint_load_above_a_capacity_override() {
        let mut input = problem();
        input.tasks.truncate(1);
        input.tasks[0].duration = int(1);
        input.tasks[0].requirements = vec![("r".into(), int(1))];
        input.resources.truncate(1);
        input.resources[0].capacity = int(2);
        input.resources[0].availability.clear();
        input.resources[0].capacities = vec![(int(0), int(1), int(1))];
        input.precedences.clear();
        let columns = vec![
            column("first", "r", vec![("a", int(0))]),
            column("second", "r", vec![("a", int(0))]),
        ];
        let prepared = prepare_finite_bunch(input, columns, 500_000).unwrap();

        assert_eq!(
            validate_finite_bunch_selection(&prepared, &[true, true]),
            Err(FiniteBunchError::InvalidSelection)
        );
        assert!(validate_finite_bunch_selection(&prepared, &[true, false]).is_ok());
    }

    #[test]
    fn precedence_and_exact_solver_coefficients_are_not_relaxed() {
        let columns = vec![column(
            "bad",
            "s",
            vec![("a", float(0.2)), ("b", float(0.1))],
        )];
        let prepared = prepare_finite_bunch(problem(), columns, 500_000).unwrap();
        assert_eq!(
            validate_finite_bunch_selection(&prepared, &[true]),
            Err(FiniteBunchError::InvalidSelection)
        );
        let mut input = problem();
        input.tasks.truncate(1);
        input.precedences.clear();
        let mut columns = vec![column("large", "r", vec![("a", float(0.0))])];
        columns[0].cost = FiniteBunchNumber::Integer((BigInt::from(1) << 53) + 1);
        let prepared = prepare_finite_bunch(input, columns, 500_000).unwrap();
        let mut model = MetaModel::new("finite-exactness");
        assert_eq!(
            register_finite_bunch(&mut model, &prepared),
            Err(FiniteBunchError::DataLoss)
        );
    }

    #[test]
    fn legacy_activity_budget_is_checked_after_candidate_validation() {
        let mut input = problem();
        input.tasks.truncate(1);
        input.resources.truncate(1);
        input.resources[0].availability.clear();
        input.precedences.clear();
        let columns = vec![column("one", "r", vec![("a", float(0.0))])];
        assert_eq!(
            prepare_finite_bunch(input.clone(), columns.clone(), 32),
            Err(FiniteBunchError::ResourceExhausted)
        );
        let prepared = prepare_finite_bunch(input, columns, 33).unwrap();
        assert_eq!(legacy_activity_work(&prepared, false), Some(33));
    }

    #[cfg(feature = "scip")]
    #[test]
    fn scip_selects_overlapping_task_coverage_across_distinct_resources() {
        let input = problem();
        let mut columns = vec![
            column("a-r", "r", vec![("a", float(0.0))]),
            column("ab-s", "s", vec![("a", float(0.0)), ("b", float(0.1))]),
        ];
        columns[0].cost = int(-2);
        columns[1].cost = int(-3);
        let prepared = prepare_finite_bunch(input, columns, 500_000).unwrap();
        let mut model = MetaModel::new("bunch_cg_finite");
        register_finite_bunch(&mut model, &prepared).unwrap();
        let linear = model.try_to_linear_triad_model().unwrap();
        let report = ospf_rust_core_plugin_scip::SCIPSolver::with_config(
            ospf_rust_core_plugin_scip::SCIPConfig::new().with_output(false),
        )
        .solve_linear_report(&linear)
        .unwrap();
        let report: SolveReport<f64, u64> =
            serde_json::from_str(&serde_json::to_string(&report).unwrap()).unwrap();
        let selection = recover_finite_bunch_report(&prepared, &report).unwrap();
        assert_eq!(selection.column_indices, vec![0, 1]);
        assert_eq!(selection.cost, integer(-5));
    }
}
