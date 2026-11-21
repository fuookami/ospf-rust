//! 节点贪心流兼容内核 / Node-greedy-flow compatibility kernel.

use std::collections::HashMap;

use num_bigint::BigInt;

use super::{NetworkArcId, NetworkNodeId, NodeDijkstraArc, NodeDijkstraResult, node_dijkstra};
use crate::NetworkSchedulingError;

/// 带残余容量和代价的标量有向边 / Scalar directed edge with residual capacity and cost.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeFlowOptimizerEdge {
    /// 稳定边身份 / Stable edge identity.
    pub id: NetworkArcId,
    /// 起点 / Origin.
    pub from: NetworkNodeId,
    /// 终点 / Destination.
    pub to: NetworkNodeId,
    /// 初始容量 / Initial capacity.
    pub capacity: f64,
    /// 标量代价 / Scalar cost.
    pub cost: f64,
}

impl NodeFlowOptimizerEdge {
    /// 创建标量流边 / Create a scalar flow edge.
    pub fn new(
        id: impl Into<NetworkArcId>,
        from: impl Into<NetworkNodeId>,
        to: impl Into<NetworkNodeId>,
        capacity: f64,
        cost: f64,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            capacity,
            cost,
        }
    }

    fn effective_cost(&self, flow: f64) -> f64 {
        effective_cost(self.capacity, self.cost, flow)
    }
}

pub(super) fn effective_cost(capacity: f64, cost: f64, flow: f64) -> f64 {
    if capacity <= 0.0 || flow <= capacity {
        return cost;
    }
    let overflow_ratio = flow / capacity;
    cost * overflow_ratio
}

/// 任意精度优先级的流量需求 / Flow demand with arbitrary-precision priority.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeFlowOptimizerDemand {
    /// 稳定需求身份 / Stable demand identity.
    pub id: String,
    /// 起点 / Origin.
    pub source: NetworkNodeId,
    /// 终点 / Destination.
    pub sink: NetworkNodeId,
    /// 需求量 / Demand amount.
    pub amount: f64,
    /// 任意精度优先级；数值越大越先处理 / Arbitrary-precision priority; larger values run first.
    pub priority: BigInt,
}

impl NodeFlowOptimizerDemand {
    /// 创建流量需求 / Create a flow demand.
    pub fn new(
        id: impl Into<String>,
        source: impl Into<NetworkNodeId>,
        sink: impl Into<NetworkNodeId>,
        amount: f64,
        priority: BigInt,
    ) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            sink: sink.into(),
            amount,
            priority,
        }
    }
}

/// 发布的单条流快照 / Published single-flow snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeFlowAllocation {
    /// 流身份 / Flow identity.
    pub flow_key: String,
    /// 历史实现选择的边身份 / Edge identity selected by the historical implementation.
    pub edge_key: NetworkArcId,
    /// 推送量 / Pushed amount.
    pub amount: f64,
    /// 顺序累加的路径代价 / Path cost accumulated in sequence.
    pub cost: f64,
}

/// 兼容型贪心流失败 / Compatibility greedy-flow failure.
#[derive(Debug, thiserror::Error)]
pub enum NodeFlowOptimizerError {
    /// 源节点不存在 / Source node does not exist.
    #[error("源节点不存在：{source_key} / Source node not found: {source_key}")]
    SourceNotFound {
        /// 缺失源节点 / Missing source node.
        source_key: NetworkNodeId,
    },
    /// 汇节点不存在 / Sink node does not exist.
    #[error("汇节点不存在：{sink_key} / Sink node not found: {sink_key}")]
    SinkNotFound {
        /// 缺失汇节点 / Missing sink node.
        sink_key: NetworkNodeId,
    },
    /// 源汇存在但不可达 / Source and sink exist but are unreachable.
    #[error("从 {source_key} 到 {sink_key} 无可达路径 / No path from {source_key} to {sink_key}")]
    Unreachable {
        /// 起点 / Origin.
        source_key: NetworkNodeId,
        /// 终点 / Destination.
        sink_key: NetworkNodeId,
    },
    /// 最短路中的端点没有对应原始边 / A shortest-path endpoint has no corresponding raw edge.
    #[error("路径边不存在：{from} -> {to} / Path edge not found: {from} -> {to}")]
    PathEdgeNotFound {
        /// 起点 / Origin.
        from: NetworkNodeId,
        /// 终点 / Destination.
        to: NetworkNodeId,
    },
    /// 路径不能继续推送 / The path cannot push more flow.
    #[error(
        "需求 {demand_key} 的路径容量不足 / Insufficient path capacity for demand {demand_key}"
    )]
    InsufficientCapacity {
        /// 需求身份 / Demand identity.
        demand_key: String,
    },
    /// 正需求无法形成非空路径 / Positive demand cannot form a nonempty path.
    #[error("需求 {demand_key} 的源汇相同 / Demand {demand_key} has identical source and sink")]
    DegeneratePath {
        /// 需求身份 / Demand identity.
        demand_key: String,
    },
    /// 依赖的节点内核失败 / The underlying node kernel failed.
    #[error(transparent)]
    Network(#[from] NetworkSchedulingError),
}

/// 以历史 Python 服务的排序、残余容量和边恢复规则执行贪心流 /
/// Execute greedy flow with the historical Python service's ordering,
/// residual-capacity, and edge-recovery rules.
///
/// 需求按优先级降序稳定排序；零、负值和 `NaN` 需求量不产生流。残余容量键保持
/// 首次出现顺序，但重复键的值和 active 边取自最后一条原始边。路径恢复仍从原始
/// 出边选择第一条端点匹配的边，以保持历史输出的边身份、容量和代价。
/// Demands use a stable descending-priority order; zero, negative, and `NaN`
/// amounts produce no flow. Residual keys retain first-seen order, while a
/// duplicate key takes its value and active edge from the final raw edge.
/// Path recovery still selects the first endpoint match from the raw out-edges
/// so historical edge identity, capacity, and cost are preserved.
pub fn node_flow_optimizer(
    nodes: &[NetworkNodeId],
    edges: &[NodeFlowOptimizerEdge],
    demands: &[NodeFlowOptimizerDemand],
) -> Result<Vec<NodeFlowAllocation>, NodeFlowOptimizerError> {
    if demands.is_empty() {
        return Ok(Vec::new());
    }

    let mut sorted_demands = demands.iter().collect::<Vec<_>>();
    sorted_demands.sort_by(|left, right| right.priority.cmp(&left.priority));

    let mut residual = Vec::<f64>::new();
    let mut residual_edges = Vec::<usize>::new();
    let mut residual_indices = HashMap::<String, usize>::new();
    for (edge_index, edge) in edges.iter().enumerate() {
        if let Some(&residual_index) = residual_indices.get(edge.id.as_str()) {
            residual[residual_index] = edge.capacity;
            residual_edges[residual_index] = edge_index;
        } else {
            residual_indices.insert(edge.id.as_str().to_owned(), residual.len());
            residual.push(edge.capacity);
            residual_edges.push(edge_index);
        }
    }

    let mut allocations = Vec::new();
    let mut flow_counter = 0usize;
    for demand in sorted_demands {
        let mut remaining = demand.amount;
        while remaining > 0.0 {
            let active_edges = residual
                .iter()
                .zip(&residual_edges)
                .filter(|(capacity, _)| **capacity > 0.0)
                .map(|(_, edge_index)| {
                    let edge = &edges[*edge_index];
                    NodeDijkstraArc::new(
                        edge.id.clone(),
                        edge.from.clone(),
                        edge.to.clone(),
                        edge.cost,
                    )
                })
                .collect::<Vec<_>>();

            let path = match node_dijkstra(nodes, &active_edges, &demand.source, &demand.sink)
                .map_err(NodeFlowOptimizerError::Network)?
            {
                NodeDijkstraResult::Found { nodes } => nodes,
                NodeDijkstraResult::SourceNotFound => {
                    return Err(NodeFlowOptimizerError::SourceNotFound {
                        source_key: demand.source.clone(),
                    });
                }
                NodeDijkstraResult::SinkNotFound => {
                    return Err(NodeFlowOptimizerError::SinkNotFound {
                        sink_key: demand.sink.clone(),
                    });
                }
                NodeDijkstraResult::Unreachable => {
                    return Err(NodeFlowOptimizerError::Unreachable {
                        source_key: demand.source.clone(),
                        sink_key: demand.sink.clone(),
                    });
                }
            };

            if path.len() < 2 {
                return Err(NodeFlowOptimizerError::DegeneratePath {
                    demand_key: demand.id.clone(),
                });
            }

            let mut bottleneck = remaining;
            let mut path_edges = Vec::with_capacity(path.len() - 1);
            for endpoints in path.windows(2) {
                let Some(edge) = edges
                    .iter()
                    .find(|edge| edge.from == endpoints[0] && edge.to == endpoints[1])
                else {
                    return Err(NodeFlowOptimizerError::PathEdgeNotFound {
                        from: endpoints[0].clone(),
                        to: endpoints[1].clone(),
                    });
                };
                let capacity = residual_indices
                    .get(edge.id.as_str())
                    .map_or(0.0, |index| residual[*index]);
                bottleneck = python_min(bottleneck, capacity);
                path_edges.push(edge);
            }

            if bottleneck <= 0.0 {
                return Err(NodeFlowOptimizerError::InsufficientCapacity {
                    demand_key: demand.id.clone(),
                });
            }

            let push_amount = python_min(bottleneck, remaining);
            let path_cost = compensated_float_sum(
                path_edges
                    .iter()
                    .map(|edge| edge.effective_cost(push_amount)),
            );

            flow_counter = flow_counter.checked_add(1).ok_or_else(|| {
                NodeFlowOptimizerError::Network(NetworkSchedulingError::contract(
                    "流计数器溢出 / Flow counter overflow",
                ))
            })?;
            let first_edge = path_edges[0];
            allocations.push(NodeFlowAllocation {
                flow_key: format!("{}_f{flow_counter}", demand.id),
                edge_key: first_edge.id.clone(),
                amount: push_amount,
                cost: path_cost,
            });

            for edge in path_edges {
                let Some(&residual_index) = residual_indices.get(edge.id.as_str()) else {
                    continue;
                };
                residual[residual_index] = python_max_zero(residual[residual_index] - push_amount);
            }
            remaining -= push_amount;
        }
    }

    Ok(allocations)
}

// Python 的二元 min(a, b) 在 b < a 时选择 b，否则保留 a；该顺序决定 NaN 结果。
// Python's two-argument min(a, b) selects b when b < a and otherwise keeps a; this order governs NaN.
fn python_min(first: f64, second: f64) -> f64 {
    if second < first { second } else { first }
}

/// Preserve the compensated floating-point `sum()` semantics of CPython 3.13+.
fn compensated_float_sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut high = 0.0_f64;
    let mut low = 0.0_f64;
    for value in values {
        let next = high + value;
        let delta = if high.abs() >= value.abs() {
            (high - next) + value
        } else {
            (value - next) + high
        };
        low += delta;
        high = next;
    }
    if low != 0.0 && low.is_finite() {
        high + low
    } else {
        high
    }
}

// Python 的 max(0.0, value) 仅在 value > 0.0 时选择 value，并保留正零。
// Python's max(0.0, value) selects value only when value > 0.0 and preserves positive zero.
pub(super) fn python_max_zero(value: f64) -> f64 {
    if value > 0.0 { value } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(value: &str) -> NetworkNodeId {
        value.into()
    }

    fn edge(id: &str, from: &str, to: &str, capacity: f64, cost: f64) -> NodeFlowOptimizerEdge {
        NodeFlowOptimizerEdge::new(id, from, to, capacity, cost)
    }

    fn demand(
        id: &str,
        from: &str,
        to: &str,
        amount: f64,
        priority: i64,
    ) -> NodeFlowOptimizerDemand {
        NodeFlowOptimizerDemand::new(id, from, to, amount, BigInt::from(priority))
    }

    #[test]
    fn sorts_by_priority_stably_and_keeps_a_global_flow_counter() {
        let nodes = [node("A"), node("B"), node("C")];
        let edges = [
            edge("ab", "A", "B", 10.0, 1.0),
            edge("bc", "B", "C", 10.0, 2.0),
        ];
        let demands = [
            demand("low", "A", "C", 1.0, 1),
            demand("high-first", "A", "C", 2.0, 10),
            demand("high-second", "A", "C", 1.0, 10),
        ];
        let flows = node_flow_optimizer(&nodes, &edges, &demands).unwrap();
        assert_eq!(
            flows
                .iter()
                .map(|flow| (flow.flow_key.as_str(), flow.amount))
                .collect::<Vec<_>>(),
            vec![
                ("high-first_f1", 2.0),
                ("high-second_f2", 1.0),
                ("low_f3", 1.0),
            ]
        );
        assert_eq!(
            flows.iter().map(|flow| flow.cost).collect::<Vec<_>>(),
            vec![3.0, 3.0, 3.0]
        );
    }

    #[test]
    fn duplicate_keys_use_the_last_active_edge_but_the_first_path_edge() {
        let nodes = [node("A"), node("B"), node("X"), node("Y")];
        let edges = [
            edge("dup", "X", "Y", 100.0, 50.0),
            edge("other", "A", "B", 100.0, 99.0),
            edge("dup", "A", "B", 2.0, 1.0),
        ];
        let demands = [demand("d", "A", "B", 1.0, 0)];
        let flows = node_flow_optimizer(&nodes, &edges, &demands).unwrap();
        assert_eq!(flows.len(), 1);
        assert_eq!(flows[0].edge_key.as_str(), "other");
        assert_eq!(flows[0].amount, 1.0);
        assert_eq!(flows[0].cost, 99.0);
    }

    #[test]
    fn a_duplicate_capacity_can_expose_historical_overflow_cost() {
        let nodes = [node("A"), node("B")];
        let edges = [
            edge("base", "A", "B", 1.0, 2.0),
            edge("base", "A", "B", 10.0, 0.0),
        ];
        let demands = [demand("d", "A", "B", 5.0, 0)];
        let flows = node_flow_optimizer(&nodes, &edges, &demands).unwrap();
        assert_eq!(flows.len(), 1);
        assert_eq!(flows[0].edge_key.as_str(), "base");
        assert_eq!(flows[0].amount, 5.0);
        assert_eq!(flows[0].cost, 10.0);
    }

    #[test]
    fn failure_is_atomic_and_retains_priority_order() {
        let nodes = [node("A"), node("B")];
        let edges = [edge("ab", "A", "B", 2.0, 1.0)];
        let demands = [
            demand("low", "A", "B", 1.0, 1),
            demand("high", "A", "B", 2.0, 10),
        ];
        let error = node_flow_optimizer(&nodes, &edges, &demands).unwrap_err();
        assert!(matches!(
            error,
            NodeFlowOptimizerError::Unreachable {
                source_key,
                sink_key,
            } if source_key == node("A") && sink_key == node("B")
        ));
    }

    #[test]
    fn first_path_edge_lookup_can_report_insufficient_capacity() {
        let nodes = [node("A"), node("B")];
        let edges = [
            edge("spent", "A", "B", 0.0, 0.0),
            edge("available", "A", "B", 1.0, 1.0),
        ];
        let demands = [demand("d", "A", "B", 1.0, 0)];
        assert!(matches!(
            node_flow_optimizer(&nodes, &edges, &demands).unwrap_err(),
            NodeFlowOptimizerError::InsufficientCapacity { demand_key }
                if demand_key == "d"
        ));
    }

    #[test]
    fn skips_nonpositive_and_nan_demands() {
        let nodes = [node("A"), node("B")];
        let edges = [edge("ab", "A", "B", 2.0, 1.0)];
        let demands = [
            demand("zero", "A", "B", 0.0, 4),
            demand("negative", "A", "B", -1.0, 3),
            demand("nan", "A", "B", f64::NAN, 2),
        ];
        assert!(
            node_flow_optimizer(&nodes, &edges, &demands)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn path_cost_uses_cpython_compensated_summation() {
        let nodes = [node("A"), node("B"), node("C"), node("D")];
        let edges = [
            edge("ab", "A", "B", 1.0, 1e16),
            edge("bc", "B", "C", 1.0, 1.0),
            edge("cd", "C", "D", 1.0, -1e16),
        ];
        let demands = [demand("d", "A", "D", 1.0, 0)];

        let flows = node_flow_optimizer(&nodes, &edges, &demands).unwrap();

        assert_eq!(flows.len(), 1);
        assert_eq!(flows[0].cost, 1.0);
    }

    #[test]
    fn preserves_positive_infinity_capacity_and_demand() {
        let nodes = [node("A"), node("B")];
        let edges = [edge("ab", "A", "B", f64::INFINITY, 1.0)];
        let demands = [demand("d", "A", "B", f64::INFINITY, 0)];
        let flows = node_flow_optimizer(&nodes, &edges, &demands).unwrap();
        assert_eq!(flows.len(), 1);
        assert_eq!(flows[0].amount, f64::INFINITY);
        assert_eq!(flows[0].cost, 1.0);
    }

    #[test]
    fn nan_capacity_is_inactive_and_reports_unreachable() {
        let nodes = [node("A"), node("B")];
        let edges = [edge("ab", "A", "B", f64::NAN, 1.0)];
        let demands = [demand("d", "A", "B", 1.0, 0)];
        assert!(matches!(
            node_flow_optimizer(&nodes, &edges, &demands).unwrap_err(),
            NodeFlowOptimizerError::Unreachable {
                source_key,
                sink_key,
            } if source_key == node("A") && sink_key == node("B")
        ));
    }

    #[test]
    fn positive_demand_with_identical_source_and_sink_is_structured() {
        let nodes = [node("A")];
        let demands = [demand("d", "A", "A", 1.0, 0)];
        assert!(matches!(
            node_flow_optimizer(&nodes, &[], &demands).unwrap_err(),
            NodeFlowOptimizerError::DegeneratePath { demand_key }
                if demand_key == "d"
        ));
    }

    #[test]
    fn arbitrary_precision_priorities_keep_the_larger_value_first() {
        let nodes = [node("A"), node("B")];
        let edges = [edge("ab", "A", "B", 2.0, 1.0)];
        let huge = BigInt::from(1) << 200usize;
        let demands = [
            NodeFlowOptimizerDemand::new("larger", "A", "B", 1.0, &huge + 1),
            NodeFlowOptimizerDemand::new("smaller", "A", "B", 1.0, huge),
        ];
        let flows = node_flow_optimizer(&nodes, &edges, &demands).unwrap();
        assert_eq!(flows[0].flow_key, "larger_f1");
        assert_eq!(flows[1].flow_key, "smaller_f2");
    }
}
