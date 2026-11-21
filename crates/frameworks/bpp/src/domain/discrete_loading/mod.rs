//! 稀疏分配、整体占位与独立复核。 / Sparse assignment, whole-position occupancy and independent validation.

mod context;
mod limits;
mod model;

pub use context::*;
pub use limits::*;
pub use model::*;

#[cfg(test)]
mod tests;
