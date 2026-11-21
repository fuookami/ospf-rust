//! 领域层 / Domain layer
//!
//! 按 Kotlin Gantt Scheduling 子模块映射为 Rust 包。
//! Maps Kotlin Gantt Scheduling submodules into Rust modules.

pub mod activity;
pub mod bare_compilation;
pub mod bare_recovery;
pub mod bunch_compilation;
pub mod bunch_generation;
pub mod capacity_scheduling;
pub mod column_state;
pub mod common;
pub mod error;
pub mod problem_index;
pub mod problem_query;
pub mod problem_validation;
pub mod produce;
pub mod resource;
pub mod task;
pub mod task_compilation;
pub mod task_generation;
