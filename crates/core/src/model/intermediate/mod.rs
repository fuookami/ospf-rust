//! 中间模型层模块 / Intermediate Model Layer Module
//!
//! 本模块提供求解器可理解的标准形式模型。
//! This module provides standard form models that solvers can understand.
//!
//! # 核心概念 / Core Concepts
//!
//! - [`BasicLinearTriadModel`] - 基本线性三角模型（无目标函数）
//! - [`LinearTriadModel`] - 线性三角模型（带目标函数）
//! - [`BasicQuadraticTetradModel`] - 基本二次四角模型（无目标函数）
//! - [`QuadraticTetradModel`] - 二次四角模型（带目标函数）

pub mod basic_linear_triad_model;
pub mod basic_quadratic_tetrad_model;
pub mod deferred_function;
pub mod domain_enums;
pub mod elastic;
pub mod function_usage;
pub mod linear_triad_materialization;
pub mod linear_triad_model;
pub mod linear_triad_model_view;
pub mod lp_export;
pub mod named_elastic;
pub mod native_writer;
pub mod ordered_lookup;
pub mod quadratic_tetrad_model;
pub mod quadratic_tetrad_model_view;
pub mod text_format;

pub use basic_linear_triad_model::{
    BasicLinearTriadModel, BasicLinearTriadModelF64, SparseMatrix, SparseVector,
};
pub use basic_quadratic_tetrad_model::{BasicQuadraticTetradModel, BasicQuadraticTetradModelF64};
pub use deferred_function::{
    ConstraintSource, DOMAIN_PROOF_LOST, DOMAIN_PROOF_WIDENED, DeferredFunctionStructure,
    InputDomainProof, StructureUsageBinding, fingerprint_float, verify_native_write,
};
pub use domain_enums::{enum_member_value, enum_members};
pub use elastic::{LinearElasticBuilder, QuadraticElasticBuilder};
pub use function_usage::FunctionUsageSummary;
pub use linear_triad_materialization::{
    LinearTriadMaterializationError, LinearTriadMaterializationInput,
    LinearTriadMaterializationPlan, LinearTriadMaterializedConstraint,
    LinearTriadMaterializedConstraintSense, LinearTriadMaterializedTerm,
    LinearTriadMaterializedVariable, LinearTriadMaterializedVariableType,
    plan_linear_triad_materialization,
};
pub use linear_triad_model::{LinearTriadModel, LinearTriadModelF64};
pub use linear_triad_model_view::LinearTriadModelView;
pub use lp_export::{
    DumpOptions, LPExportableModel, ModelFileFormat, dump_batch, dump_lp_batch, dump_opm_batch,
};
pub use named_elastic::{NamedElasticUpdate, plan_named_elastic};
pub use native_writer::{
    FallbackReason, NativeFunctionWriter, NativeFunctionWriterRegistry, NativeLoweringReport,
    NativeWriteOutcome, NativeWriteRecord, NativeWriteRequest,
};
pub use ordered_lookup::{NamedValueSource, extract_ordered_values};
pub use quadratic_tetrad_model::{QuadraticTetradModel, QuadraticTetradModelF64};
pub use quadratic_tetrad_model_view::QuadraticTetradModelView;
pub use text_format::{
    CoefficientFormat, build_lp, build_mps, build_qp, coefficient_format, format_constraint_sign,
};
