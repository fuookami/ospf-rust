//! 应用层 / Application layer
//!
//! 映射 Kotlin `csp1d-application` 子模块。
//! Maps the Kotlin `csp1d-application` submodule.

pub mod bare_enrichment;
pub mod bare_generation;
pub mod bare_generation_cache;
pub mod bare_milp;
pub mod bare_milp_callback;
pub mod bare_optimization;
pub mod bare_parallelism;
pub mod bare_produce;
pub mod bare_recovery;
pub mod bare_render;
pub mod bare_schedule;
pub mod bare_shadow_price;
pub mod bare_top_k;
pub mod column_object_lifecycle;
pub mod lifecycle;
pub mod lp_solver;
pub mod model;
pub mod report_solver;
pub mod service;
pub mod solver_adapter;
pub mod top_k_object;
