//! 节点路径兼容的 Dijkstra 内核 / Node-path-compatible Dijkstra kernel.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

use super::{NetworkArcId, NetworkNodeId};
use crate::error::{NetworkSchedulingError, Result};

/// 供节点 Dijkstra 使用的标量有向弧 / Scalar directed arc for node Dijkstra.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeDijkstraArc {
    /// 稳定弧身份，仅用于对输入建模 / Stable arc identity used only to model the input.
    pub id: NetworkArcId,
    /// 起点 / Origin.
    pub from: NetworkNodeId,
    /// 终点 / Destination.
    pub to: NetworkNodeId,
    /// 有限或 IEEE-754 特殊标量成本 / Finite or IEEE-754 special scalar cost.
    pub cost: f64,
}

impl NodeDijkstraArc {
    /// 创建标量有向弧 / Create a scalar directed arc.
    pub fn new(
        id: impl Into<NetworkArcId>,
        from: impl Into<NetworkNodeId>,
        to: impl Into<NetworkNodeId>,
        cost: f64,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            cost,
        }
    }
}

/// 兼容现有 Python 服务的节点路径结果 /
/// Node-path outcome compatible with the existing Python service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeDijkstraResult {
    /// 有序节点路径，包含源和汇 / Ordered node path including source and sink.
    Found {
        /// 从源到汇的节点身份 / Node identities from source to sink.
        nodes: Vec<NetworkNodeId>,
    },
    /// 源节点不存在 / Source node does not exist.
    SourceNotFound,
    /// 汇节点不存在 / Sink node does not exist.
    SinkNotFound,
    /// 源汇均存在但不可达 / Source and sink exist but sink is unreachable.
    Unreachable,
}

#[derive(Debug, Clone)]
struct HeapEntry {
    cost: f64,
    node: usize,
    tie_key: String,
}

impl PartialEq for HeapEntry {
    fn eq(&self, other: &Self) -> bool {
        self.cost == other.cost && self.node == other.node && self.tie_key == other.tie_key
    }
}

impl Eq for HeapEntry {}

impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // `BinaryHeap` 是最大堆；反向成本得到 Python 的最小成本顺序。 / `BinaryHeap` is a max-heap; reverse cost for Python's minimum-cost order.
        other
            .cost
            .partial_cmp(&self.cost)
            .unwrap_or(Ordering::Equal)
            .then_with(|| other.tie_key.cmp(&self.tie_key))
            .then_with(|| other.node.cmp(&self.node))
    }
}

/// 在输入顺序上执行历史 Dijkstra 语义 / Execute historical Dijkstra semantics over input order.
///
/// 该入口显式保留原服务的以下行为：重复节点键折叠、按弧输入顺序扫描、
/// 严格 `new_cost < distance` 更新、首次出堆即定稿、接受负权且不做负环检测，
/// 以及 `NaN` / 无穷遵循 IEEE-754 比较。未知起点弧不会进入访问域；若可达弧
/// 指向声明节点之外的终点，则返回结构错误。
/// This entry preserves duplicate-node collapse, arc input order, strict
/// `new_cost < distance` updates, finalization on the first pop, accepted
/// negative weights without cycle detection, and IEEE-754 comparisons.
/// Arcs from unknown origins remain unreachable; a traversed arc to an
/// undeclared destination returns a structure error.
pub fn node_dijkstra(
    nodes: &[NetworkNodeId],
    arcs: &[NodeDijkstraArc],
    source: &NetworkNodeId,
    sink: &NetworkNodeId,
) -> Result<NodeDijkstraResult> {
    let node_set: HashSet<_> = nodes.iter().cloned().collect();
    if !node_set.contains(source) {
        return Ok(NodeDijkstraResult::SourceNotFound);
    }
    if !node_set.contains(sink) {
        return Ok(NodeDijkstraResult::SinkNotFound);
    }

    // 保留首次出现的稳定节点顺序；其余顺序只用于队列平局比较。 / Keep first-seen stable node order; remaining order only serves queue ties.
    let mut seen = HashSet::with_capacity(node_set.len());
    let unique_nodes: Vec<_> = nodes
        .iter()
        .filter(|node| seen.insert((*node).clone()))
        .cloned()
        .collect();
    let indices: HashMap<_, _> = unique_nodes
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, node)| (node, index))
        .collect();
    let start = indices[source];
    let target = indices[sink];

    let mut adjacency = vec![Vec::new(); unique_nodes.len()];
    for arc in arcs {
        if let Some(&origin) = indices.get(&arc.from) {
            adjacency[origin].push(arc);
        }
    }

    let mut visited = vec![false; unique_nodes.len()];
    // Python 将所有已知节点初始化为正无穷；特殊成本必须与无穷比较，不能因
    // “尚未赋值”而直接写入。 / Python initializes every known node to positive
    // infinity; special costs must compare against infinity instead of writing
    // directly into an unassigned slot.
    let mut distances = vec![f64::INFINITY; unique_nodes.len()];
    let mut predecessors = vec![None; unique_nodes.len()];
    distances[start] = 0.0;
    let mut queue = BinaryHeap::from([HeapEntry {
        cost: 0.0,
        node: start,
        tie_key: unique_nodes[start].as_str().to_owned(),
    }]);

    while let Some(HeapEntry {
        cost: current_cost,
        node: current,
        ..
    }) = queue.pop()
    {
        if visited[current] {
            continue;
        }
        visited[current] = true;
        if current == target {
            break;
        }

        for arc in &adjacency[current] {
            let Some(&neighbor) = indices.get(&arc.to) else {
                return Err(NetworkSchedulingError::structure(format!(
                    "可达弧的终点不存在：{} / A traversed arc destination is missing: {}",
                    arc.to, arc.to
                )));
            };
            if visited[neighbor] {
                continue;
            }
            let new_cost = current_cost + arc.cost;
            if new_cost < distances[neighbor] {
                distances[neighbor] = new_cost;
                predecessors[neighbor] = Some(current);
                queue.push(HeapEntry {
                    cost: new_cost,
                    node: neighbor,
                    tie_key: unique_nodes[neighbor].as_str().to_owned(),
                });
            }
        }
    }

    if distances[target] == f64::INFINITY {
        return Ok(NodeDijkstraResult::Unreachable);
    }

    let mut path = vec![target];
    let mut current = target;
    while current != start {
        let Some(predecessor) = predecessors[current] else {
            return Err(NetworkSchedulingError::contract(
                "可达终点缺少路径前驱 / Reachable target lacks a path predecessor",
            ));
        };
        path.push(predecessor);
        current = predecessor;
        if path.len() > unique_nodes.len() {
            return Err(NetworkSchedulingError::contract(
                "路径前驱形成环 / Path predecessors form a cycle",
            ));
        }
    }
    path.reverse();
    Ok(NodeDijkstraResult::Found {
        nodes: path
            .into_iter()
            .map(|index| unique_nodes[index].clone())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(value: &str) -> NetworkNodeId {
        value.into()
    }

    fn arc(id: &str, from: &str, to: &str, cost: f64) -> NodeDijkstraArc {
        NodeDijkstraArc::new(id, from, to, cost)
    }

    #[test]
    fn finds_triangle_path_in_input_order() {
        let nodes = [node("A"), node("B"), node("C")];
        let arcs = [
            arc("ab", "A", "B", 1.0),
            arc("bc", "B", "C", 2.0),
            arc("ac", "A", "C", 5.0),
        ];
        assert_eq!(
            node_dijkstra(&nodes, &arcs, &node("A"), &node("C")).unwrap(),
            NodeDijkstraResult::Found {
                nodes: vec![node("A"), node("B"), node("C")],
            }
        );
    }

    #[test]
    fn preserves_source_sink_validation_precedence_and_identity() {
        let nodes = [node("A"), node("B")];
        assert_eq!(
            node_dijkstra(&nodes, &[], &node("X"), &node("Y")).unwrap(),
            NodeDijkstraResult::SourceNotFound
        );
        assert_eq!(
            node_dijkstra(&nodes, &[], &node("A"), &node("Y")).unwrap(),
            NodeDijkstraResult::SinkNotFound
        );
        assert_eq!(
            node_dijkstra(
                &[node("A"), node("A")],
                &[arc("bad", "A", "missing", 1.0)],
                &node("A"),
                &node("A"),
            )
            .unwrap(),
            NodeDijkstraResult::Found {
                nodes: vec![node("A")],
            }
        );
    }

    #[test]
    fn reports_unreachable_and_ignores_arcs_from_unknown_nodes() {
        let nodes = [node("A"), node("B"), node("C")];
        let arcs = [
            arc("ab", "A", "B", 1.0),
            arc("outside", "unknown", "C", -100.0),
        ];
        assert_eq!(
            node_dijkstra(&nodes, &arcs, &node("A"), &node("C")).unwrap(),
            NodeDijkstraResult::Unreachable
        );
    }

    #[test]
    fn preserves_historical_negative_weight_dijkstra_order() {
        let nodes = [node("A"), node("B"), node("C"), node("D")];
        let arcs = [
            arc("ab", "A", "B", -2.0),
            arc("ac", "A", "C", 1.0),
            arc("cb", "C", "B", -5.0),
            arc("bd", "B", "D", 10.0),
        ];
        // B 在 C 改进它之前已经首次出堆；历史实现因此不会重开 B。 / B is finalized before C improves it; the historical implementation does not reopen B.
        assert_eq!(
            node_dijkstra(&nodes, &arcs, &node("A"), &node("D")).unwrap(),
            NodeDijkstraResult::Found {
                nodes: vec![node("A"), node("B"), node("D")],
            }
        );
    }

    #[test]
    fn accepts_parallel_negative_and_zero_weight_arcs() {
        let nodes = [node("A"), node("B"), node("D")];
        let arcs = [
            arc("slow", "A", "B", 5.0),
            arc("fast", "A", "B", -1.0),
            arc("zero", "B", "D", 0.0),
        ];
        assert_eq!(
            node_dijkstra(&nodes, &arcs, &node("A"), &node("D")).unwrap(),
            NodeDijkstraResult::Found {
                nodes: vec![node("A"), node("B"), node("D")],
            }
        );
    }

    #[test]
    fn preserves_nan_and_infinity_comparisons_and_negative_infinity_path() {
        let nodes = [node("A"), node("B"), node("D")];
        for unhelpful in [f64::NAN, f64::INFINITY] {
            let arcs = [
                arc("unhelpful", "A", "B", unhelpful),
                arc("direct", "A", "D", 5.0),
            ];
            assert_eq!(
                node_dijkstra(&nodes, &arcs, &node("A"), &node("D")).unwrap(),
                NodeDijkstraResult::Found {
                    nodes: vec![node("A"), node("D")],
                }
            );
            assert_eq!(
                node_dijkstra(
                    &nodes,
                    &[arc("unhelpful", "A", "B", unhelpful)],
                    &node("A"),
                    &node("B")
                )
                .unwrap(),
                NodeDijkstraResult::Unreachable
            );
        }
        assert_eq!(
            node_dijkstra(
                &[node("A"), node("D")],
                &[arc("negative", "A", "D", f64::NEG_INFINITY)],
                &node("A"),
                &node("D"),
            )
            .unwrap(),
            NodeDijkstraResult::Found {
                nodes: vec![node("A"), node("D")],
            }
        );
    }

    #[test]
    fn traversed_arc_to_unknown_destination_is_a_structured_structure_error() {
        let error = node_dijkstra(
            &[node("A"), node("D")],
            &[arc("bad", "A", "ghost", f64::NAN)],
            &node("A"),
            &node("D"),
        )
        .unwrap_err();
        assert!(matches!(&error, NetworkSchedulingError::Structure { .. }));
        assert!(error.to_string().contains("ghost"));
    }
}
