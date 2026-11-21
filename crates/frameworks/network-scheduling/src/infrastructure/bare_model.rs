//! Python 兼容的裸值网络模型 / Python-compatible bare network models.
//!
//! 这些类型只承载 Python 公开模型已有的连续值语义，不替代通用图、容量或
//! 多商品流类型。 / These types carry only the continuous-value semantics of the
//! existing Python models; they do not replace the generic graph, capacity, or
//! multi-commodity flow types.

use super::node_flow_optimizer::{effective_cost, python_max_zero};
use super::{NetworkArcId, NetworkNodeId};

/// 连续值网络边快照 / Continuous-value network-edge snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct BareNetworkEdge {
    /// 稳定边身份 / Stable edge identity.
    pub id: NetworkArcId,
    /// 起点 / Origin.
    pub from: NetworkNodeId,
    /// 终点 / Destination.
    pub to: NetworkNodeId,
    /// 容量 / Capacity.
    pub capacity: f64,
    /// 单位流量代价 / Unit-flow cost.
    pub cost: f64,
    /// 边长度 / Edge length.
    pub length: f64,
}

impl BareNetworkEdge {
    /// 创建边快照 / Create an edge snapshot.
    pub fn new(
        id: impl Into<NetworkArcId>,
        from: impl Into<NetworkNodeId>,
        to: impl Into<NetworkNodeId>,
        capacity: f64,
        cost: f64,
        length: f64,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            capacity,
            cost,
            length,
        }
    }

    /// 是否可创建反向边；只有有限容量满足该历史规则 /
    /// Whether a reverse edge is possible; only finite capacities satisfy the historical rule.
    pub fn is_reverse_possible(&self) -> bool {
        bare_edge_is_reverse_possible(self.capacity)
    }

    /// 是否连接指定节点 / Whether this edge is incident to a node.
    pub fn connects(&self, node: &NetworkNodeId) -> bool {
        bare_edge_connects(&self.from, &self.to, node)
    }

    /// 创建保留容量、代价和长度的反向边 / Create a reversed edge retaining capacity, cost, and length.
    pub fn reversed(&self) -> Self {
        Self {
            id: NetworkArcId::from(format!("{}_rev", self.id)),
            from: self.to.clone(),
            to: self.from.clone(),
            capacity: self.capacity,
            cost: self.cost,
            length: self.length,
        }
    }

    /// 计算给定流量下的有效代价 / Compute effective cost at a flow amount.
    pub fn effective_cost(&self, flow: f64) -> f64 {
        bare_edge_effective_cost(self.capacity, self.cost, flow)
    }
}

/// 按容量判断反向边是否可创建 / Whether a reverse edge is possible for a capacity.
pub fn bare_edge_is_reverse_possible(capacity: f64) -> bool {
    capacity < f64::INFINITY
}

/// 判断端点中是否包含指定节点 / Whether either endpoint matches a node.
pub fn bare_edge_connects(from: &NetworkNodeId, to: &NetworkNodeId, node: &NetworkNodeId) -> bool {
    from == node || to == node
}

/// 按历史顺序计算边有效代价 / Compute effective edge cost in the historical order.
pub fn bare_edge_effective_cost(capacity: f64, cost: f64, flow: f64) -> f64 {
    effective_cost(capacity, cost, flow)
}

/// 连续值流快照 / Continuous-value flow snapshot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BareNetworkFlow {
    /// 流量 / Flow amount.
    pub amount: f64,
    /// 总代价 / Total cost.
    pub cost: f64,
}

impl BareNetworkFlow {
    /// 创建流快照 / Create a flow snapshot.
    pub fn new(amount: f64, cost: f64) -> Self {
        Self { amount, cost }
    }

    /// 检查流量是否满足容量约束 / Check whether the flow satisfies a capacity bound.
    pub fn is_feasible(&self, capacity: f64) -> bool {
        if capacity == f64::INFINITY {
            return self.amount >= 0.0;
        }
        self.amount >= 0.0 && self.amount <= capacity
    }

    /// 创建按比例缩放代价的新流快照 / Create a new flow snapshot with proportionally scaled cost.
    pub fn with_amount(&self, amount: f64) -> Self {
        let cost = if self.amount == 0.0 {
            0.0
        } else {
            self.cost * (amount / self.amount)
        };
        Self { amount, cost }
    }

    /// 计算边剩余容量 / Compute residual edge capacity.
    pub fn residual_capacity(&self, capacity: f64) -> f64 {
        if capacity == f64::INFINITY {
            f64::INFINITY
        } else {
            python_max_zero(capacity - self.amount)
        }
    }
}

/// 连续值需求快照 / Continuous-value demand snapshot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BareNetworkDemand {
    /// 需求量 / Demand amount.
    pub amount: f64,
}

impl BareNetworkDemand {
    /// 创建需求快照 / Create a demand snapshot.
    pub fn new(amount: f64) -> Self {
        Self { amount }
    }

    /// 零、负值和负无穷需求视为已满足 / Zero, negative, and negative-infinite demands are satisfied.
    pub fn is_satisfied(&self) -> bool {
        self.amount <= 0.0
    }

    /// 给定流量是否满足需求 / Whether an allocated flow satisfies the demand.
    pub fn is_satisfied_by(&self, flow: f64) -> bool {
        flow >= self.amount
    }
}

/// 计算两点的历史欧氏距离 / Compute the historical Euclidean distance between two points.
pub fn bare_node_distance(self_x: f64, self_y: f64, other_x: f64, other_y: f64) -> f64 {
    let dx = self_x - other_x;
    let dy = self_y - other_y;
    (dx * dx + dy * dy).sqrt()
}

/// 节点类型是否为终端 / Whether a node type is terminal.
pub fn bare_node_type_is_terminal(node_type: &str) -> bool {
    matches!(node_type, "source" | "sink")
}

/// 节点类型是否可路由 / Whether a node type can route flow.
pub fn bare_node_type_can_route(node_type: &str) -> bool {
    matches!(node_type, "transit" | "junction")
}

/// 节点类型是否等于指定类型 / Whether a node type equals the requested type.
pub fn bare_node_type_matches(node_type: &str, expected: &str) -> bool {
    node_type == expected
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(capacity: f64, cost: f64) -> BareNetworkEdge {
        BareNetworkEdge::new("e", "A", "B", capacity, cost, 3.5)
    }

    #[test]
    fn edge_queries_and_reverse_snapshot_preserve_history() {
        let finite = edge(10.0, 2.0);
        assert!(finite.is_reverse_possible());
        assert!(finite.connects(&NetworkNodeId::from("A")));
        assert!(finite.connects(&NetworkNodeId::from("B")));
        assert!(!finite.connects(&NetworkNodeId::from("C")));
        assert_eq!(
            finite.reversed(),
            BareNetworkEdge::new("e_rev", "B", "A", 10.0, 2.0, 3.5)
        );
        assert!(!edge(f64::INFINITY, 1.0).is_reverse_possible());
        assert!(!edge(f64::NAN, 1.0).is_reverse_possible());
        assert!(edge(f64::NEG_INFINITY, 1.0).is_reverse_possible());
    }

    #[test]
    fn edge_effective_cost_preserves_overflow_and_nonfinite_order() {
        let finite = edge(10.0, 2.0);
        assert_eq!(finite.effective_cost(5.0), 2.0);
        assert_eq!(finite.effective_cost(20.0), 4.0);
        assert_eq!(edge(0.0, 2.0).effective_cost(f64::INFINITY), 2.0);
        assert_eq!(edge(f64::INFINITY, 2.0).effective_cost(f64::INFINITY), 2.0);
        assert!(edge(f64::NAN, 2.0).effective_cost(5.0).is_nan());
        assert!(finite.effective_cost(f64::NAN).is_nan());
    }

    #[test]
    fn flow_feasibility_and_scaling_preserve_ieee_comparisons() {
        assert!(BareNetworkFlow::new(5.0, 10.0).is_feasible(10.0));
        assert!(!BareNetworkFlow::new(15.0, 10.0).is_feasible(10.0));
        assert!(BareNetworkFlow::new(5.0, 10.0).is_feasible(f64::INFINITY));
        assert!(!BareNetworkFlow::new(f64::NAN, 10.0).is_feasible(f64::INFINITY));
        assert!(!BareNetworkFlow::new(5.0, 10.0).is_feasible(f64::NAN));

        assert_eq!(
            BareNetworkFlow::new(5.0, 10.0).with_amount(10.0),
            BareNetworkFlow::new(10.0, 20.0)
        );
        let zero = BareNetworkFlow::new(0.0, 10.0).with_amount(2.0);
        assert_eq!(zero.amount, 2.0);
        assert_eq!(zero.cost.to_bits(), 0.0f64.to_bits());
        assert!(
            BareNetworkFlow::new(f64::NAN, 10.0)
                .with_amount(2.0)
                .cost
                .is_nan()
        );
    }

    #[test]
    fn flow_residual_capacity_matches_python_max_zero() {
        let flow = BareNetworkFlow::new(3.0, 0.0);
        assert_eq!(flow.residual_capacity(10.0), 7.0);
        assert_eq!(flow.residual_capacity(2.0), 0.0);
        assert_eq!(flow.residual_capacity(f64::INFINITY), f64::INFINITY);
        assert_eq!(
            BareNetworkFlow::new(f64::NAN, 0.0)
                .residual_capacity(10.0)
                .to_bits(),
            0.0f64.to_bits()
        );
        assert_eq!(
            BareNetworkFlow::new(0.0, 0.0)
                .residual_capacity(0.0)
                .to_bits(),
            0.0f64.to_bits()
        );
    }

    #[test]
    fn demand_and_node_type_predicates_preserve_boundaries() {
        assert!(BareNetworkDemand::new(0.0).is_satisfied());
        assert!(BareNetworkDemand::new(f64::NEG_INFINITY).is_satisfied());
        assert!(!BareNetworkDemand::new(f64::NAN).is_satisfied());
        assert!(BareNetworkDemand::new(5.0).is_satisfied_by(5.0));
        assert!(!BareNetworkDemand::new(5.0).is_satisfied_by(f64::NAN));

        assert!(bare_node_type_is_terminal("source"));
        assert!(bare_node_type_is_terminal("sink"));
        assert!(!bare_node_type_is_terminal("junction"));
        assert!(bare_node_type_can_route("transit"));
        assert!(bare_node_type_can_route("junction"));
        assert!(!bare_node_type_can_route("source"));
        assert!(bare_node_type_matches("sink", "sink"));
        assert!(!bare_node_type_matches("sink", "source"));
    }

    #[test]
    fn node_distance_keeps_nonfinite_math_behavior() {
        assert_eq!(bare_node_distance(0.0, 0.0, 3.0, 4.0), 5.0);
        assert!(bare_node_distance(f64::INFINITY, 0.0, f64::INFINITY, 0.0).is_nan());
        assert!(bare_node_distance(f64::NAN, 0.0, 0.0, 0.0).is_nan());
        assert_eq!(
            bare_node_distance(0.0, 0.0, f64::MAX, f64::MAX),
            f64::INFINITY
        );
    }
}
