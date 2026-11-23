//! 符号运算操作模块
//! Symbolic operation module
//!
//! 本模块提供多项式类型转换和运算功能。
//! This module provides polynomial type conversion and operation capabilities.
//!
//! # 核心概念 / Core Concepts
//!
//! - [`ToLinear`] - 转换为线性多项式
//! - [`ToQuadratic`] - 转换为二次多项式
//! - [`ToCanonical`] - 转换为标准多项式
//! - [`Evaluate`] - 多项式求值
//! - [`EvaluateOrdered`] - 有序求值
//! - [`Differentiate`] - 符号微分
//! - [`SecondOrderDifferentiate`] - 二阶微分
//! - [`ToMatrixForm`] - 转换为矩阵形式
//! - [`LinearMatrixForm`] - 线性多项式矩阵形式
//! - [`QuadraticMatrixForm`] - 二次多项式矩阵形式
//! - [`ToLaTeX`] - LaTeX 输出
//! - [`LatexOptions`] - LaTeX 输出选项
//! - [`CompileEval`] - 编译求值
//! - [`CompileGradient`] - 编译梯度

// ============================================================================
// 模块导出 / Module Exports
// ============================================================================

mod calculus_host;
pub mod combine;
mod combine_host;
pub mod compile;
mod conversion_host;
mod convert;
mod differentiate;
mod differentiate_ops_host;
mod evaluate;
mod evaluation_host;
mod factorization;
mod integrate;
mod latex;
mod latex_host;
mod linear_quadratic_host;
mod matrix_form;
mod monomial_arithmetic_host;
mod normalize;
mod normalize_host;
mod polynomial_mutation_host;
mod value_evaluation_host;
mod value_provider;

pub use calculus_host::*;
pub use combine_host::*;
pub use compile::{CompileEval, CompileGradient};
pub use conversion_host::*;
pub use convert::*;
pub use differentiate::*;
pub use differentiate_ops_host::*;
pub use evaluate::*;
pub use evaluation_host::*;
pub use factorization::*;
pub use integrate::*;
pub use latex::*;
pub use latex_host::*;
pub use linear_quadratic_host::*;
pub use matrix_form::*;
pub use monomial_arithmetic_host::*;
pub use normalize::*;
pub use normalize_host::*;
pub use polynomial_mutation_host::*;
pub use value_evaluation_host::*;
pub use value_provider::*;
