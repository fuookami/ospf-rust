//! 资源域裸值兼容内核 / Bare-value compatibility kernel for the resource domain.
//!
//! Python 公开类只提供 DTO、签名和既有结果对象；区间判断、求和、匹配、
//! 约束、目标项和定价计算由 Rust 执行。
//! Python public classes only provide DTOs, signatures and legacy result objects;
//! Rust performs interval checks, sums, matching, constraints, objective terms and pricing.

use std::cmp::Ordering;

use crate::domain::task_compilation::compensated_float_sum;

const RESOURCE_REL_TOL: f64 = 1e-9;
const RESOURCE_ABS_TOL: f64 = 1e-9;

/// 资源快照 / Resource snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceRecord {
    pub resource_key: String,
    pub capacity: f64,
    pub availability: Vec<(f64, f64)>,
    /// 非重叠半开容量覆盖 / Non-overlapping half-open capacity overrides.
    pub capacities: Vec<(f64, f64, f64)>,
}

/// 资源容量快照 / Resource-capacity snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceCapacityRecord {
    pub resource_key: String,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub max_capacity: f64,
    pub used_capacity: f64,
}

/// 资源需求快照 / Resource-demand snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceDemandRecord {
    pub resource_key: String,
    pub task_key: String,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub demand_amount: f64,
    pub is_mandatory: bool,
}

/// 资源容量约束结果 / Resource-capacity constraint result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceCapacityResult {
    pub resource_key: String,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub max_capacity: f64,
    pub used_capacity: f64,
}

/// 资源容量求值结果 / Resource-capacity evaluation result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceCapacityEvaluation {
    pub records: Vec<BareResourceCapacityResult>,
    pub violation_indices: Vec<usize>,
    pub is_feasible: bool,
}

/// 单个需求满足状态 / One demand-satisfaction status.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceDemandStatus {
    pub demand_index: usize,
    pub is_satisfied: bool,
    pub shortfall: f64,
}

/// 资源需求求值结果 / Resource-demand evaluation result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceDemandEvaluation {
    pub statuses: Vec<BareResourceDemandStatus>,
    pub unsatisfied_indices: Vec<usize>,
    pub mandatory_violation_indices: Vec<usize>,
    pub is_feasible: bool,
}

/// 资源利用率快照 / Resource-utilization snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceUtilization {
    pub resource_key: String,
    pub time_range_start: f64,
    pub time_range_end: f64,
    pub total_capacity: f64,
    pub used_capacity: f64,
    pub peak_usage: f64,
}

/// 使用量时间窗口快照 / Usage-objective time-window snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceUsageWindow {
    pub start: f64,
    pub end: f64,
    pub start_text: String,
    pub end_text: String,
}

/// 使用量目标项 / Usage-objective term.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceUsageTerm {
    pub resource_key: String,
    pub window_start: f64,
    pub window_end: f64,
    pub weight: f64,
    pub variable_name: String,
}

/// 容量目标项 / Volume-objective term.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceVolumeTerm {
    pub resource_key: String,
    pub weight: f64,
    pub variable_name: String,
    pub fixed_cost: f64,
}

/// 容量节省结果 / Volume-savings result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareResourceVolumeSavings {
    pub original_volume: f64,
    pub optimized_volume: f64,
}

fn python_max_two(first: f64, second: f64) -> f64 {
    if second > first { second } else { first }
}

fn python_min_two(first: f64, second: f64) -> f64 {
    if second < first { second } else { first }
}

fn python_max_sequence(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let mut values = values.into_iter();
    let mut result = values.next()?;
    for value in values {
        result = python_max_two(result, value);
    }
    Some(result)
}

fn python_min_sequence(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let mut values = values.into_iter();
    let mut result = values.next()?;
    for value in values {
        result = python_min_two(result, value);
    }
    Some(result)
}

fn python_isclose(first: f64, second: f64) -> bool {
    if first == second {
        return true;
    }
    if !first.is_finite() || !second.is_finite() {
        return false;
    }
    let tolerance = python_max_two(
        RESOURCE_REL_TOL * python_max_two(first.abs(), second.abs()),
        RESOURCE_ABS_TOL,
    );
    (first - second).abs() <= tolerance
}

fn first_key_index(keys: &[String], query: &str) -> Option<usize> {
    keys.iter().position(|key| key == query)
}

fn first_resource_index(resources: &[BareResourceRecord], query: &str) -> Option<usize> {
    resources
        .iter()
        .position(|resource| resource.resource_key == query)
}

fn first_capacity_index(
    capacities: &[BareResourceCapacityRecord],
    resource_key: &str,
    window_start: f64,
    window_end: f64,
) -> Option<usize> {
    capacities.iter().position(|capacity| {
        capacity.resource_key == resource_key
            && python_isclose(capacity.time_window_start, window_start)
            && python_isclose(capacity.time_window_end, window_end)
    })
}

fn map_value(values: &[(String, f64)], key: &str, default: f64) -> f64 {
    values
        .iter()
        .find_map(|(candidate, value)| (candidate == key).then_some(*value))
        .unwrap_or(default)
}

fn tuple_cmp(first: (f64, f64), second: (f64, f64)) -> Ordering {
    let Some(primary) = first.0.partial_cmp(&second.0) else {
        return Ordering::Equal;
    };
    match primary {
        Ordering::Equal => first.1.partial_cmp(&second.1).unwrap_or(Ordering::Equal),
        ordering => ordering,
    }
}

/// 判断资源在时间点是否可用 / Return whether the resource is available at a time point.
pub fn available_at(availability: &[(f64, f64)], time_point: f64) -> bool {
    availability.is_empty()
        || availability
            .iter()
            .any(|(start, end)| *start <= time_point && time_point <= *end)
}

/// 判断资源在整个区间是否可用 / Return whether the resource is available throughout an interval.
pub fn available_during(availability: &[(f64, f64)], start: f64, end: f64) -> bool {
    availability.is_empty()
        || availability
            .iter()
            .any(|(window_start, window_end)| *window_start <= start && end <= *window_end)
}

/// 计算区间有效容量 / Compute effective capacity during an interval.
pub fn effective_capacity(
    capacity: f64,
    availability: &[(f64, f64)],
    capacities: &[(f64, f64, f64)],
    start: f64,
    end: f64,
) -> f64 {
    if available_during(availability, start, end) {
        capacities
            .iter()
            .filter(|(override_start, override_end, _)| {
                *override_start < end && start < *override_end
            })
            .fold(capacity, |effective, (_, _, override_capacity)| {
                effective.min(*override_capacity)
            })
    } else {
        0.0
    }
}

/// 计算剩余容量 / Compute remaining capacity.
pub fn capacity_remaining(max_capacity: f64, used_capacity: f64) -> f64 {
    python_max_two(0.0, max_capacity - used_capacity)
}

/// 计算容量利用率 / Compute capacity utilization ratio.
pub fn capacity_utilization(max_capacity: f64, used_capacity: f64) -> f64 {
    if max_capacity <= 0.0 {
        0.0
    } else {
        python_min_two(1.0, used_capacity / max_capacity)
    }
}

/// 判断容量能否容纳额外需求 / Return whether capacity can accommodate an additional demand.
pub fn capacity_can_accommodate(max_capacity: f64, used_capacity: f64, demand: f64) -> bool {
    demand <= capacity_remaining(max_capacity, used_capacity)
}

/// 计算记录额外使用量后的已用容量 / Compute used capacity after recording an additional amount.
pub fn capacity_with_usage(used_capacity: f64, additional: f64) -> f64 {
    used_capacity + additional
}

/// 计算需求持续时间 / Compute demand duration.
pub fn demand_duration(start: f64, end: f64) -> f64 {
    end - start
}

/// 判断两个需求窗口是否严格半开重叠 / Return whether two demand windows overlap as half-open intervals.
pub fn demands_overlap(
    first_resource_key: &str,
    first_start: f64,
    first_end: f64,
    second_resource_key: &str,
    second_start: f64,
    second_end: f64,
) -> bool {
    first_resource_key == second_resource_key
        && first_start < second_end
        && second_start < first_end
}

/// 计算贡献比例后的有效需求 / Compute effective demand after applying a contribution ratio.
pub fn contribution_effective_demand(base_demand: f64, contribution_ratio: f64) -> f64 {
    base_demand * contribution_ratio
}

/// 计算利用率 / Compute a utilization ratio.
pub fn utilization_rate(total_capacity: f64, used_capacity: f64) -> f64 {
    if total_capacity <= 0.0 {
        0.0
    } else {
        python_min_two(1.0, used_capacity / total_capacity)
    }
}

/// 计算空闲容量 / Compute idle capacity.
pub fn utilization_idle_capacity(total_capacity: f64, used_capacity: f64) -> f64 {
    python_max_two(0.0, total_capacity - used_capacity)
}

/// 计算峰值利用率 / Compute peak utilization ratio.
pub fn utilization_peak_rate(total_capacity: f64, peak_usage: f64) -> f64 {
    if total_capacity <= 0.0 {
        0.0
    } else {
        python_min_two(1.0, peak_usage / total_capacity)
    }
}

/// 判断利用率是否超过阈值 / Return whether utilization exceeds a threshold.
pub fn utilization_is_overloaded(total_capacity: f64, used_capacity: f64, threshold: f64) -> bool {
    utilization_rate(total_capacity, used_capacity) > threshold
}

/// 判断资源在时间点是否空闲 / Return whether the resource is free at a time point.
pub fn availability_is_free(
    availability: &[(f64, f64)],
    occupied_windows: &[(f64, f64)],
    time_point: f64,
) -> bool {
    available_at(availability, time_point)
        && !occupied_windows
            .iter()
            .any(|(start, end)| *start <= time_point && time_point <= *end)
}

/// 计算区间内的空闲窗口 / Compute free windows within an interval.
pub fn availability_free_slots(
    availability: &[(f64, f64)],
    occupied_windows: &[(f64, f64)],
    start: f64,
    end: f64,
) -> Vec<(f64, f64)> {
    if !available_during(availability, start, end) {
        return Vec::new();
    }

    let mut sorted_occupied = occupied_windows
        .iter()
        .filter(|(occupied_start, occupied_end)| *occupied_start < end && *occupied_end > start)
        .map(|(occupied_start, occupied_end)| {
            (
                python_max_two(*occupied_start, start),
                python_min_two(*occupied_end, end),
            )
        })
        .collect::<Vec<_>>();
    sorted_occupied.sort_by(|first, second| tuple_cmp(*first, *second));

    let mut slots = Vec::new();
    let mut cursor = start;
    for (occupied_start, occupied_end) in sorted_occupied {
        if cursor < occupied_start {
            slots.push((cursor, occupied_start));
        }
        cursor = python_max_two(cursor, occupied_end);
    }
    if cursor < end {
        slots.push((cursor, end));
    }
    slots
}

/// 计算总占用时长 / Compute total occupied duration.
pub fn total_occupied_duration(occupied_windows: &[(f64, f64)]) -> f64 {
    compensated_float_sum(occupied_windows.iter().map(|(start, end)| end - start))
}

/// 返回首个资源索引 / Return the first resource index.
pub fn resource_index(resources: &[BareResourceRecord], resource_key: &str) -> Option<usize> {
    first_resource_index(resources, resource_key)
}

/// 返回首个容量索引 / Return the first capacity index.
pub fn capacity_index(
    capacities: &[BareResourceCapacityRecord],
    resource_key: &str,
    window_start: f64,
    window_end: f64,
) -> Option<usize> {
    first_capacity_index(capacities, resource_key, window_start, window_end)
}

/// 返回首个键索引 / Return the first key index.
pub fn key_index(keys: &[String], key: &str) -> Option<usize> {
    first_key_index(keys, key)
}

/// 返回按资源筛选的需求索引 / Return demand indices selected by resource.
pub fn demand_indices_for_resource(
    demands: &[BareResourceDemandRecord],
    resource_key: &str,
) -> Vec<usize> {
    demands
        .iter()
        .enumerate()
        .filter_map(|(index, demand)| (demand.resource_key == resource_key).then_some(index))
        .collect()
}

/// 返回按任务筛选的需求索引 / Return demand indices selected by task.
pub fn demand_indices_for_task(demands: &[BareResourceDemandRecord], task_key: &str) -> Vec<usize> {
    demands
        .iter()
        .enumerate()
        .filter_map(|(index, demand)| (demand.task_key == task_key).then_some(index))
        .collect()
}

/// 返回按任务筛选的贡献索引 / Return contribution indices selected by task.
pub fn contribution_indices_for_task(task_keys: &[String], task_key: &str) -> Vec<usize> {
    task_keys
        .iter()
        .enumerate()
        .filter_map(|(index, key)| (key == task_key).then_some(index))
        .collect()
}

/// 返回更新属性时保留的索引 / Return retained indices when updating an attribute.
pub fn attribute_retained_indices(keys: &[String], key: &str) -> Vec<usize> {
    keys.iter()
        .enumerate()
        .filter_map(|(index, candidate)| (candidate != key).then_some(index))
        .collect()
}

/// 构建更新属性后的键值快照 / Build the key-value snapshot after an attribute update.
pub fn attribute_update(
    attributes: &[(String, String)],
    key: &str,
    value: &str,
) -> Vec<(String, String)> {
    let mut updated = attributes
        .iter()
        .filter(|(candidate, _)| candidate != key)
        .cloned()
        .collect::<Vec<_>>();
    updated.push((key.to_owned(), value.to_owned()));
    updated
}

/// 使用补偿求和计算资源总需求 / Compute total resource demand with compensated summation.
pub fn total_demand_for_resource(demands: &[BareResourceDemandRecord], resource_key: &str) -> f64 {
    compensated_float_sum(
        demands
            .iter()
            .filter(|demand| demand.resource_key == resource_key)
            .map(|demand| demand.demand_amount),
    )
}

/// 计算资源利用率快照 / Compute a resource-utilization snapshot.
pub fn compute_utilization(
    resources: &[BareResourceRecord],
    demands: &[BareResourceDemandRecord],
    resource_key: &str,
) -> BareResourceUtilization {
    let Some(resource_index) = first_resource_index(resources, resource_key) else {
        return BareResourceUtilization {
            resource_key: resource_key.to_owned(),
            time_range_start: 0.0,
            time_range_end: 0.0,
            total_capacity: 0.0,
            used_capacity: 0.0,
            peak_usage: 0.0,
        };
    };
    let resource_demands = demands
        .iter()
        .filter(|demand| demand.resource_key == resource_key)
        .collect::<Vec<_>>();
    let used_capacity =
        compensated_float_sum(resource_demands.iter().map(|demand| demand.demand_amount));
    let peak_usage =
        python_max_sequence(resource_demands.iter().map(|demand| demand.demand_amount))
            .unwrap_or(0.0);
    let (time_range_start, time_range_end) = if resource_demands.is_empty() {
        (0.0, 0.0)
    } else {
        (
            python_min_sequence(
                resource_demands
                    .iter()
                    .map(|demand| demand.time_window_start),
            )
            .unwrap(),
            python_max_sequence(resource_demands.iter().map(|demand| demand.time_window_end))
                .unwrap(),
        )
    };

    BareResourceUtilization {
        resource_key: resource_key.to_owned(),
        time_range_start,
        time_range_end,
        // 利用率快照沿用资源默认容量；覆盖容量只影响区间可行性。
        // Utilization snapshots retain the default capacity; overrides only affect interval feasibility.
        total_capacity: resources[resource_index].capacity,
        used_capacity,
        peak_usage,
    }
}

/// 按资源注册顺序计算全部利用率快照。
/// Compute every utilization snapshot in resource registration order.
pub fn compute_all_utilizations(
    resources: &[BareResourceRecord],
    demands: &[BareResourceDemandRecord],
) -> Vec<BareResourceUtilization> {
    resources
        .iter()
        .map(|resource| compute_utilization(resources, demands, &resource.resource_key))
        .collect()
}

/// 返回与容量窗口严格半开重叠的需求索引 / Return demand indices that overlap a capacity window.
pub fn overlapping_demand_indices(
    demands: &[BareResourceDemandRecord],
    resource_key: &str,
    window_start: f64,
    window_end: f64,
) -> Vec<usize> {
    demands
        .iter()
        .enumerate()
        .filter_map(|(index, demand)| {
            (demand.resource_key == resource_key
                && demand.time_window_start < window_end
                && demand.time_window_end > window_start)
                .then_some(index)
        })
        .collect()
}

/// 构建并评估资源容量约束 / Build and evaluate resource-capacity constraints.
pub fn capacity_evaluation(
    capacities: &[BareResourceCapacityRecord],
    demands: &[BareResourceDemandRecord],
) -> BareResourceCapacityEvaluation {
    let records = capacities
        .iter()
        .map(|capacity| BareResourceCapacityResult {
            resource_key: capacity.resource_key.clone(),
            time_window_start: capacity.time_window_start,
            time_window_end: capacity.time_window_end,
            max_capacity: capacity.max_capacity,
            used_capacity: compensated_float_sum(
                overlapping_demand_indices(
                    demands,
                    &capacity.resource_key,
                    capacity.time_window_start,
                    capacity.time_window_end,
                )
                .into_iter()
                .map(|index| demands[index].demand_amount),
            ),
        })
        .collect::<Vec<_>>();
    let violation_indices = records
        .iter()
        .enumerate()
        .filter_map(|(index, capacity)| {
            (capacity.used_capacity > capacity.max_capacity).then_some(index)
        })
        .collect::<Vec<_>>();
    BareResourceCapacityEvaluation {
        is_feasible: violation_indices.is_empty(),
        records,
        violation_indices,
    }
}

/// 构建并评估资源需求约束 / Build and evaluate resource-demand constraints.
pub fn demand_evaluation(
    resources: &[BareResourceRecord],
    capacities: &[BareResourceCapacityRecord],
    demands: &[BareResourceDemandRecord],
) -> BareResourceDemandEvaluation {
    let statuses = demands
        .iter()
        .enumerate()
        .map(|(demand_index, demand)| {
            let shortfall = if let Some(capacity_index) = first_capacity_index(
                capacities,
                &demand.resource_key,
                demand.time_window_start,
                demand.time_window_end,
            ) {
                python_max_two(
                    0.0,
                    demand.demand_amount
                        - capacity_remaining(
                            capacities[capacity_index].max_capacity,
                            capacities[capacity_index].used_capacity,
                        ),
                )
            } else if let Some(resource_index) =
                first_resource_index(resources, &demand.resource_key)
            {
                let effective = effective_capacity(
                    resources[resource_index].capacity,
                    &resources[resource_index].availability,
                    &resources[resource_index].capacities,
                    demand.time_window_start,
                    demand.time_window_end,
                );
                python_max_two(0.0, demand.demand_amount - effective)
            } else {
                demand.demand_amount
            };
            BareResourceDemandStatus {
                demand_index,
                is_satisfied: shortfall <= 0.0,
                shortfall,
            }
        })
        .collect::<Vec<_>>();
    let unsatisfied_indices = statuses
        .iter()
        .filter_map(|status| (!status.is_satisfied).then_some(status.demand_index))
        .collect::<Vec<_>>();
    let mandatory_violation_indices = unsatisfied_indices
        .iter()
        .copied()
        .filter(|index| demands[*index].is_mandatory)
        .collect::<Vec<_>>();
    BareResourceDemandEvaluation {
        is_feasible: mandatory_violation_indices.is_empty(),
        statuses,
        unsatisfied_indices,
        mandatory_violation_indices,
    }
}

/// 计算资源上下文窗口剩余容量 / Compute remaining capacity for a resource-context window.
pub fn context_remaining_capacity(
    resources: &[BareResourceRecord],
    capacities: &[BareResourceCapacityRecord],
    resource_key: &str,
    window_start: f64,
    window_end: f64,
) -> f64 {
    if let Some(capacity_index) =
        first_capacity_index(capacities, resource_key, window_start, window_end)
    {
        return capacity_remaining(
            capacities[capacity_index].max_capacity,
            capacities[capacity_index].used_capacity,
        );
    }
    if let Some(resource_index) = first_resource_index(resources, resource_key) {
        return effective_capacity(
            resources[resource_index].capacity,
            &resources[resource_index].availability,
            &resources[resource_index].capacities,
            window_start,
            window_end,
        );
    }
    0.0
}

/// 按约束名查找影子价格 / Find a shadow price by constraint name.
pub fn price_by_name(prices: &[(String, f64)], constraint_name: &str) -> f64 {
    prices
        .iter()
        .find_map(|(name, price)| (name == constraint_name).then_some(*price))
        .unwrap_or(0.0)
}

/// 按资源与窗口查找影子价格 / Find a shadow price by resource and window.
pub fn resource_price(
    resource_prices: &[(String, f64, f64, f64)],
    resource_key: &str,
    window_start: f64,
    window_end: f64,
) -> f64 {
    resource_prices
        .iter()
        .find_map(|(key, start, end, price)| {
            (key == resource_key
                && python_isclose(*start, window_start)
                && python_isclose(*end, window_end))
            .then_some(*price)
        })
        .unwrap_or(0.0)
}

/// 计算一组需求的定价成本 / Compute pricing cost for a set of demands.
pub fn total_pricing_cost(
    resource_prices: &[(String, f64, f64, f64)],
    demands: &[(String, f64, f64, f64)],
) -> f64 {
    compensated_float_sum(
        demands
            .iter()
            .map(|(resource_key, window_start, window_end, amount)| {
                resource_price(resource_prices, resource_key, *window_start, *window_end) * amount
            }),
    )
}

/// 计算指定任务的资源定价成本 / Compute resource pricing cost for one task.
pub fn pricing_cost_for_task(
    resource_prices: &[(String, f64, f64, f64)],
    demands: &[BareResourceDemandRecord],
    task_key: &str,
) -> f64 {
    total_pricing_cost(
        resource_prices,
        &demands
            .iter()
            .filter(|demand| demand.task_key == task_key)
            .map(|demand| {
                (
                    demand.resource_key.clone(),
                    demand.time_window_start,
                    demand.time_window_end,
                    demand.demand_amount,
                )
            })
            .collect::<Vec<_>>(),
    )
}

/// 构建资源使用量目标项 / Build resource usage-objective terms.
pub fn usage_objective_terms(
    resource_keys: &[String],
    windows: &[BareResourceUsageWindow],
    weights: &[(String, f64, f64, f64)],
    default_weight: f64,
) -> Vec<BareResourceUsageTerm> {
    let mut terms = Vec::new();
    for resource_key in resource_keys {
        for window in windows {
            let weight = weights
                .iter()
                .find_map(|(candidate_key, candidate_start, candidate_end, weight)| {
                    (candidate_key == resource_key
                        && *candidate_start == window.start
                        && *candidate_end == window.end)
                        .then_some(*weight)
                })
                .unwrap_or(default_weight);
            if weight > 0.0 {
                terms.push(BareResourceUsageTerm {
                    resource_key: resource_key.clone(),
                    window_start: window.start,
                    window_end: window.end,
                    weight,
                    variable_name: format!(
                        "usage_{resource_key}_{}_{}",
                        window.start_text, window.end_text
                    ),
                });
            }
        }
    }
    terms
}

/// 构建资源容量目标项 / Build resource volume-objective terms.
pub fn volume_objective_terms(
    resource_keys: &[String],
    weights: &[(String, f64)],
    fixed_costs: &[(String, f64)],
    default_weight: f64,
) -> Vec<BareResourceVolumeTerm> {
    resource_keys
        .iter()
        .filter_map(|resource_key| {
            let weight = map_value(weights, resource_key, default_weight);
            (weight > 0.0).then(|| BareResourceVolumeTerm {
                resource_key: resource_key.clone(),
                weight,
                variable_name: format!("volume_{resource_key}"),
                fixed_cost: map_value(fixed_costs, resource_key, 0.0),
            })
        })
        .collect()
}

/// 计算资源容量节省结果 / Compute resource volume-savings result.
pub fn volume_savings(
    original_volumes: &[(String, f64)],
    optimized_volumes: &[(String, f64)],
) -> BareResourceVolumeSavings {
    BareResourceVolumeSavings {
        original_volume: compensated_float_sum(original_volumes.iter().map(|(_, value)| *value)),
        optimized_volume: compensated_float_sum(optimized_volumes.iter().map(|(_, value)| *value)),
    }
}

/// 计算容量节省比例 / Compute the volume-savings ratio.
pub fn savings_ratio(original_volume: f64, optimized_volume: f64) -> f64 {
    if original_volume <= 0.0 {
        0.0
    } else {
        python_max_two(0.0, 1.0 - optimized_volume / original_volume)
    }
}

/// 生成资源目标名称 / Generate a resource objective name.
pub fn objective_name(prefix: &str, resource_key: &str) -> String {
    format!("{prefix}_{resource_key}")
}

/// 生成资源容量约束名称 / Generate a resource-capacity constraint name.
pub fn capacity_constraint_name(
    prefix: &str,
    resource_key: &str,
    window_start_text: &str,
    window_end_text: &str,
) -> String {
    format!("{prefix}_{resource_key}_{window_start_text}_{window_end_text}")
}

/// 生成资源需求约束名称 / Generate a resource-demand constraint name.
pub fn demand_constraint_name(prefix: &str, task_key: &str, resource_key: &str) -> String {
    format!("{prefix}_{task_key}_{resource_key}")
}

/// 生成资源使用量变量名 / Generate a resource usage-variable name.
pub fn usage_variable_name(
    resource_key: &str,
    window_start_text: &str,
    window_end_text: &str,
) -> String {
    format!("usage_{resource_key}_{window_start_text}_{window_end_text}")
}

/// 生成资源容量变量名 / Generate a resource volume-variable name.
pub fn volume_variable_name(resource_key: &str) -> String {
    format!("volume_{resource_key}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource(
        resource_key: &str,
        capacity: f64,
        availability: &[(f64, f64)],
    ) -> BareResourceRecord {
        BareResourceRecord {
            resource_key: resource_key.to_owned(),
            capacity,
            availability: availability.to_vec(),
            capacities: Vec::new(),
        }
    }

    fn demand(
        resource_key: &str,
        task_key: &str,
        start: f64,
        end: f64,
        amount: f64,
        is_mandatory: bool,
    ) -> BareResourceDemandRecord {
        BareResourceDemandRecord {
            resource_key: resource_key.to_owned(),
            task_key: task_key.to_owned(),
            time_window_start: start,
            time_window_end: end,
            demand_amount: amount,
            is_mandatory,
        }
    }

    #[test]
    fn availability_requires_one_inclusive_window_and_never_merges_windows() {
        let windows = vec![(0.0, 2.0), (4.0, 6.0)];
        assert!(available_at(&windows, 0.0));
        assert!(available_at(&windows, 2.0));
        assert!(!available_at(&windows, 3.0));
        assert!(available_during(&windows, 4.0, 6.0));
        assert!(!available_during(&windows, 2.0, 4.0));

        // 相邻、重叠和有间隙的窗口均不能拼接成单个可用区间。
        // Adjacent, overlapping and gapped windows never form one available interval.
        assert!(!available_during(&[(0.0, 2.0), (2.0, 4.0)], 0.0, 4.0));
        assert!(!available_during(&[(0.0, 3.0), (2.0, 5.0)], 1.0, 4.0));
        assert!(!available_during(&[(0.0, 2.0), (3.0, 5.0)], 1.0, 4.0));

        assert!(available_at(&[(5.0, 5.0)], 5.0));
        assert!(available_during(&[(5.0, 5.0)], 5.0, 5.0));
        assert!(!available_during(&[(5.0, 5.0)], 4.9, 5.1));
        assert!(!available_at(&[(6.0, 5.0)], 5.5));
        assert!(!available_during(&[(6.0, 5.0)], 5.5, 5.5));

        // 公开查询保留旧 Python 的原样比较顺序，包括反向请求与非有限值。
        // Public queries preserve legacy Python comparison order, including reversed requests and non-finite values.
        assert!(available_during(&windows, 6.0, 4.0));
        assert!(available_at(&[], f64::NAN));
        assert!(available_during(&[], f64::NAN, f64::NAN));
        assert!(!available_at(&windows, f64::NAN));
        assert!(!available_during(&windows, f64::NAN, 1.0));
        assert!(available_during(
            &[(0.0, f64::INFINITY)],
            0.0,
            f64::INFINITY
        ));
    }

    #[test]
    fn capacity_metrics_preserve_python_nan_and_infinity_order() {
        assert_eq!(capacity_remaining(f64::NAN, 1.0), 0.0);
        assert_eq!(capacity_utilization(f64::NAN, 1.0), 1.0);
        assert_eq!(capacity_utilization(2.0, 3.0), 1.0);
        assert_eq!(capacity_utilization(2.0, f64::NAN), 1.0);
        assert!(!capacity_can_accommodate(2.0, f64::NAN, 1.0));
    }

    #[test]
    fn free_slots_clip_merge_and_preserve_stable_sorting() {
        let occupied = vec![(3.0, 7.0), (1.0, 2.0), (2.0, 4.0)];
        assert_eq!(
            availability_free_slots(&[], &occupied, 0.0, 10.0),
            vec![(0.0, 1.0), (7.0, 10.0)]
        );
        assert!(availability_free_slots(&[(0.0, 1.0)], &[], 0.0, 2.0).is_empty());
    }

    #[test]
    fn nan_first_tuple_keys_remain_unordered_and_stable() {
        let mut windows = [(f64::NAN, 2.0), (f64::NAN, 1.0)];
        windows.sort_by(|first, second| tuple_cmp(*first, *second));
        assert_eq!(
            windows
                .iter()
                .map(|(_, window_end)| *window_end)
                .collect::<Vec<_>>(),
            vec![2.0, 1.0]
        );
    }

    #[test]
    fn compensated_duration_and_demand_sums_match_python_sum() {
        assert_eq!(
            total_occupied_duration(&[(0.0, 1e16), (0.0, 1.0), (0.0, -1e16)]),
            1.0
        );
        let demands = vec![
            demand("r", "t", 0.0, 1.0, 1e16, true),
            demand("r", "t", 0.0, 1.0, 1.0, true),
            demand("r", "t", 0.0, 1.0, -1e16, true),
        ];
        assert_eq!(total_demand_for_resource(&demands, "r"), 1.0);
    }

    #[test]
    fn capacity_constraints_use_half_open_overlap() {
        let capacities = vec![BareResourceCapacityRecord {
            resource_key: "r".into(),
            time_window_start: 0.0,
            time_window_end: 10.0,
            max_capacity: 5.0,
            used_capacity: 0.0,
        }];
        let demands = vec![
            demand("r", "t0", 10.0, 11.0, 5.0, true),
            demand("r", "t1", 0.0, 10.0, 3.0, true),
        ];
        let evaluation = capacity_evaluation(&capacities, &demands);
        assert_eq!(evaluation.records[0].used_capacity, 3.0);
        assert!(evaluation.is_feasible);
    }

    #[test]
    fn demand_constraint_uses_isclose_capacity_then_availability_fallback() {
        let resources = vec![resource("r", 4.0, &[(0.0, 2.0)]), resource("r", 99.0, &[])];
        let capacities = vec![BareResourceCapacityRecord {
            resource_key: "r".into(),
            time_window_start: 0.1 + 0.2,
            time_window_end: 1.0,
            max_capacity: 2.0,
            used_capacity: 1.5,
        }];
        let demands = vec![
            demand("r", "t0", 0.3, 1.0, 1.0, true),
            demand("r", "t1", 1.0, 2.0, 5.0, false),
            demand("missing", "t2", 0.0, 1.0, 7.0, true),
        ];
        let evaluation = demand_evaluation(&resources, &capacities, &demands);
        assert_eq!(evaluation.statuses[0].shortfall, 0.5);
        assert_eq!(evaluation.statuses[1].shortfall, 1.0);
        assert_eq!(evaluation.statuses[2].shortfall, 7.0);
        assert_eq!(evaluation.unsatisfied_indices, vec![0, 1, 2]);
        assert_eq!(evaluation.mandatory_violation_indices, vec![0, 2]);
        assert!(!evaluation.is_feasible);
    }

    #[test]
    fn aggregation_metrics_use_first_duplicate_and_compensated_sum() {
        let resources = vec![
            resource("r", float_cmp_capacity(), &[]),
            resource("r", 1.0, &[]),
        ];
        let demands = vec![
            demand("r", "t0", 0.0, 1.0, 1e16, true),
            demand("r", "t1", 1.0, 2.0, 1.0, true),
            demand("r", "t2", 2.0, 3.0, -1e16, true),
        ];
        let utilization = compute_utilization(&resources, &demands, "r");
        assert_eq!(utilization.total_capacity, float_cmp_capacity());
        assert_eq!(utilization.used_capacity, 1.0);
        assert_eq!(utilization.time_range_start, 0.0);
        assert_eq!(utilization.time_range_end, 3.0);
    }

    #[test]
    fn utilization_keeps_default_capacity_when_availability_and_overrides_exist() {
        let mut scoped = resource("r", 8.0, &[(0.0, 2.0)]);
        scoped.capacities = vec![(0.0, 1.0, 3.0)];
        let resources = vec![scoped];
        let demands = vec![demand("r", "t0", 4.0, 6.0, 2.0, true)];

        let utilization = compute_utilization(&resources, &demands, "r");

        assert_eq!(utilization.total_capacity, 8.0);
        assert_eq!(
            effective_capacity(
                8.0,
                &resources[0].availability,
                &resources[0].capacities,
                0.0,
                1.0
            ),
            3.0
        );
    }

    #[test]
    fn all_utilizations_preserve_registration_order_and_duplicate_keys() {
        let resources = vec![
            resource("a", 4.0, &[]),
            resource("b", 3.0, &[]),
            resource("a", 99.0, &[]),
        ];
        let demands = vec![
            demand("a", "t0", 0.0, 2.0, 1.0, true),
            demand("b", "t1", 1.0, 4.0, 2.0, true),
        ];
        let utilizations = compute_all_utilizations(&resources, &demands);

        assert_eq!(
            utilizations
                .iter()
                .map(|utilization| utilization.resource_key.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b", "a"]
        );
        assert_eq!(utilizations[0].total_capacity, 4.0);
        assert_eq!(utilizations[1].total_capacity, 3.0);
        assert_eq!(utilizations[2], utilizations[0]);
        assert!(compute_all_utilizations(&[], &demands).is_empty());
    }

    fn float_cmp_capacity() -> f64 {
        3.0
    }

    #[test]
    fn shadow_price_matching_is_ordered_isclose_and_compensated() {
        let prices = vec![
            ("r".into(), 0.1 + 0.2, 1.0, 2.5),
            ("r".into(), 0.3, 1.0, 20.0),
        ];
        assert_eq!(resource_price(&prices, "r", 0.3, 1.0), 2.5);
        assert_eq!(
            total_pricing_cost(
                &prices,
                &[
                    ("r".into(), 0.3, 1.0, 1e16),
                    ("r".into(), 0.3, 1.0, 1.0),
                    ("r".into(), 0.3, 1.0, -1e16),
                ],
            ),
            2.5
        );
    }

    #[test]
    fn objective_terms_preserve_nested_order_and_text_names() {
        let windows = vec![BareResourceUsageWindow {
            start: 1e20,
            end: 1.0,
            start_text: "1e+20".into(),
            end_text: "1.0".into(),
        }];
        let terms = usage_objective_terms(&["r0".into()], &windows, &[], 1.0);
        assert_eq!(terms[0].variable_name, "usage_r0_1e+20_1.0");
    }

    #[test]
    fn attribute_updates_keep_order_and_replace_every_matching_key() {
        let attributes = vec![
            ("a".into(), "1".into()),
            ("b".into(), "2".into()),
            ("a".into(), "3".into()),
            ("c".into(), "4".into()),
        ];
        assert_eq!(
            attribute_update(&attributes, "a", "5"),
            vec![
                ("b".into(), "2".into()),
                ("c".into(), "4".into()),
                ("a".into(), "5".into()),
            ]
        );
        assert_eq!(
            attribute_update(&attributes, "d", "6").last(),
            Some(&("d".into(), "6".into()))
        );
    }
}
