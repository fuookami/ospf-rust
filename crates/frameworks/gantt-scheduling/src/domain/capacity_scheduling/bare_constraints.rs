//! Capacity scheduling 裸值聚合与约束 / Bare-value capacity scheduling aggregation and constraints.
//!
//! Python 公开对象只转换为快照；键去重、求和、容量判定和目标项选择由 Rust 执行。
//! Python public objects become snapshots; Rust owns key de-duplication, sums,
//! capacity decisions and objective-term selection.

use std::collections::{HashMap, HashSet};

use crate::domain::task_compilation::compensated_float_sum;

/// Python 键快照，区分缺属性、显式 `None` 和字符串值。
/// Python key snapshot distinguishing a missing attribute, explicit `None`, and a string.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BareCapacityKey {
    Missing,
    Null,
    Value(String),
}

impl BareCapacityKey {
    /// 转为旧访问器发布的 `""` 或 `None`。
    /// Convert to the `""` or `None` value published by the legacy accessor.
    pub fn as_python_value(&self) -> Option<String> {
        match self {
            Self::Missing => Some(String::new()),
            Self::Null => None,
            Self::Value(value) => Some(value.clone()),
        }
    }

    fn matches_query(&self, query: Option<&str>) -> bool {
        match (self, query) {
            (Self::Value(value), Some(query)) => value == query,
            (Self::Missing | Self::Null, None) => true,
            _ => false,
        }
    }
}

/// Capacity 分配快照 / Capacity assignment snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityAssignment {
    pub work_item_key: BareCapacityKey,
    pub assignment_amount: f64,
}

/// Capacity 负载快照 / Capacity load snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityLoad {
    pub capacity_slot_key: BareCapacityKey,
    pub load_amount: f64,
}

/// Capacity 容量记录快照 / Capacity record snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityRecord {
    pub capacity_slot_key: Option<String>,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub max_capacity: f64,
}

/// Capacity 容量约束结果 / Capacity constraint result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityConstraint {
    pub capacity_slot_key: Option<String>,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub max_capacity: f64,
    pub used_capacity: f64,
}

/// Capacity 需求满足结果 / Capacity demand-satisfaction result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityDemandSatisfaction {
    pub work_item_key: Option<String>,
    pub is_satisfied: bool,
    pub assigned_amount: f64,
    pub shortfall: f64,
}

/// Capacity 使用量目标时间窗口快照 / Capacity usage-objective time-window snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityTimeWindow {
    pub start: f64,
    pub end: f64,
    pub start_text: String,
    pub end_text: String,
}

/// Capacity 使用量权重快照 / Capacity usage-weight snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityUsageWeight {
    pub slot_key: String,
    pub window_start: f64,
    pub window_end: f64,
    pub weight: f64,
}

/// Capacity 使用量目标项 / Capacity usage-objective term.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityUsageTerm {
    pub slot_key: String,
    pub window_start: f64,
    pub window_end: f64,
    pub weight: f64,
    pub variable_name: String,
}

/// Capacity 容量目标项 / Capacity volume-objective term.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityVolumeTerm {
    pub slot_key: String,
    pub weight: f64,
    pub variable_name: String,
    pub fixed_cost: f64,
}

/// Capacity 容量节省结果 / Capacity volume-savings result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareCapacityVolumeSavings {
    pub original_volume: f64,
    pub optimized_volume: f64,
}

fn first_unique_keys(keys: impl IntoIterator<Item = BareCapacityKey>) -> Vec<Option<String>> {
    let mut seen = HashSet::new();
    keys.into_iter()
        .map(|key| key.as_python_value())
        .filter(|key| seen.insert(key.clone()))
        .collect()
}

/// 返回首个匹配键的原输入索引 / Return the original input index of the first matching key.
pub fn key_index(keys: &[BareCapacityKey], query: Option<&str>) -> Option<usize> {
    keys.iter().position(|key| key.matches_query(query))
}

/// 返回所有匹配键的原输入索引，保持输入顺序。
/// Return every original input index whose key matches, preserving input order.
pub fn matching_key_indices(keys: &[BareCapacityKey], query: Option<&str>) -> Vec<usize> {
    keys.iter()
        .enumerate()
        .filter_map(|(index, key)| key.matches_query(query).then_some(index))
        .collect()
}

fn python_max_two(first: f64, second: f64) -> f64 {
    if second > first { second } else { first }
}

fn map_value(values: &[(String, f64)], key: &str, default: f64) -> f64 {
    values
        .iter()
        .find_map(|(candidate, value)| (candidate == key).then_some(*value))
        .unwrap_or(default)
}

/// 按首次出现顺序返回工作项键 / Return work-item keys in first-seen order.
pub fn work_item_keys(assignments: &[BareCapacityAssignment]) -> Vec<Option<String>> {
    first_unique_keys(
        assignments
            .iter()
            .map(|assignment| assignment.work_item_key.clone()),
    )
}

/// 使用 Python 3.13 补偿求和计算槽负载 / Compute slot load with Python 3.13 compensated summation.
pub fn total_load_for_slot(loads: &[BareCapacityLoad], slot_key: Option<&str>) -> f64 {
    compensated_float_sum(
        loads
            .iter()
            .filter(|load| load.capacity_slot_key.matches_query(slot_key))
            .map(|load| load.load_amount),
    )
}

/// 构建容量记录 / Build capacity constraints.
pub fn capacity_constraints(
    capacities: &[BareCapacityRecord],
    loads: &[BareCapacityLoad],
) -> Vec<BareCapacityConstraint> {
    let mut totals: HashMap<BareCapacityKey, f64> = HashMap::new();
    for load in loads {
        if matches!(
            load.capacity_slot_key,
            BareCapacityKey::Missing | BareCapacityKey::Null
        ) {
            continue;
        }
        *totals.entry(load.capacity_slot_key.clone()).or_insert(0.0) += load.load_amount;
    }

    capacities
        .iter()
        .map(|capacity| {
            let snapshot = capacity
                .capacity_slot_key
                .as_ref()
                .map_or(BareCapacityKey::Null, |value| {
                    BareCapacityKey::Value(value.clone())
                });
            BareCapacityConstraint {
                capacity_slot_key: capacity.capacity_slot_key.clone(),
                time_window_start: capacity.time_window_start,
                time_window_end: capacity.time_window_end,
                max_capacity: capacity.max_capacity,
                used_capacity: totals.get(&snapshot).copied().unwrap_or(0.0),
            }
        })
        .collect()
}

/// 使用逐槽补偿求和构建容量记录，保留无公开负载元组时的旧访问器语义。
/// Build capacity records with per-slot compensated sums for the legacy accessor path.
pub fn capacity_constraints_compensated(
    capacities: &[BareCapacityRecord],
    loads: &[BareCapacityLoad],
) -> Vec<BareCapacityConstraint> {
    capacities
        .iter()
        .map(|capacity| BareCapacityConstraint {
            capacity_slot_key: capacity.capacity_slot_key.clone(),
            time_window_start: capacity.time_window_start,
            time_window_end: capacity.time_window_end,
            max_capacity: capacity.max_capacity,
            used_capacity: total_load_for_slot(loads, capacity.capacity_slot_key.as_deref()),
        })
        .collect()
}

/// 返回超容记录索引 / Return indices of over-capacity records.
pub fn over_capacity_indices(capacities: &[BareCapacityConstraint]) -> Vec<usize> {
    capacities
        .iter()
        .enumerate()
        .filter_map(|(index, capacity)| {
            (capacity.used_capacity > capacity.max_capacity).then_some(index)
        })
        .collect()
}

/// 保留 Python `max(0.0, value)` 的特殊值行为 / Preserve Python `max(0.0, value)` special values.
pub fn remaining_capacity(max_capacity: f64, used_capacity: f64) -> f64 {
    python_max_two(0.0, max_capacity - used_capacity)
}

/// 聚合剩余容量宿主边界 / Aggregation remaining-capacity host boundary.
///
/// Rust 决定容量记录是否存在以及字段读取顺序，宿主仅实现对象协议。
/// Rust decides whether the capacity record exists and controls field-read
/// order; the host only implements object protocols.
pub trait RemainingCapacityBackend {
    /// 宿主对象 / Host object.
    type Object;
    /// 宿主错误 / Host error.
    type Error;

    /// 查找首个容量槽记录 / Find the first capacity-slot record.
    fn capacity(&self, slot_key: &str) -> Result<Option<Self::Object>, Self::Error>;

    /// 读取剩余容量字段 / Read the remaining-capacity field.
    fn remaining(&self, capacity: &Self::Object) -> Result<Self::Object, Self::Error>;

    /// 将字段转换为浮点值 / Convert the field to a float.
    fn float(&self, value: &Self::Object) -> Result<f64, Self::Error>;
}

/// 按宿主协议读取聚合剩余容量 / Read aggregation remaining capacity through host protocols.
pub fn aggregation_remaining_capacity<B: RemainingCapacityBackend>(
    backend: &B,
    slot_key: &str,
    missing: f64,
) -> Result<f64, B::Error> {
    let Some(capacity) = backend.capacity(slot_key)? else {
        return Ok(missing);
    };
    let remaining = backend.remaining(&capacity)?;
    backend.float(&remaining)
}

/// 构建需求满足约束 / Build demand-satisfaction constraints.
pub fn demand_constraints(
    assignments: &[BareCapacityAssignment],
    work_item_keys: &[Option<String>],
    required_amount: f64,
) -> Vec<BareCapacityDemandSatisfaction> {
    let mut totals: HashMap<BareCapacityKey, f64> = HashMap::new();
    for assignment in assignments {
        let key = match &assignment.work_item_key {
            BareCapacityKey::Missing => BareCapacityKey::Value(String::new()),
            key => key.clone(),
        };
        *totals.entry(key).or_insert(0.0) += assignment.assignment_amount;
    }

    work_item_keys
        .iter()
        .map(|key| {
            let snapshot = key.as_ref().map_or(BareCapacityKey::Null, |value| {
                BareCapacityKey::Value(value.clone())
            });
            let total_assigned = totals.get(&snapshot).copied().unwrap_or(0.0);
            let required = if required_amount > 0.0 {
                required_amount
            } else {
                total_assigned
            };
            let shortfall = python_max_two(0.0, required - total_assigned);
            BareCapacityDemandSatisfaction {
                work_item_key: key.clone(),
                is_satisfied: shortfall <= 1e-9,
                assigned_amount: total_assigned,
                shortfall,
            }
        })
        .collect()
}

/// 构建容量使用量目标项 / Build capacity usage-objective terms.
pub fn usage_objective_terms(
    slot_keys: &[String],
    windows: &[BareCapacityTimeWindow],
    weights: &[BareCapacityUsageWeight],
    default_weight: f64,
) -> Vec<BareCapacityUsageTerm> {
    let mut terms = Vec::new();
    for slot_key in slot_keys {
        for window in windows {
            let weight = weights
                .iter()
                .find_map(|candidate| {
                    (candidate.slot_key == *slot_key
                        && candidate.window_start == window.start
                        && candidate.window_end == window.end)
                        .then_some(candidate.weight)
                })
                .unwrap_or(default_weight);
            if weight > 0.0 {
                terms.push(BareCapacityUsageTerm {
                    slot_key: slot_key.clone(),
                    window_start: window.start,
                    window_end: window.end,
                    weight,
                    variable_name: format!(
                        "usage_{slot_key}_{}_{}",
                        window.start_text, window.end_text
                    ),
                });
            }
        }
    }
    terms
}

/// 构建容量目标项 / Build capacity volume-objective terms.
pub fn volume_objective_terms(
    slot_keys: &[String],
    weights: &[(String, f64)],
    fixed_costs: &[(String, f64)],
    default_weight: f64,
) -> Vec<BareCapacityVolumeTerm> {
    slot_keys
        .iter()
        .filter_map(|slot_key| {
            let weight = map_value(weights, slot_key, default_weight);
            (weight > 0.0).then(|| BareCapacityVolumeTerm {
                slot_key: slot_key.clone(),
                weight,
                variable_name: format!("volume_{slot_key}"),
                fixed_cost: map_value(fixed_costs, slot_key, 0.0),
            })
        })
        .collect()
}

/// 计算容量节省结果 / Compute capacity volume savings.
pub fn volume_savings(
    original_volumes: &[(String, f64)],
    optimized_volumes: &[(String, f64)],
) -> BareCapacityVolumeSavings {
    BareCapacityVolumeSavings {
        original_volume: compensated_float_sum(original_volumes.iter().map(|(_, value)| *value)),
        optimized_volume: compensated_float_sum(optimized_volumes.iter().map(|(_, value)| *value)),
    }
}

/// 计算节省比例 / Compute savings ratio.
pub fn savings_ratio(original_volume: f64, optimized_volume: f64) -> f64 {
    if original_volume <= 0.0 {
        0.0
    } else {
        python_max_two(0.0, 1.0 - optimized_volume / original_volume)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assignment(key: BareCapacityKey, amount: f64) -> BareCapacityAssignment {
        BareCapacityAssignment {
            work_item_key: key,
            assignment_amount: amount,
        }
    }

    fn load(key: BareCapacityKey, amount: f64) -> BareCapacityLoad {
        BareCapacityLoad {
            capacity_slot_key: key,
            load_amount: amount,
        }
    }

    #[test]
    fn work_item_keys_preserve_missing_empty_and_none_distinction() {
        let assignments = vec![
            assignment(BareCapacityKey::Missing, 0.0),
            assignment(BareCapacityKey::Null, 0.0),
            assignment(BareCapacityKey::Value("w".into()), 0.0),
            assignment(BareCapacityKey::Value(String::new()), 0.0),
            assignment(BareCapacityKey::Missing, 0.0),
        ];
        assert_eq!(
            work_item_keys(&assignments),
            vec![Some(String::new()), None, Some("w".into())]
        );
    }

    #[test]
    fn lookup_indices_preserve_none_duplicates_and_input_order() {
        let keys = vec![
            BareCapacityKey::Missing,
            BareCapacityKey::Value("w".into()),
            BareCapacityKey::Null,
            BareCapacityKey::Value("w".into()),
        ];

        assert_eq!(key_index(&keys, Some("w")), Some(1));
        assert_eq!(matching_key_indices(&keys, Some("w")), vec![1, 3]);
        assert_eq!(key_index(&keys, None), Some(0));
        assert_eq!(matching_key_indices(&keys, None), vec![0, 2]);
        assert_eq!(key_index(&[], Some("w")), None);
    }

    #[test]
    fn capacity_sum_uses_compensated_python_sum() {
        let loads = vec![
            load(BareCapacityKey::Value("s".into()), 1e16),
            load(BareCapacityKey::Value("s".into()), 1.0),
            load(BareCapacityKey::Value("s".into()), -1e16),
        ];
        assert_eq!(total_load_for_slot(&loads, Some("s")), 1.0);
    }

    #[test]
    fn capacity_constraints_skip_null_keys_and_use_sequential_sums() {
        let capacities = vec![BareCapacityRecord {
            capacity_slot_key: Some("s".into()),
            time_window_start: 0.0,
            time_window_end: 1.0,
            max_capacity: 10.0,
        }];
        let loads = vec![
            load(BareCapacityKey::Value("s".into()), 1e16),
            load(BareCapacityKey::Value("s".into()), 1.0),
            load(BareCapacityKey::Value("s".into()), -1e16),
            load(BareCapacityKey::Null, 100.0),
            load(BareCapacityKey::Missing, 100.0),
        ];
        let result = capacity_constraints(&capacities, &loads);
        assert_eq!(result[0].used_capacity, 0.0);
        assert_eq!(
            capacity_constraints_compensated(&capacities, &loads)[0].used_capacity,
            1.0
        );
    }

    #[test]
    fn demand_totals_use_sequential_accumulation() {
        let assignments = vec![
            assignment(BareCapacityKey::Value("w".into()), 1e16),
            assignment(BareCapacityKey::Value("w".into()), 1.0),
            assignment(BareCapacityKey::Value("w".into()), -1e16),
        ];
        let result = demand_constraints(&assignments, &[Some("w".into())], 2.0);
        assert_eq!(result[0].assigned_amount, 0.0);
        assert_eq!(result[0].shortfall, 2.0);
    }

    #[test]
    fn demand_missing_key_matches_published_empty_string() {
        let assignments = vec![
            assignment(BareCapacityKey::Missing, 2.0),
            assignment(BareCapacityKey::Value(String::new()), 3.0),
        ];
        let result = demand_constraints(&assignments, &[Some(String::new())], 10.0);
        assert_eq!(result[0].assigned_amount, 5.0);
        assert_eq!(result[0].shortfall, 5.0);
    }

    #[test]
    fn objective_terms_preserve_nested_order_and_positive_filter() {
        let windows = vec![
            BareCapacityTimeWindow {
                start: 0.0,
                end: 1.0,
                start_text: "0.0".into(),
                end_text: "1.0".into(),
            },
            BareCapacityTimeWindow {
                start: 1.0,
                end: 2.0,
                start_text: "1.0".into(),
                end_text: "2.0".into(),
            },
        ];
        let weights = vec![BareCapacityUsageWeight {
            slot_key: "s1".into(),
            window_start: 0.0,
            window_end: 1.0,
            weight: 0.0,
        }];
        let terms = usage_objective_terms(&["s1".into()], &windows, &weights, 1.0);
        assert_eq!(terms.len(), 1);
        assert_eq!(terms[0].variable_name, "usage_s1_1.0_2.0");
    }

    #[test]
    fn remaining_and_savings_preserve_python_max_behavior() {
        assert_eq!(remaining_capacity(f64::NAN, 1.0), 0.0);
        assert_eq!(savings_ratio(f64::NAN, 1.0), 0.0);
        assert_eq!(savings_ratio(100.0, 150.0), 0.0);
        assert_eq!(savings_ratio(100.0, 60.0), 0.4);
    }
}
