//! Bunch compilation 裸值聚合与约束 / Bare-value bunch compilation aggregation and constraints.
//!
//! Python 公开对象只转换为快照；键去重、求和、需求判定和目标项选择由 Rust 执行。
//! Python public objects become snapshots; Rust owns key de-duplication, sums,
//! demand decisions and objective-term selection.

use std::collections::{HashMap, HashSet};

use crate::domain::task_compilation::compensated_float_sum;

/// Python 键快照，区分缺属性、显式 `None` 和字符串值。
/// Python key snapshot distinguishing a missing attribute, explicit `None`, and a string.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BareBunchKey {
    Missing,
    Null,
    Value(String),
}

impl BareBunchKey {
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

/// Bunch 分配快照 / Bunch assignment snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareBunchAssignment {
    pub item_key: BareBunchKey,
    pub bunch_key: BareBunchKey,
    pub demand: f64,
    pub assignment_ratio: f64,
}

/// Bunch 容量记录快照 / Bunch capacity-record snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareBunchCapacity {
    pub bunch_key: Option<String>,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub max_capacity: f64,
}

/// Bunch 容量约束结果 / Bunch capacity-constraint result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareBunchCapacityConstraint {
    pub bunch_key: Option<String>,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub max_capacity: f64,
    pub used_capacity: f64,
}

/// Bunch 需求满足结果 / Bunch demand-satisfaction result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareBunchDemandSatisfaction {
    pub item_key: Option<String>,
    pub is_satisfied: bool,
    pub assigned_ratio: f64,
    pub shortfall: f64,
}

/// Bunch 数量目标项 / Bunch amount-objective term.
#[derive(Clone, Debug, PartialEq)]
pub struct BareBunchAmountTerm {
    pub bunch_key: String,
    pub weight: f64,
    pub variable_name: String,
}

/// Bunch 质量目标项 / Bunch quality-objective term.
#[derive(Clone, Debug, PartialEq)]
pub struct BareBunchQualityTerm {
    pub bunch_key: String,
    pub weight: f64,
    pub quality_score: f64,
    pub variable_name: String,
}

fn first_unique_keys(keys: impl IntoIterator<Item = BareBunchKey>) -> Vec<Option<String>> {
    let mut seen = HashSet::new();
    keys.into_iter()
        .map(|key| key.as_python_value())
        .filter(|key| seen.insert(key.clone()))
        .collect()
}

/// 返回首条匹配分配的原输入索引 / Return the original input index of the first matching assignment.
pub fn assignment_index(
    keys: &[(BareBunchKey, BareBunchKey)],
    item_key: Option<&str>,
    bunch_key: Option<&str>,
) -> Option<usize> {
    keys.iter()
        .position(|(item, bunch)| item.matches_query(item_key) && bunch.matches_query(bunch_key))
}

/// 返回指定物料项的分配索引，保持输入顺序。
/// Return assignment indices for one item key, preserving input order.
pub fn assignment_indices_for_item(
    keys: &[(BareBunchKey, BareBunchKey)],
    item_key: Option<&str>,
) -> Vec<usize> {
    keys.iter()
        .enumerate()
        .filter_map(|(index, (item, _))| item.matches_query(item_key).then_some(index))
        .collect()
}

/// 返回首个匹配容量键的原输入索引 / Return the original input index of the first matching capacity key.
pub fn capacity_key_index(keys: &[BareBunchKey], query: Option<&str>) -> Option<usize> {
    keys.iter().position(|key| key.matches_query(query))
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

/// 按首次出现顺序返回束键 / Return bunch keys in first-seen order.
pub fn bunch_keys(assignments: &[BareBunchAssignment]) -> Vec<Option<String>> {
    first_unique_keys(
        assignments
            .iter()
            .map(|assignment| assignment.bunch_key.clone()),
    )
}

/// 使用 Python 3.13 补偿求和计算束需求 / Compute bunch demand with Python 3.13 compensated summation.
pub fn total_demand_for_bunch(assignments: &[BareBunchAssignment], bunch_key: Option<&str>) -> f64 {
    compensated_float_sum(
        assignments
            .iter()
            .filter(|assignment| match (&assignment.bunch_key, bunch_key) {
                (BareBunchKey::Value(value), Some(query)) => value == query,
                (BareBunchKey::Missing | BareBunchKey::Null, None) => true,
                _ => false,
            })
            .map(|assignment| assignment.demand),
    )
}

/// 构建束容量约束 / Build bunch-capacity constraints.
pub fn capacity_constraints(
    capacities: &[BareBunchCapacity],
    assignments: &[BareBunchAssignment],
) -> Vec<BareBunchCapacityConstraint> {
    let mut totals: HashMap<BareBunchKey, f64> = HashMap::new();
    for assignment in assignments {
        if matches!(
            assignment.bunch_key,
            BareBunchKey::Missing | BareBunchKey::Null
        ) {
            continue;
        }
        *totals.entry(assignment.bunch_key.clone()).or_insert(0.0) += assignment.demand;
    }

    capacities
        .iter()
        .map(|capacity| {
            let snapshot = capacity
                .bunch_key
                .as_ref()
                .map_or(BareBunchKey::Null, |value| {
                    BareBunchKey::Value(value.clone())
                });
            BareBunchCapacityConstraint {
                bunch_key: capacity.bunch_key.clone(),
                time_window_start: capacity.time_window_start,
                time_window_end: capacity.time_window_end,
                max_capacity: capacity.max_capacity,
                used_capacity: totals.get(&snapshot).copied().unwrap_or(0.0),
            }
        })
        .collect()
}

/// 返回超容记录索引 / Return indices of over-capacity records.
pub fn over_capacity_indices(capacities: &[BareBunchCapacityConstraint]) -> Vec<usize> {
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

    /// 查找首个束容量记录 / Find the first bunch capacity record.
    fn capacity(&self, bunch_key: &str) -> Result<Option<Self::Object>, Self::Error>;

    /// 读取剩余容量字段 / Read the remaining-capacity field.
    fn remaining(&self, capacity: &Self::Object) -> Result<Self::Object, Self::Error>;

    /// 将字段转换为浮点值 / Convert the field to a float.
    fn float(&self, value: &Self::Object) -> Result<f64, Self::Error>;
}

/// 按宿主协议读取聚合剩余容量 / Read aggregation remaining capacity through host protocols.
pub fn aggregation_remaining_capacity<B: RemainingCapacityBackend>(
    backend: &B,
    bunch_key: &str,
    missing: f64,
) -> Result<f64, B::Error> {
    let Some(capacity) = backend.capacity(bunch_key)? else {
        return Ok(missing);
    };
    let remaining = backend.remaining(&capacity)?;
    backend.float(&remaining)
}

/// 构建束需求满足约束 / Build bunch demand-satisfaction constraints.
pub fn demand_constraints(
    assignments: &[BareBunchAssignment],
    item_keys: &[Option<String>],
    required_ratio: f64,
) -> Vec<BareBunchDemandSatisfaction> {
    let mut totals: HashMap<BareBunchKey, f64> = HashMap::new();
    for assignment in assignments {
        let key = match &assignment.item_key {
            BareBunchKey::Missing => BareBunchKey::Value(String::new()),
            key => key.clone(),
        };
        *totals.entry(key).or_insert(0.0) += assignment.assignment_ratio;
    }

    item_keys
        .iter()
        .map(|key| {
            let snapshot = key.as_ref().map_or(BareBunchKey::Null, |value| {
                BareBunchKey::Value(value.clone())
            });
            let total_ratio = totals.get(&snapshot).copied().unwrap_or(0.0);
            let shortfall = python_max_two(0.0, required_ratio - total_ratio);
            BareBunchDemandSatisfaction {
                item_key: key.clone(),
                is_satisfied: shortfall <= 1e-9,
                assigned_ratio: total_ratio,
                shortfall,
            }
        })
        .collect()
}

/// 构建束数量目标项 / Build bunch amount-objective terms.
pub fn amount_objective_terms(
    bunch_keys: &[String],
    weights: &[(String, f64)],
    default_weight: f64,
) -> Vec<BareBunchAmountTerm> {
    bunch_keys
        .iter()
        .filter_map(|bunch_key| {
            let weight = map_value(weights, bunch_key, default_weight);
            (weight > 0.0).then(|| BareBunchAmountTerm {
                bunch_key: bunch_key.clone(),
                weight,
                variable_name: format!("amount_{bunch_key}"),
            })
        })
        .collect()
}

/// 构建束质量目标项 / Build bunch quality-objective terms.
pub fn quality_objective_terms(
    bunch_keys: &[String],
    quality_scores: &[(String, f64)],
    weights: &[(String, f64)],
    default_weight: f64,
) -> Vec<BareBunchQualityTerm> {
    bunch_keys
        .iter()
        .filter_map(|bunch_key| {
            let weight = map_value(weights, bunch_key, default_weight);
            let quality_score = map_value(quality_scores, bunch_key, 0.0);
            (weight > 0.0 && quality_score > 0.0).then(|| BareBunchQualityTerm {
                bunch_key: bunch_key.clone(),
                weight,
                quality_score,
                variable_name: format!("quality_{bunch_key}"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assignment(
        item_key: BareBunchKey,
        bunch_key: BareBunchKey,
        demand: f64,
        assignment_ratio: f64,
    ) -> BareBunchAssignment {
        BareBunchAssignment {
            item_key,
            bunch_key,
            demand,
            assignment_ratio,
        }
    }

    #[test]
    fn bunch_keys_preserve_missing_empty_and_none_distinction() {
        let assignments = vec![
            assignment(BareBunchKey::Missing, BareBunchKey::Missing, 0.0, 0.0),
            assignment(BareBunchKey::Null, BareBunchKey::Null, 0.0, 0.0),
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b".into()),
                0.0,
                0.0,
            ),
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value(String::new()),
                0.0,
                0.0,
            ),
            assignment(BareBunchKey::Missing, BareBunchKey::Missing, 0.0, 0.0),
        ];
        assert_eq!(
            bunch_keys(&assignments),
            vec![Some(String::new()), None, Some("b".into())]
        );
    }

    #[test]
    fn lookup_indices_preserve_none_duplicates_and_input_order() {
        let keys = vec![
            (
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b1".into()),
            ),
            (BareBunchKey::Missing, BareBunchKey::Null),
            (
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b1".into()),
            ),
            (BareBunchKey::Null, BareBunchKey::Missing),
        ];

        assert_eq!(assignment_index(&keys, Some("i"), Some("b1")), Some(0));
        assert_eq!(assignment_indices_for_item(&keys, Some("i")), vec![0, 2]);
        assert_eq!(assignment_index(&keys, None, None), Some(1));
        assert_eq!(assignment_indices_for_item(&keys, None), vec![1, 3]);
        assert_eq!(
            capacity_key_index(
                &keys
                    .iter()
                    .map(|(item, _)| item.clone())
                    .collect::<Vec<_>>(),
                Some("i"),
            ),
            Some(0)
        );
        assert_eq!(assignment_index(&[], None, None), None);
    }

    #[test]
    fn capacity_uses_sequential_demand_accumulation() {
        let assignments = vec![
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b".into()),
                1e16,
                0.0,
            ),
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b".into()),
                1.0,
                0.0,
            ),
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b".into()),
                -1e16,
                0.0,
            ),
        ];
        let capacities = vec![BareBunchCapacity {
            bunch_key: Some("b".into()),
            time_window_start: 0.0,
            time_window_end: 1.0,
            max_capacity: 1.0,
        }];
        let constraints = capacity_constraints(&capacities, &assignments);
        assert_eq!(constraints[0].used_capacity, 0.0);
        assert!(over_capacity_indices(&constraints).is_empty());
    }

    #[test]
    fn capacity_constraints_skip_null_bunch_keys() {
        let assignments = vec![
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Null,
                100.0,
                0.0,
            ),
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Missing,
                100.0,
                0.0,
            ),
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b".into()),
                2.0,
                0.0,
            ),
        ];
        let capacities = vec![BareBunchCapacity {
            bunch_key: Some("b".into()),
            time_window_start: 0.0,
            time_window_end: 1.0,
            max_capacity: 1.0,
        }];
        let constraints = capacity_constraints(&capacities, &assignments);
        assert_eq!(constraints[0].used_capacity, 2.0);
        assert_eq!(over_capacity_indices(&constraints), vec![0]);
    }

    #[test]
    fn demand_uses_sequential_ratio_accumulation() {
        let assignments = vec![
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b".into()),
                0.0,
                1e16,
            ),
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b".into()),
                0.0,
                1.0,
            ),
            assignment(
                BareBunchKey::Value("i".into()),
                BareBunchKey::Value("b".into()),
                0.0,
                -1e16,
            ),
        ];
        let constraints = demand_constraints(&assignments, &[Some("i".into())], 2.0);
        assert_eq!(constraints[0].assigned_ratio, 0.0);
        assert_eq!(constraints[0].shortfall, 2.0);
    }

    #[test]
    fn demand_missing_key_matches_published_empty_string() {
        let assignments = vec![
            assignment(
                BareBunchKey::Missing,
                BareBunchKey::Value("b".into()),
                0.0,
                0.4,
            ),
            assignment(
                BareBunchKey::Value(String::new()),
                BareBunchKey::Value("b".into()),
                0.0,
                0.6,
            ),
        ];
        let constraints = demand_constraints(&assignments, &[Some(String::new())], 1.0);
        assert_eq!(constraints[0].assigned_ratio, 1.0);
        assert!(constraints[0].is_satisfied);
    }

    #[test]
    fn objective_terms_preserve_order_and_positive_filter() {
        let amounts =
            amount_objective_terms(&["b1".into(), "b2".into()], &[("b1".into(), 0.0)], 1.0);
        assert_eq!(amounts.len(), 1);
        assert_eq!(amounts[0].bunch_key, "b2");

        let quality =
            quality_objective_terms(&["b1".into(), "b2".into()], &[("b1".into(), 2.0)], &[], 1.0);
        assert_eq!(quality.len(), 1);
        assert_eq!(quality[0].bunch_key, "b1");
    }
}
