//! 只编排领域注册、受控求解和结果组装。 / Orchestrate domain registration, controlled solves and result assembly only.

mod heuristic;
mod heuristic_host;
mod solver;

pub use heuristic::*;
pub use heuristic_host::*;
pub use solver::*;
