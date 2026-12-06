//! 裸值调度编译输入与共享语义 / Bare scheduling-compilation inputs and shared semantics.
//!
//! 这组类型承接 Python 公共对象经过边界校验后的稳定快照。
//! Rust 在此完成事件离散化、需求汇总和模型输入验证，Python 不再保存第二套算法。
//! These types accept stable snapshots from validated Python public objects. Rust owns
//! event discretization, demand aggregation and model-input validation.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::{Display, Formatter};

use ospf_rust_core::model::ConstraintRelation;
use ospf_rust_framework::python_sum::{PythonSum, PythonSumBackend};

/// 编译输入或模型构建失败 / Compilation-input or model-build failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BareCompilationError {
    /// 输入值非法 / Invalid input value.
    InvalidInput { message: String },
    /// 稳定身份重复 / Duplicate stable identity.
    AlreadyExists { message: String },
    /// 引用的任务不存在 / Referenced task does not exist.
    TaskNotFound { message: String },
    /// 引用的资源不存在 / Referenced resource does not exist.
    ResourceNotFound { message: String },
    /// 引用的业务对象不存在 / Referenced business object does not exist.
    NotFound { message: String },
    /// 调用方取消了当前编译校验 / The caller cancelled the current compilation check.
    Cancelled,
    /// 有限候选生成超过调用方预算 / Finite-candidate generation exceeds the caller's budget.
    ResourceExhausted { message: String },
    /// 上游元模型拒绝注册 / Upstream meta-model rejected registration.
    Modeling { message: String },
}

impl BareCompilationError {
    /// 创建非法输入错误 / Create an invalid-input error.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidInput {
            message: message.into(),
        }
    }

    /// 创建重复身份错误 / Create a duplicate-identity error.
    pub fn already_exists(message: impl Into<String>) -> Self {
        Self::AlreadyExists {
            message: message.into(),
        }
    }

    /// 创建缺失引用错误 / Create a missing-reference error.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound {
            message: message.into(),
        }
    }

    /// 创建缺失任务错误 / Create a missing-task error.
    pub fn task_not_found(message: impl Into<String>) -> Self {
        Self::TaskNotFound {
            message: message.into(),
        }
    }

    /// 创建缺失资源错误 / Create a missing-resource error.
    pub fn resource_not_found(message: impl Into<String>) -> Self {
        Self::ResourceNotFound {
            message: message.into(),
        }
    }

    /// 创建建模错误 / Create a modeling error.
    pub fn modeling(message: impl Into<String>) -> Self {
        Self::Modeling {
            message: message.into(),
        }
    }

    /// 创建资源耗尽错误 / Create a resource-exhaustion error.
    pub fn resource_exhausted(message: impl Into<String>) -> Self {
        Self::ResourceExhausted {
            message: message.into(),
        }
    }
}

impl Display for BareCompilationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput { message }
            | Self::AlreadyExists { message }
            | Self::TaskNotFound { message }
            | Self::ResourceNotFound { message }
            | Self::NotFound { message }
            | Self::ResourceExhausted { message }
            | Self::Modeling { message } => formatter.write_str(message),
            Self::Cancelled => formatter.write_str("操作已取消 / Operation cancelled"),
        }
    }
}

impl std::error::Error for BareCompilationError {}

/// 列可行性约束的建模策略 / Modeling policy for column feasibility.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColumnFeasibilityPolicy {
    /// 保留独立可行性模型中的禁止行 / Block infeasible columns in the independent model.
    BlockInfeasible,
    /// 使用已校验的历史服务列，不额外添加禁止行 / Keep validated legacy service columns without extra blocking rows.
    ValidatedServiceColumns,
}

impl ColumnFeasibilityPolicy {
    /// 按服务使用的求解器选择模型合同 / Select the model contract for the service's solver.
    pub fn for_external_solver(external_solver: bool) -> Self {
        if external_solver {
            Self::ValidatedServiceColumns
        } else {
            Self::BlockInfeasible
        }
    }
}

/// 按资源分组并按宿主版本逐项求和，保留资源首次出现的顺序。 /
/// Group and sum demands using host-version semantics in first-resource order.
pub fn sum_resource_requirements<B, V, E>(
    backend: &B,
    requirements: &[(String, V)],
    modern: bool,
) -> Result<Vec<(String, V)>, E>
where
    B: PythonSumBackend<V, E>,
{
    let mut indices = HashMap::new();
    let mut groups: Vec<(&str, Vec<&V>)> = Vec::new();
    for (key, value) in requirements {
        let index = *indices.entry(key.as_str()).or_insert_with(|| {
            groups.push((key.as_str(), Vec::new()));
            groups.len() - 1
        });
        groups[index].1.push(value);
    }
    groups
        .into_iter()
        .map(|(key, values)| {
            values
                .into_iter()
                .try_fold(PythonSum::new(), |state, value| {
                    state.add(backend, value, modern)
                })?
                .finish(backend)
                .map(|value| (key.to_owned(), value))
        })
        .collect()
}

/// 原始浮点项及宿主求和结果的不可变快照。 /
/// Immutable snapshot of converted entries and host-compatible totals.
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceDemandTotals {
    requirements: Vec<(String, f64)>,
    totals: Vec<(String, f64)>,
}

impl ResourceDemandTotals {
    /// 与建模时的原始项一起保存宿主求和结果。 /
    /// Store host totals together with the original entries used to compute them.
    pub fn new(requirements: &[(String, f64)], totals: Vec<(String, f64)>) -> Self {
        Self {
            requirements: requirements.to_vec(),
            totals,
        }
    }

    fn matches_requirements(&self, requirements: &[(String, f64)]) -> bool {
        self.requirements.len() == requirements.len()
            && self
                .requirements
                .iter()
                .zip(requirements)
                .all(|(left, right)| left.0 == right.0 && left.1.to_bits() == right.1.to_bits())
    }

    /// 对资源键及浮点位模式执行快照比较。 / Compare keys and float bit patterns.
    pub fn bitwise_eq(&self, other: &Self) -> bool {
        self.matches_requirements(&other.requirements)
            && self.totals.len() == other.totals.len()
            && self
                .totals
                .iter()
                .zip(&other.totals)
                .all(|(left, right)| left.0 == right.0 && left.1.to_bits() == right.1.to_bits())
    }
}

/// 裸值任务快照 / Bare task snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareTask {
    pub task_key: String,
    pub duration: f64,
    pub earliest_start: f64,
    pub deadline: Option<f64>,
    pub resource_requirements: Vec<(String, f64)>,
    /// 宿主兼容的资源需求总量；原始项变更后不再使用。 /
    /// Host-compatible totals, ignored when the original entries change.
    pub resource_demand_totals: Option<ResourceDemandTotals>,
}

impl BareTask {
    /// 去重后按首次出现顺序返回资源键 / Return resource keys in first-seen order after deduplication.
    pub fn resource_keys(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        self.resource_requirements
            .iter()
            .filter_map(|(key, _)| seen.insert(key.as_str()).then_some(key.as_str()))
            .collect()
    }

    /// 按输入顺序汇总指定资源需求 / Aggregate demand for one resource in input order.
    pub fn resource_demand(&self, resource_key: &str) -> f64 {
        if let Some(totals) = &self.resource_demand_totals
            && totals.matches_requirements(&self.resource_requirements)
        {
            return totals
                .totals
                .iter()
                .find_map(|(key, amount)| (key == resource_key).then_some(*amount))
                .unwrap_or(0.0);
        }
        self.resource_requirements
            .iter()
            .filter_map(|(key, amount)| (key == resource_key).then_some(*amount))
            .sum()
    }

    /// 列成员实际占用的资源 / Resources actually occupied by one listed member.
    ///
    /// 兼容旧合同：无显式需求时占用列资源一个单位；有显式需求时每个
    /// 列成员按完整需求应用，重复成员仍分别计量。
    /// Legacy contract: an explicit-free task consumes one assigned unit;
    /// otherwise every listed member applies the complete declared demand.
    pub fn member_requirements(&self, assigned_resource: &str) -> Vec<(String, f64)> {
        if self.resource_requirements.is_empty() {
            vec![(assigned_resource.into(), 1.0)]
        } else {
            self.resource_requirements.clone()
        }
    }

    /// 返回列成员按资源汇总后的显式占用需求 / Return aggregated explicit resource usage for one listed member.
    ///
    /// 无显式需求时不生成容量占用；显式需求覆盖全部声明资源，重复资源
    /// 沿用宿主兼容汇总值。
    /// An explicit-free task does not create capacity usage. Explicit requirements
    /// cover every declared resource with host-compatible totals.
    pub fn member_resource_demands(&self) -> Vec<(&str, f64)> {
        if self.resource_requirements.is_empty() {
            Vec::new()
        } else {
            self.resource_keys()
                .into_iter()
                .map(|resource_key| (resource_key, self.resource_demand(resource_key)))
                .collect()
        }
    }

    /// 检查任务是否需要指定资源 / Whether the task requires the resource.
    pub fn requires_resource(&self, resource_key: &str) -> bool {
        self.resource_requirements
            .iter()
            .any(|(key, _)| key == resource_key)
    }

    /// Python `Task.latest_start` 的裸值对应语义 / Bare-value equivalent of Python `Task.latest_start`.
    pub fn latest_start(&self) -> Option<f64> {
        self.deadline
            .map(|deadline| (deadline - self.duration).max(0.0))
    }
}

/// 裸值资源快照 / Bare resource snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResource {
    pub resource_key: String,
    pub capacity: f64,
    /// 可执行业务时间窗；空表示全天可用 / Business availability windows; empty means unrestricted.
    pub availability: Vec<(f64, f64)>,
    /// 非重叠半开容量覆盖 / Non-overlapping half-open capacity overrides.
    pub capacities: Vec<(f64, f64, f64)>,
}

impl BareResource {
    /// 指定区间是否完整位于一个可用窗口 / Whether an interval is fully covered by one availability window.
    pub fn available_during(&self, start: f64, end: f64) -> bool {
        self.availability.is_empty()
            || self
                .availability
                .iter()
                .any(|(window_start, window_end)| *window_start <= start && end <= *window_end)
    }

    /// 指定时刻的有效容量 / Effective capacity at a time point.
    pub fn capacity_at(&self, time_point: f64) -> f64 {
        self.capacities
            .iter()
            .find(|(start, end, _)| *start <= time_point && time_point < *end)
            .map_or(self.capacity, |(_, _, capacity)| *capacity)
    }

    /// 指定半开窗口内的最小有效容量 / Minimum effective capacity over a half-open window.
    ///
    /// 容量覆盖边界由调用方加入事件集，因此窗口内部容量恒定。无覆盖时返回默认容量；
    /// 空窗口没有可重叠的覆盖，因此同样返回默认容量。
    /// Override boundaries are caller-supplied events, so capacity is constant inside a
    /// window. Return the default when uncovered; an empty window has no overlapping
    /// override and therefore also returns the default.
    pub fn capacity_during(&self, start: f64, end: f64) -> f64 {
        let mut capacity = self.capacity;
        for (override_start, override_end, override_capacity) in &self.capacities {
            if *override_start < end && start < *override_end {
                capacity = capacity.min(*override_capacity);
            }
        }
        capacity
    }

    /// 指定半开窗口内的容量事件边界 / Capacity-event boundaries inside a half-open window.
    pub fn capacity_event_points(&self, start: f64, end: f64) -> Vec<f64> {
        self.capacities
            .iter()
            .flat_map(|(override_start, override_end, _)| [*override_start, *override_end])
            .filter(|point| start < *point && *point < end)
            .collect()
    }

    /// 指定半开窗口内的容量分段 / Capacity segments over a half-open window.
    ///
    /// 返回值覆盖整个非空窗口，且每段内的有效容量恒定。空窗口返回空列表。
    /// The result covers the whole non-empty window and capacity is constant in
    /// each segment. An empty window returns no segments.
    pub fn capacity_segments(&self, start: f64, end: f64) -> Vec<(f64, f64)> {
        if end <= start {
            return Vec::new();
        }
        let mut points = vec![start];
        points.extend(self.capacity_event_points(start, end));
        points.push(end);
        points.sort_by(f64::total_cmp);
        points.dedup_by(|left, right| left.total_cmp(right).is_eq());
        points
            .iter()
            .copied()
            .zip(points.iter().copied().skip(1))
            .collect()
    }

    /// 指定半开窗口内的完整容量日历 / Complete capacity calendar over a half-open window.
    ///
    /// 每个条目覆盖整个有限查询窗口。资源在可用窗口之外时容量为零；容量覆
    /// 盖边界会切分条目，但相邻可用窗口不会合并。查询或日历边界非有限、空窗
    /// 口及反向窗口返回空列表。
    /// Each entry covers the finite query window. Capacity is zero outside the
    /// availability windows; override boundaries split entries, while adjacent
    /// availability windows are not merged. Non-finite boundaries, empty windows
    /// and reversed windows return an empty list.
    pub fn capacity_calendar(&self, start: f64, end: f64) -> Vec<(f64, f64, f64)> {
        if !start.is_finite() || !end.is_finite() || end <= start {
            return Vec::new();
        }
        let mut points = vec![start, end];
        for (window_start, window_end) in &self.availability {
            if !window_start.is_finite() || !window_end.is_finite() || window_start >= window_end {
                continue;
            }
            for point in [*window_start, *window_end] {
                if start < point && point < end {
                    points.push(point);
                }
            }
        }
        points.extend(self.capacity_event_points(start, end));
        points.sort_by(f64::total_cmp);
        points.dedup_by(|left, right| left.total_cmp(right).is_eq());
        points
            .iter()
            .copied()
            .zip(points.iter().copied().skip(1))
            .map(|(segment_start, segment_end)| {
                let available = self.availability.is_empty()
                    || self.availability.iter().any(|(window_start, window_end)| {
                        window_start.is_finite()
                            && window_end.is_finite()
                            && *window_start <= segment_start
                            && segment_end <= *window_end
                    });
                let capacity = if available {
                    self.capacity_during(segment_start, segment_end)
                } else {
                    0.0
                };
                (segment_start, segment_end, capacity)
            })
            .collect()
    }
}

/// 裸值优先关系 / Bare precedence relation.
#[derive(Clone, Debug, PartialEq)]
pub struct BarePrecedence {
    pub predecessor_key: String,
    pub successor_key: String,
    pub min_gap: f64,
}

/// 先任务编译与束编组共享的问题快照 / Problem snapshot shared by task and bunch compilation.
#[derive(Clone, Debug, PartialEq)]
pub struct BareSchedulingProblem {
    pub name: String,
    pub tasks: Vec<BareTask>,
    pub resources: Vec<BareResource>,
    pub precedence_relations: Vec<BarePrecedence>,
    /// `None` 表示正无穷时间范围 / `None` denotes an infinite horizon.
    pub time_horizon: Option<f64>,
}

/// 任务与束编组共享的变量类型 / Variable kind shared by task and bunch compilation.
#[derive(Clone, Debug, PartialEq)]
pub enum CompilationVariableKind {
    Continuous { lower: f64, upper: Option<f64> },
    Binary,
}

/// 任务与束编组共享的稳定变量描述 / Stable variable description shared by compilation models.
#[derive(Clone, Debug, PartialEq)]
pub struct CompilationVariableSpec {
    pub name: String,
    pub kind: CompilationVariableKind,
}

/// 任务与束编组共享的约束行 / Constraint row shared by compilation models.
#[derive(Clone, Debug, PartialEq)]
pub struct CompilationConstraintRow {
    pub name: String,
    pub terms: BTreeMap<String, f64>,
    pub relation: ConstraintRelation,
    pub rhs: f64,
}

impl BareSchedulingProblem {
    /// 校验公共问题结构和数值域 / Validate common problem structure and numeric domain.
    pub fn validate(&self) -> Result<(), BareCompilationError> {
        if self.tasks.is_empty() {
            return Err(BareCompilationError::invalid(
                "问题必须包含至少一个任务 / Problem must contain at least one task",
            ));
        }

        let mut task_keys = HashSet::new();
        for task in &self.tasks {
            if task.task_key.is_empty() {
                return Err(BareCompilationError::invalid(
                    "任务键不能为空 / Task key must not be empty",
                ));
            }
            if !task_keys.insert(task.task_key.as_str()) {
                return Err(BareCompilationError::already_exists(format!(
                    "任务键重复 / Duplicate task key: {}",
                    task.task_key
                )));
            }
            if !task.duration.is_finite()
                || !task.earliest_start.is_finite()
                || task.deadline.is_some_and(|value| !value.is_finite())
            {
                return Err(BareCompilationError::invalid(format!(
                    "任务时间必须有限 / Task times must be finite: {}",
                    task.task_key
                )));
            }
        }

        let mut resource_keys = HashSet::new();
        for resource in &self.resources {
            if resource.resource_key.is_empty() {
                return Err(BareCompilationError::invalid(
                    "资源键不能为空 / Resource key must not be empty",
                ));
            }
            resource_keys.insert(resource.resource_key.as_str());
            if !resource.capacity.is_finite() {
                return Err(BareCompilationError::invalid(format!(
                    "资源容量必须有限 / Resource capacity must be finite: {}",
                    resource.resource_key
                )));
            }
            for (start, end) in &resource.availability {
                if !start.is_finite() || !end.is_finite() || start > end {
                    return Err(BareCompilationError::invalid(format!(
                        "资源可用窗口必须有限且有序 / Resource availability windows must be finite and ordered: {}",
                        resource.resource_key
                    )));
                }
            }
            let mut previous_end = f64::NEG_INFINITY;
            for (start, end, capacity) in &resource.capacities {
                if !start.is_finite()
                    || !end.is_finite()
                    || !capacity.is_finite()
                    || *capacity < 0.0
                    || start >= end
                    || *start < previous_end
                {
                    return Err(BareCompilationError::invalid(format!(
                        "资源容量覆盖必须有限、非负、有序且不重叠 / Resource capacity overrides must be finite, non-negative, ordered and non-overlapping: {}",
                        resource.resource_key
                    )));
                }
                if !resource.availability.is_empty()
                    && !resource
                        .availability
                        .iter()
                        .any(|(window_start, window_end)| {
                            window_start <= start && end <= window_end
                        })
                {
                    return Err(BareCompilationError::invalid(format!(
                        "资源容量覆盖必须位于可用窗口内 / Resource capacity overrides must be inside availability windows: {}",
                        resource.resource_key
                    )));
                }
                previous_end = *end;
            }
        }

        for task in &self.tasks {
            for (resource_key, amount) in &task.resource_requirements {
                if !resource_keys.contains(resource_key.as_str()) {
                    return Err(BareCompilationError::resource_not_found(format!(
                        "任务引用了未知资源 / Task references unknown resource: {}.{resource_key}",
                        task.task_key
                    )));
                }
                if !amount.is_finite() || *amount < 0.0 {
                    return Err(BareCompilationError::invalid(format!(
                        "任务资源需求必须非负且有限 / Task demand must be finite and non-negative: {}.{resource_key}={amount:?}",
                        task.task_key
                    )));
                }
            }
            for resource_key in task.resource_keys() {
                if !task.resource_demand(resource_key).is_finite() {
                    return Err(BareCompilationError::invalid(format!(
                        "任务资源需求汇总必须有限 / Aggregated task demand must be finite: {}.{resource_key}",
                        task.task_key
                    )));
                }
            }
        }

        for relation in &self.precedence_relations {
            if !relation.min_gap.is_finite() {
                return Err(BareCompilationError::invalid(
                    "优先关系间隔必须有限 / Precedence gap must be finite",
                ));
            }
            if !task_keys.contains(relation.predecessor_key.as_str()) {
                return Err(BareCompilationError::task_not_found(format!(
                    "优先关系前驱任务不存在 / Precedence predecessor not found: {}",
                    relation.predecessor_key
                )));
            }
            if !task_keys.contains(relation.successor_key.as_str()) {
                return Err(BareCompilationError::task_not_found(format!(
                    "优先关系后继任务不存在 / Precedence successor not found: {}",
                    relation.successor_key
                )));
            }
        }

        if self.time_horizon.is_some_and(|value| !value.is_finite()) {
            return Err(BareCompilationError::invalid(
                "有限时间范围必须为有限值 / A finite horizon must be finite",
            ));
        }
        Ok(())
    }

    /// 按业务键查找任务 / Find a task by business key.
    pub fn task(&self, task_key: &str) -> Option<&BareTask> {
        self.tasks.iter().find(|task| task.task_key == task_key)
    }

    /// 判断资源身份是否存在 / Whether a resource identity exists.
    pub fn has_resource(&self, resource_key: &str) -> bool {
        self.resources
            .iter()
            .any(|resource| resource.resource_key == resource_key)
    }

    /// 按业务键查找首个资源 / Find the first resource by business key.
    pub fn resource(&self, resource_key: &str) -> Option<&BareResource> {
        self.resources
            .iter()
            .find(|resource| resource.resource_key == resource_key)
    }

    /// 按首次出现返回生效资源 / Return effective resources in first-seen order.
    ///
    /// Python 旧版问题允许资源键重复，同名容量约束采用首次注册值。
    /// The legacy Python problem permits repeated resource keys and its duplicate
    /// capacity constraints retain the first registered value.
    pub fn resources_by_first_key(&self) -> Vec<&BareResource> {
        let mut seen = HashSet::new();
        self.resources
            .iter()
            .filter(|resource| seen.insert(resource.resource_key.as_str()))
            .collect()
    }
}

/// 按 Python `round(value, 12)` 的事件口径消噪 / Normalize events using Python `round(value, 12)` semantics.
pub fn normalize_event(value: f64) -> f64 {
    format!("{value:.12}")
        .parse::<f64>()
        .map(|rounded| rounded + 0.0)
        .unwrap_or(value)
}

/// 生成升序有限时间窗口 / Produce ordered finite time windows.
pub fn event_windows(mut points: Vec<f64>) -> Vec<(f64, f64)> {
    if points.is_empty() {
        return Vec::new();
    }
    points = points.into_iter().map(normalize_event).collect();
    points.sort_by(f64::total_cmp);
    points.dedup();
    points
        .windows(2)
        .filter_map(|window| (window[1] > window[0]).then_some((window[0], window[1])))
        .collect()
}

/// 按 Python 默认 `:g` 格式生成稳定约束名片段 / Format a stable row-name fragment like Python `:g`.
pub fn python_general(value: f64) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0".into()
        } else {
            "0".into()
        };
    }
    let exponent = value.abs().log10().floor() as i32;
    if !(-4..6).contains(&exponent) {
        let formatted = format!("{value:.5e}");
        let (mantissa, exponent_value) = formatted
            .split_once('e')
            .unwrap_or((formatted.as_str(), "0"));
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        let exponent_value = exponent_value.parse::<i32>().unwrap_or(0);
        format!("{mantissa}e{exponent_value:+03}")
    } else {
        let precision = (5 - exponent).max(0) as usize;
        let formatted = format!("{value:.precision$}");
        formatted.trim_end_matches('0').trim_end_matches('.').into()
    }
}

/// 任务或束列在容量窗口中是否与窗口重叠 / Whether a task interval overlaps a capacity window.
pub fn overlaps(start_time: f64, task_duration: f64, window: (f64, f64)) -> bool {
    start_time < window.1 && start_time + task_duration > window.0
}

/// 按 Python `math.isclose(a, b, abs_tol=1e-9)` 判断开始时间是否一致。 /
/// Match Python `math.isclose(a, b, abs_tol=1e-9)` for task starts.
pub fn starts_are_close(left: f64, right: f64) -> bool {
    let tolerance = 1e-9_f64.max(1e-9 * left.abs().max(right.abs()));
    (left - right).abs() <= tolerance
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem() -> BareSchedulingProblem {
        BareSchedulingProblem {
            name: "bare".into(),
            tasks: vec![BareTask {
                task_key: "t".into(),
                duration: 2.0,
                earliest_start: 0.0,
                deadline: Some(10.0),
                resource_requirements: vec![("r".into(), 1.0), ("r".into(), 2.0)],
                resource_demand_totals: None,
            }],
            resources: vec![BareResource {
                resource_key: "r".into(),
                capacity: 3.0,
                availability: Vec::new(),
                capacities: Vec::new(),
            }],
            precedence_relations: Vec::new(),
            time_horizon: Some(10.0),
        }
    }

    #[test]
    fn validates_identity_demand_and_shared_time_semantics() {
        let problem = problem();
        assert!(problem.validate().is_ok());
        assert_eq!(problem.tasks[0].resource_keys(), vec!["r"]);
        assert_eq!(problem.tasks[0].resource_demand("r"), 3.0);
        assert_eq!(problem.tasks[0].latest_start(), Some(8.0));
    }

    #[test]
    fn resource_totals_are_used_only_for_their_original_entries() {
        let mut problem = problem();
        let task = &mut problem.tasks[0];
        let totals =
            ResourceDemandTotals::new(&task.resource_requirements, vec![("r".into(), 4.0)]);
        task.resource_demand_totals = Some(totals.clone());
        assert_eq!(task.resource_demand("r"), 4.0);
        assert_eq!(task.resource_demand("missing"), 0.0);
        assert!(totals.bitwise_eq(&totals.clone()));

        task.resource_requirements[1].1 = 5.0;
        assert_eq!(task.resource_demand("r"), 6.0);
    }

    #[test]
    fn legacy_resource_keys_use_the_first_registration() {
        let mut problem = problem();
        problem.resources.push(BareResource {
            resource_key: "r".into(),
            capacity: 9.0,
            availability: Vec::new(),
            capacities: Vec::new(),
        });

        assert!(problem.validate().is_ok());
        let resources = problem.resources_by_first_key();
        assert_eq!(resources.len(), 1);
        assert_eq!(resources[0].capacity, 3.0);
    }

    #[test]
    fn capacity_overrides_validate_and_query_half_open_windows() {
        let mut resource = BareResource {
            resource_key: "r".into(),
            capacity: 2.0,
            availability: Vec::new(),
            capacities: vec![(0.0, 2.0, 1.0), (2.0, 4.0, 0.5)],
        };
        let problem = BareSchedulingProblem {
            name: "capacity-overrides".into(),
            tasks: vec![BareTask {
                task_key: "t".into(),
                duration: 1.0,
                earliest_start: 0.0,
                deadline: Some(4.0),
                resource_requirements: vec![("r".into(), 1.0)],
                resource_demand_totals: None,
            }],
            resources: vec![resource.clone()],
            precedence_relations: Vec::new(),
            time_horizon: Some(4.0),
        };

        assert!(problem.validate().is_ok());
        assert_eq!(resource.capacity_at(0.0), 1.0);
        assert_eq!(resource.capacity_at(2.0), 0.5);
        assert_eq!(resource.capacity_at(4.0), 2.0);
        assert_eq!(resource.capacity_during(0.0, 2.0), 1.0);
        assert_eq!(resource.capacity_during(1.0, 3.0), 0.5);
        assert_eq!(resource.capacity_during(4.0, 4.0), 2.0);

        resource.capacities = vec![(0.0, 2.0, 1.0), (1.0, 3.0, 1.0)];
        let mut invalid = problem;
        invalid.resources[0] = resource;
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn capacity_overrides_must_be_inside_an_availability_window() {
        let mut problem = problem();
        problem.resources[0].availability = vec![(1.0, 3.0)];
        problem.resources[0].capacities = vec![(0.0, 2.0, 1.0)];

        assert!(problem.validate().is_err());

        problem.resources[0].capacities = vec![(1.0, 2.0, 1.0)];
        assert!(problem.validate().is_ok());
    }

    #[test]
    fn capacity_calendar_preserves_availability_gaps_and_override_boundaries() {
        let resource = BareResource {
            resource_key: "r".into(),
            capacity: 10.0,
            availability: vec![(0.0, 1.0), (2.0, 3.0)],
            capacities: vec![(0.0, 0.5, 5.0), (2.0, 3.0, 6.0)],
        };

        assert_eq!(
            resource.capacity_calendar(0.0, 3.0),
            vec![
                (0.0, 0.5, 5.0),
                (0.5, 1.0, 10.0),
                (1.0, 2.0, 0.0),
                (2.0, 3.0, 6.0),
            ]
        );
        assert_eq!(
            resource.capacity_calendar(0.25, 2.5),
            vec![
                (0.25, 0.5, 5.0),
                (0.5, 1.0, 10.0),
                (1.0, 2.0, 0.0),
                (2.0, 2.5, 6.0),
            ]
        );
        assert!(resource.capacity_calendar(1.0, 1.0).is_empty());
        assert!(resource.capacity_calendar(f64::NAN, 1.0).is_empty());
        assert!(resource.capacity_calendar(0.0, f64::INFINITY).is_empty());
    }

    #[test]
    fn capacity_calendar_does_not_merge_adjacent_availability_windows() {
        let resource = BareResource {
            resource_key: "r".into(),
            capacity: 10.0,
            availability: vec![(0.0, 1.0), (1.0, 2.0)],
            capacities: Vec::new(),
        };

        assert_eq!(
            resource.capacity_calendar(0.0, 2.0),
            vec![(0.0, 1.0, 10.0), (1.0, 2.0, 10.0)]
        );
    }

    #[test]
    fn capacity_calendar_preserves_the_lowest_override_across_availability_seams() {
        let resource = BareResource {
            resource_key: "r".into(),
            capacity: 4.0,
            availability: vec![(3.5, 5.5), (4.0, 8.0)],
            capacities: vec![(4.0, 5.0, 5.0)],
        };

        assert_eq!(
            resource.capacity_calendar(3.5, 9.5),
            vec![
                (3.5, 4.0, 4.0),
                (4.0, 5.0, 4.0),
                (5.0, 5.5, 4.0),
                (5.5, 8.0, 4.0),
                (8.0, 9.5, 0.0),
            ]
        );
    }

    #[test]
    fn windows_match_python_twelve_decimal_rounding() {
        assert_eq!(
            event_windows(vec![0.3, 0.3 + f64::EPSILON, 0.8, 0.8]),
            vec![(0.3, 0.8)]
        );
    }

    #[test]
    fn general_format_matches_python_default_for_common_events() {
        let cases = [
            (0.0, "0"),
            (0.3, "0.3"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1_000_000.0, "1e+06"),
            (1_234_567.0, "1.23457e+06"),
            (1.234_567_89, "1.23457"),
        ];
        for (value, expected) in cases {
            assert_eq!(python_general(value), expected, "{value:?}");
        }
    }

    #[test]
    fn start_comparison_preserves_python_default_relative_tolerance() {
        assert!(starts_are_close(3.0, 3.0 + 2e-9));
        assert!(starts_are_close(1_000_000_000_000.0, 1_000_000_000_001.0));
        assert!(!starts_are_close(0.0, 2e-9));
    }
}
