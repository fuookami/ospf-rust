//! 通用网络基础设施 / Generic network infrastructure.
//!
//! 这里不包含 depot、customer、vehicle、route 或时间窗语义。
//! This layer deliberately contains no depot, customer, vehicle, route, or time-window semantics.

mod bare_model;
mod bare_model_protocol;
mod capacity;
mod cost;
mod flow;
mod id;
mod network;
mod node_dijkstra;
mod node_flow_optimizer;
mod solver_value_adapter;
mod topology;

pub use bare_model::{
    BareNetworkDemand, BareNetworkEdge, BareNetworkFlow, bare_edge_connects,
    bare_edge_effective_cost, bare_edge_is_reverse_possible, bare_node_distance,
    bare_node_type_can_route, bare_node_type_is_terminal, bare_node_type_matches,
};
pub use bare_model_protocol::{
    BareNetworkEdgeSnapshot, NetworkModelProtocol, bare_demand_is_satisfied_by_with,
    bare_demand_is_satisfied_with, bare_edge_connects_with, bare_edge_effective_cost_with,
    bare_edge_is_reverse_possible_with, bare_edge_reversed_with, bare_flow_is_feasible_with,
    bare_flow_residual_capacity_with, bare_flow_with_amount_with, bare_node_distance_with,
};
pub use capacity::{CapacityBounds, Flow, NodeBalance};
pub use cost::NetworkCost;
pub use flow::{FlowIndex, FlowValue};
pub use id::{NetworkArcId, NetworkNodeId};
pub use network::{
    NetworkArc, NetworkGraph, NetworkGraphAccess, NetworkGraphBuilder, NetworkGraphView,
    NetworkNode,
};
pub use node_dijkstra::{NodeDijkstraArc, NodeDijkstraResult, node_dijkstra};
pub use node_flow_optimizer::{
    NodeFlowAllocation, NodeFlowOptimizerDemand, NodeFlowOptimizerEdge, NodeFlowOptimizerError,
    node_flow_optimizer,
};
pub use solver_value_adapter::{NetworkSchedulingSolverValueAdapter, validate_linear_units};
pub use topology::{NetworkTopology, ShortestPathResult};
