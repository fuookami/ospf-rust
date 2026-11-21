//! Produce 低层聚合与约束的裸值内核 / Bare-value kernel for produce aggregation and constraints.
//!
//! Python 公共对象只在边界转换为稳定快照；键去重、求和、窗口重叠、
//! 顺序判定、需求缺口和容量决策均由 Rust 执行。
//! Python public objects become stable snapshots only at the boundary. Rust owns
//! key de-duplication, summation, window overlap, ordering, shortfalls and capacity decisions.

use std::collections::{HashMap, HashSet};

use crate::domain::task_compilation::compensated_float_sum;

/// Produce 容量记录快照 / Produce capacity-record snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareProduceCapacity {
    pub produce_key: String,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub max_capacity: f64,
}

/// Produce 需求记录快照 / Produce demand-record snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareProduceDemand {
    pub produce_key: String,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub demand_amount: f64,
}

/// Produce 分配记录快照 / Produce assignment snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareProduceAssignment {
    pub item_key: Option<String>,
    pub batch_key: Option<String>,
    pub start_time: f64,
    pub end_time: f64,
    pub assignment_amount: f64,
    pub demand: f64,
}

/// Produce 顺序关系快照 / Produce ordering-pair snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareProduceOrderPair {
    pub predecessor_key: String,
    pub successor_key: String,
}

/// 物料项或批次容量约束结果 / Item- or batch-capacity constraint result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareProduceCapacityConstraint {
    pub key: String,
    pub time_window_start: f64,
    pub time_window_end: f64,
    pub max_capacity: f64,
    pub used_capacity: f64,
}

/// 物料项或批次顺序约束结果 / Item- or batch-order constraint result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareProduceOrderConstraint {
    pub predecessor_key: String,
    pub successor_key: String,
    pub is_satisfied: bool,
    pub predecessor_end: f64,
    pub successor_start: f64,
}

/// 物料项或批次需求满足结果 / Item- or batch-demand satisfaction result.
#[derive(Clone, Debug, PartialEq)]
pub struct BareProduceDemandSatisfaction {
    pub key: String,
    pub is_satisfied: bool,
    pub assigned_amount: f64,
    pub shortfall: f64,
}

fn python_max_two(first: f64, second: f64) -> f64 {
    if second > first { second } else { first }
}

fn first_unique_keys(keys: impl IntoIterator<Item = Option<String>>) -> Vec<String> {
    let mut seen = HashSet::new();
    keys.into_iter()
        .flatten()
        .filter(|key| seen.insert(key.clone()))
        .collect()
}

fn matching_key_indices(keys: &[Option<String>], query: Option<&str>) -> Vec<usize> {
    keys.iter()
        .enumerate()
        .filter_map(|(index, key)| (key.as_deref() == query).then_some(index))
        .collect()
}

/// 返回指定物料项的分配索引，保持输入顺序。
/// Return assignment indices for one item key, preserving input order.
pub fn assignment_indices_for_item_keys(
    keys: &[Option<String>],
    item_key: Option<&str>,
) -> Vec<usize> {
    matching_key_indices(keys, item_key)
}

/// 返回指定批次的分配索引，保持输入顺序。
/// Return assignment indices for one batch key, preserving input order.
pub fn assignment_indices_for_batch_keys(
    keys: &[Option<String>],
    batch_key: Option<&str>,
) -> Vec<usize> {
    matching_key_indices(keys, batch_key)
}

/// 按首次出现顺序返回非 `None` 物料项键 / Return non-`None` item keys in first-seen order.
pub fn item_keys(assignments: &[BareProduceAssignment]) -> Vec<String> {
    first_unique_keys(
        assignments
            .iter()
            .map(|assignment| assignment.item_key.clone()),
    )
}

/// 按首次出现顺序返回非 `None` 批次键 / Return non-`None` batch keys in first-seen order.
pub fn batch_keys(assignments: &[BareProduceAssignment]) -> Vec<String> {
    first_unique_keys(
        assignments
            .iter()
            .map(|assignment| assignment.batch_key.clone()),
    )
}

/// 按注册顺序累加指定批次需求 / Sum one batch's demand in registration order.
///
/// Python 旧实现的 `total_demand_for_batch` 使用普通 `+=`，而不是内置 `sum()`。
/// The legacy Python `total_demand_for_batch` used ordinary `+=`, not built-in `sum()`.
pub fn total_demand_for_batch(assignments: &[BareProduceAssignment], batch_key: &str) -> f64 {
    let mut total = 0.0;
    for assignment in assignments {
        if assignment.batch_key.as_deref() == Some(batch_key) {
            total += assignment.demand;
        }
    }
    total
}

/// 返回与容量窗口重叠的需求索引 / Return indices of demands overlapping a capacity window.
pub fn overlapping_demand_indices(
    capacity: &BareProduceCapacity,
    demands: &[BareProduceDemand],
) -> Vec<usize> {
    demands
        .iter()
        .enumerate()
        .filter_map(|(index, demand)| {
            (demand.produce_key == capacity.produce_key
                && demand.time_window_start < capacity.time_window_end
                && demand.time_window_end > capacity.time_window_start)
                .then_some(index)
        })
        .collect()
}

/// 构建物料项生产容量约束 / Build item-level produce-capacity constraints.
pub fn capacity_constraints(
    capacities: &[BareProduceCapacity],
    demands: &[BareProduceDemand],
) -> Vec<BareProduceCapacityConstraint> {
    capacities
        .iter()
        .map(|capacity| {
            let used_capacity = compensated_float_sum(
                demands
                    .iter()
                    .filter(|demand| {
                        demand.produce_key == capacity.produce_key
                            && demand.time_window_start < capacity.time_window_end
                            && demand.time_window_end > capacity.time_window_start
                    })
                    .map(|demand| demand.demand_amount),
            );
            BareProduceCapacityConstraint {
                key: capacity.produce_key.clone(),
                time_window_start: capacity.time_window_start,
                time_window_end: capacity.time_window_end,
                max_capacity: capacity.max_capacity,
                used_capacity,
            }
        })
        .collect()
}

/// 计算剩余容量和超容状态 / Compute remaining capacity and over-capacity state.
pub fn capacity_metrics(max_capacity: f64, used_capacity: f64) -> (f64, bool) {
    (
        python_max_two(0.0, max_capacity - used_capacity),
        used_capacity > max_capacity,
    )
}

/// 构建批次生产容量约束 / Build batch-level produce-capacity constraints.
pub fn batch_capacity_constraints(
    capacities: &[BareProduceCapacity],
    assignments: &[BareProduceAssignment],
) -> Vec<BareProduceCapacityConstraint> {
    let mut totals: HashMap<&str, f64> = HashMap::new();
    for assignment in assignments {
        if let Some(batch_key) = assignment.batch_key.as_deref() {
            *totals.entry(batch_key).or_insert(0.0) += assignment.demand;
        }
    }

    capacities
        .iter()
        .map(|capacity| BareProduceCapacityConstraint {
            key: capacity.produce_key.clone(),
            time_window_start: capacity.time_window_start,
            time_window_end: capacity.time_window_end,
            max_capacity: capacity.max_capacity,
            used_capacity: totals
                .get(capacity.produce_key.as_str())
                .copied()
                .unwrap_or(0.0),
        })
        .collect()
}

fn order_constraints<K>(
    pairs: &[BareProduceOrderPair],
    assignments: &[BareProduceAssignment],
    key: K,
) -> Vec<BareProduceOrderConstraint>
where
    K: Fn(&BareProduceAssignment) -> Option<&str>,
{
    let mut latest_end: HashMap<&str, f64> = HashMap::new();
    let mut earliest_start: HashMap<&str, f64> = HashMap::new();
    for assignment in assignments {
        let Some(key) = key(assignment) else {
            continue;
        };
        if latest_end
            .get(key)
            .is_none_or(|current| assignment.end_time > *current)
        {
            latest_end.insert(key, assignment.end_time);
        }
        if earliest_start
            .get(key)
            .is_none_or(|current| assignment.start_time < *current)
        {
            earliest_start.insert(key, assignment.start_time);
        }
    }

    pairs
        .iter()
        .map(|pair| {
            let predecessor_end = latest_end
                .get(pair.predecessor_key.as_str())
                .copied()
                .unwrap_or(0.0);
            let successor_start = earliest_start
                .get(pair.successor_key.as_str())
                .copied()
                .unwrap_or(f64::INFINITY);
            BareProduceOrderConstraint {
                predecessor_key: pair.predecessor_key.clone(),
                successor_key: pair.successor_key.clone(),
                is_satisfied: predecessor_end <= successor_start + 1e-9,
                predecessor_end,
                successor_start,
            }
        })
        .collect()
}

/// 构建物料项顺序约束 / Build item-level ordering constraints.
pub fn order_constraints_for_items(
    pairs: &[BareProduceOrderPair],
    assignments: &[BareProduceAssignment],
) -> Vec<BareProduceOrderConstraint> {
    order_constraints(pairs, assignments, |assignment| {
        assignment.item_key.as_deref()
    })
}

/// 构建批次顺序约束 / Build batch-level ordering constraints.
pub fn order_constraints_for_batches(
    pairs: &[BareProduceOrderPair],
    assignments: &[BareProduceAssignment],
) -> Vec<BareProduceOrderConstraint> {
    order_constraints(pairs, assignments, |assignment| {
        assignment.batch_key.as_deref()
    })
}

fn demand_constraints<K>(
    assignments: &[BareProduceAssignment],
    required_amount: f64,
    key: K,
    amount: fn(&BareProduceAssignment) -> f64,
) -> Vec<BareProduceDemandSatisfaction>
where
    K: Fn(&BareProduceAssignment) -> Option<&str>,
{
    let keys = first_unique_keys(
        assignments
            .iter()
            .map(|assignment| key(assignment).map(str::to_owned)),
    );
    let mut totals: HashMap<&str, f64> = HashMap::new();
    for assignment in assignments {
        if let Some(key) = key(assignment) {
            *totals.entry(key).or_insert(0.0) += amount(assignment);
        }
    }

    keys.into_iter()
        .map(|key| {
            let total_assigned = totals.get(key.as_str()).copied().unwrap_or(0.0);
            let required = if required_amount > 0.0 {
                required_amount
            } else {
                total_assigned
            };
            let shortfall = python_max_two(0.0, required - total_assigned);
            BareProduceDemandSatisfaction {
                key,
                is_satisfied: shortfall <= 1e-9,
                assigned_amount: total_assigned,
                shortfall,
            }
        })
        .collect()
}

/// 构建物料项需求满足约束 / Build item-level demand-satisfaction constraints.
pub fn demand_constraints_for_items(
    assignments: &[BareProduceAssignment],
    required_amount: f64,
) -> Vec<BareProduceDemandSatisfaction> {
    demand_constraints(
        assignments,
        required_amount,
        |assignment| assignment.item_key.as_deref(),
        |assignment| assignment.assignment_amount,
    )
}

/// 构建批次需求满足约束 / Build batch-level demand-satisfaction constraints.
pub fn demand_constraints_for_batches(
    assignments: &[BareProduceAssignment],
    required_amount: f64,
) -> Vec<BareProduceDemandSatisfaction> {
    demand_constraints(
        assignments,
        required_amount,
        |assignment| assignment.batch_key.as_deref(),
        |assignment| assignment.assignment_amount,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assignment(
        item_key: Option<&str>,
        batch_key: Option<&str>,
        start_time: f64,
        end_time: f64,
        assignment_amount: f64,
        demand: f64,
    ) -> BareProduceAssignment {
        BareProduceAssignment {
            item_key: item_key.map(str::to_owned),
            batch_key: batch_key.map(str::to_owned),
            start_time,
            end_time,
            assignment_amount,
            demand,
        }
    }

    #[test]
    fn keys_preserve_first_seen_order_and_skip_explicit_none() {
        let assignments = vec![
            assignment(Some("i2"), Some("b2"), 0.0, 1.0, 0.0, 0.0),
            assignment(None, None, 0.0, 1.0, 0.0, 0.0),
            assignment(Some("i1"), Some("b1"), 0.0, 1.0, 0.0, 0.0),
            assignment(Some("i2"), Some("b2"), 0.0, 1.0, 0.0, 0.0),
        ];

        assert_eq!(item_keys(&assignments), vec!["i2", "i1"]);
        assert_eq!(batch_keys(&assignments), vec!["b2", "b1"]);
    }

    #[test]
    fn lookup_indices_preserve_none_duplicates_and_input_order() {
        let item_keys = vec![None, Some("i".into()), Some("j".into()), Some("i".into())];
        let batch_keys = vec![Some("b".into()), None, Some("b".into()), Some("c".into())];

        assert_eq!(
            assignment_indices_for_item_keys(&item_keys, Some("i")),
            vec![1, 3]
        );
        assert_eq!(assignment_indices_for_item_keys(&item_keys, None), vec![0]);
        assert_eq!(
            assignment_indices_for_batch_keys(&batch_keys, Some("b")),
            vec![0, 2]
        );
        assert_eq!(
            assignment_indices_for_batch_keys(&batch_keys, None),
            vec![1]
        );
        assert!(assignment_indices_for_item_keys(&[], None).is_empty());
    }

    #[test]
    fn capacity_constraints_use_python_compensated_sum_and_strict_overlap() {
        let capacities = vec![BareProduceCapacity {
            produce_key: "p".into(),
            time_window_start: 5.0,
            time_window_end: 15.0,
            max_capacity: 10.0,
        }];
        let demands = vec![
            BareProduceDemand {
                produce_key: "p".into(),
                time_window_start: 0.0,
                time_window_end: 6.0,
                demand_amount: 1e16,
            },
            BareProduceDemand {
                produce_key: "p".into(),
                time_window_start: 6.0,
                time_window_end: 7.0,
                demand_amount: 1.0,
            },
            BareProduceDemand {
                produce_key: "p".into(),
                time_window_start: 7.0,
                time_window_end: 8.0,
                demand_amount: -1e16,
            },
            BareProduceDemand {
                produce_key: "p".into(),
                time_window_start: 15.0,
                time_window_end: 20.0,
                demand_amount: 99.0,
            },
        ];

        let constraints = capacity_constraints(&capacities, &demands);

        assert_eq!(constraints[0].used_capacity, 1.0);
        assert_eq!(
            overlapping_demand_indices(&capacities[0], &demands),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn capacity_metrics_match_python_two_argument_max_and_strict_comparison() {
        assert_eq!(capacity_metrics(10.0, 3.0), (7.0, false));
        assert_eq!(capacity_metrics(10.0, 12.0), (0.0, true));
        assert_eq!(capacity_metrics(f64::NAN, 1.0), (0.0, false));
        assert_eq!(capacity_metrics(f64::INFINITY, f64::INFINITY), (0.0, false));
    }

    #[test]
    fn batch_totals_keep_legacy_sequential_accumulation() {
        let assignments = vec![
            assignment(None, Some("b"), 0.0, 1.0, 0.0, 1e16),
            assignment(None, Some("b"), 0.0, 1.0, 0.0, 1.0),
            assignment(None, Some("b"), 0.0, 1.0, 0.0, -1e16),
        ];
        let capacities = vec![BareProduceCapacity {
            produce_key: "b".into(),
            time_window_start: 0.0,
            time_window_end: 1.0,
            max_capacity: 10.0,
        }];

        assert_eq!(total_demand_for_batch(&assignments, "b"), 0.0);
        assert_eq!(
            batch_capacity_constraints(&capacities, &assignments)[0].used_capacity,
            0.0
        );
    }

    #[test]
    fn order_constraints_preserve_python_max_min_and_nan_order() {
        let pairs = vec![BareProduceOrderPair {
            predecessor_key: "i1".into(),
            successor_key: "i2".into(),
        }];
        let assignments = vec![
            assignment(Some("i1"), None, 0.0, f64::NAN, 0.0, 0.0),
            assignment(Some("i1"), None, 0.0, 5.0, 0.0, 0.0),
            assignment(Some("i2"), None, f64::NAN, 10.0, 0.0, 0.0),
            assignment(Some("i2"), None, 6.0, 10.0, 0.0, 0.0),
        ];

        let constraints = order_constraints_for_items(&pairs, &assignments);

        assert!(constraints[0].predecessor_end.is_nan());
        assert!(constraints[0].successor_start.is_nan());
        assert!(!constraints[0].is_satisfied);
    }

    #[test]
    fn empty_order_sides_use_zero_and_positive_infinity() {
        let pairs = vec![BareProduceOrderPair {
            predecessor_key: "missing-p".into(),
            successor_key: "missing-s".into(),
        }];

        let constraints = order_constraints_for_items(&pairs, &[]);

        assert_eq!(constraints[0].predecessor_end, 0.0);
        assert_eq!(constraints[0].successor_start, f64::INFINITY);
        assert!(constraints[0].is_satisfied);
    }

    #[test]
    fn demand_constraints_preserve_sequential_totals_shortfall_and_nan_behavior() {
        let assignments = vec![
            assignment(Some("i"), None, 0.0, 1.0, 1e16, 0.0),
            assignment(Some("i"), None, 0.0, 1.0, 1.0, 0.0),
            assignment(Some("i"), None, 0.0, 1.0, -1e16, 0.0),
        ];
        let constraints = demand_constraints_for_items(&assignments, 2.0);
        assert_eq!(constraints[0].assigned_amount, 0.0);
        assert_eq!(constraints[0].shortfall, 2.0);
        assert!(!constraints[0].is_satisfied);

        let nan_required = demand_constraints_for_items(&assignments, f64::NAN);
        assert_eq!(nan_required[0].shortfall, 0.0);
        assert!(nan_required[0].is_satisfied);
    }
}
