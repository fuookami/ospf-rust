//! 旧任务编译上下文的裸值业务内核 / Bare-value business core for the legacy task-compilation context.
//!
//! Python 公共对象只在边界转换为稳定快照；容量汇总、模型结构、目标系数和
//! 可行性判断均由 Rust 完成。
//! Python public objects become stable snapshots only at the boundary; Rust owns
//! capacity aggregation, model structure, objective coefficients and feasibility.

use std::collections::HashMap;
use std::fmt::{Display, Formatter};

use num_bigint::BigInt;
use num_traits::{One, ToPrimitive};

/// 任务编译上下文的裸值失败 / Bare task-compilation-context failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BareTaskCompilationContextError {
    /// Python 浮点转换会溢出 / Python float conversion would overflow.
    FloatOverflow { message: String },
}

impl Display for BareTaskCompilationContextError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FloatOverflow { message } => formatter.write_str(message),
        }
    }
}

impl std::error::Error for BareTaskCompilationContextError {}

/// 已解析优先级的任务分配快照 / Task-assignment snapshot with a resolved priority.
#[derive(Clone, Debug, PartialEq)]
pub struct BareTaskCompilationAssignment {
    pub task_key: String,
    pub resource_key: String,
    /// `None` 表示没有匹配任务，沿用默认目标权重。
    /// `None` means no task matched and the default objective weight applies.
    pub priority: Option<BigInt>,
}

/// 容量记录快照 / Capacity-record snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareTaskCompilationCapacity {
    /// Python 边界生成的稳定约束名 / Stable constraint name generated at the Python boundary.
    pub name: String,
    pub resource_key: String,
    pub max_capacity: f64,
}

/// 一个变量结构快照 / One variable-structure snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareTaskCompilationVariable {
    pub name: String,
    pub coefficient: f64,
}

/// 一个容量约束结构快照 / One capacity-constraint structure snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareTaskCompilationConstraint {
    pub name: String,
    pub coefficients: Vec<(String, f64)>,
    pub rhs: f64,
}

/// 完整模型结构快照 / Complete model-structure snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct BareTaskCompilationModel {
    pub variables: Vec<BareTaskCompilationVariable>,
    pub constraints: Vec<BareTaskCompilationConstraint>,
}

/// 保留 CPython 3.13 浮点 `sum()` 的补偿求和语义。
/// Preserve the compensated floating-point `sum()` semantics of CPython 3.13.
pub fn compensated_float_sum(values: impl IntoIterator<Item = f64>) -> f64 {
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

/// 计算剩余容量并保留 Python `max(0.0, value)` 的特殊值行为。
/// Compute remaining capacity with Python `max(0.0, value)` special-value behavior.
pub fn remaining_capacity(
    exact_capacity: Option<f64>,
    total_capacity: f64,
    total_load: f64,
    exact_load: f64,
) -> f64 {
    let remaining = if let Some(capacity) = exact_capacity {
        capacity - exact_load
    } else {
        if total_capacity == 0.0 && total_load == 0.0 {
            return 0.0;
        }
        total_capacity - total_load
    };
    if remaining > 0.0 { remaining } else { 0.0 }
}

/// 按资源顺序累加容量和负载，再应用旧上下文精度阈值。
/// Accumulate capacities and loads by resource in input order, then apply the legacy precision threshold.
pub fn is_feasible(capacities: &[(String, f64)], loads: &[(String, f64)], precision: f64) -> bool {
    let mut capacity_by_resource = HashMap::new();
    for (resource_key, max_capacity) in capacities {
        *capacity_by_resource
            .entry(resource_key.as_str())
            .or_insert(0.0) += *max_capacity;
    }

    let mut load_by_resource = HashMap::new();
    for (resource_key, load_amount) in loads {
        *load_by_resource.entry(resource_key.as_str()).or_insert(0.0) += *load_amount;
    }

    for (resource_key, capacity) in capacity_by_resource {
        let load = load_by_resource.get(resource_key).copied().unwrap_or(0.0);
        if load > capacity + precision {
            return false;
        }
    }
    true
}

fn objective_coefficient(
    priority: Option<&BigInt>,
    default_objective_weight: f64,
) -> Result<f64, BareTaskCompilationContextError> {
    let Some(priority) = priority else {
        return Ok(default_objective_weight);
    };
    let factor = (priority + BigInt::one()).max(BigInt::one());
    let factor = factor
        .to_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| BareTaskCompilationContextError::FloatOverflow {
            message: "int too large to convert to float".into(),
        })?;
    Ok(default_objective_weight * factor)
}

/// 构建旧任务编译上下文的完整模型结构快照。
/// Build the complete model-structure snapshot for the legacy task-compilation context.
pub fn compile_model(
    assignments: &[BareTaskCompilationAssignment],
    capacities: &[BareTaskCompilationCapacity],
    default_objective_weight: f64,
) -> Result<BareTaskCompilationModel, BareTaskCompilationContextError> {
    let variables = assignments
        .iter()
        .map(|assignment| {
            Ok(BareTaskCompilationVariable {
                name: format!("x_{}_{}", assignment.task_key, assignment.resource_key),
                coefficient: objective_coefficient(
                    assignment.priority.as_ref(),
                    default_objective_weight,
                )?,
            })
        })
        .collect::<Result<Vec<_>, BareTaskCompilationContextError>>()?;

    let constraints = capacities
        .iter()
        .map(|capacity| BareTaskCompilationConstraint {
            name: capacity.name.clone(),
            coefficients: assignments
                .iter()
                .filter(|assignment| assignment.resource_key == capacity.resource_key)
                .map(|assignment| {
                    (
                        format!("x_{}_{}", assignment.task_key, assignment.resource_key),
                        1.0,
                    )
                })
                .collect(),
            rhs: capacity.max_capacity,
        })
        .collect();

    Ok(BareTaskCompilationModel {
        variables,
        constraints,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compensated_sum_matches_python_precision_and_overflow_behavior() {
        assert_eq!(compensated_float_sum([1e16, 1.0, -1e16]), 1.0);
        assert_eq!(compensated_float_sum([1e308, 1e308, -1e308]), f64::INFINITY);
        assert!(compensated_float_sum([f64::INFINITY, 1.0, f64::NEG_INFINITY]).is_nan());
    }

    #[test]
    fn feasibility_uses_sequential_addition_and_only_capacity_resources() {
        let capacities = vec![("r".into(), 0.0)];
        let sequential = vec![("r".into(), 1e16), ("r".into(), 1.0), ("r".into(), -1e16)];
        assert!(is_feasible(&capacities, &sequential, 0.0));

        let ignored = vec![("missing".into(), 1.0)];
        assert!(is_feasible(&capacities, &ignored, 0.0));
    }

    #[test]
    fn feasibility_preserves_nan_and_infinite_comparisons() {
        assert!(is_feasible(
            &[("r".into(), 1.0)],
            &[("r".into(), f64::NAN)],
            0.0
        ));
        assert!(!is_feasible(
            &[("r".into(), 1.0)],
            &[("r".into(), f64::INFINITY)],
            0.0
        ));
    }

    #[test]
    fn remaining_capacity_uses_all_exact_loads_and_clamps_like_python() {
        assert_eq!(remaining_capacity(Some(10.0), 0.0, 0.0, 3.0), 7.0);
        assert_eq!(remaining_capacity(Some(10.0), 0.0, 0.0, 12.0), 0.0);
        assert_eq!(remaining_capacity(Some(f64::NAN), 0.0, 0.0, 0.0), 0.0);
        assert_eq!(remaining_capacity(None, 0.0, 0.0, 0.0), 0.0);
        assert_eq!(
            remaining_capacity(None, f64::INFINITY, 1.0, 0.0),
            f64::INFINITY
        );
    }

    #[test]
    fn model_preserves_assignment_and_resource_order() {
        let assignments = vec![
            BareTaskCompilationAssignment {
                task_key: "t2".into(),
                resource_key: "r".into(),
                priority: Some(BigInt::from(4)),
            },
            BareTaskCompilationAssignment {
                task_key: "t1".into(),
                resource_key: "s".into(),
                priority: None,
            },
            BareTaskCompilationAssignment {
                task_key: "t3".into(),
                resource_key: "r".into(),
                priority: Some(BigInt::from(-2)),
            },
        ];
        let capacities = vec![BareTaskCompilationCapacity {
            name: "cap_r_0.0_10.0".into(),
            resource_key: "r".into(),
            max_capacity: 5.0,
        }];

        let model = compile_model(&assignments, &capacities, 2.0).unwrap();

        assert_eq!(
            model
                .variables
                .iter()
                .map(|variable| (variable.name.as_str(), variable.coefficient))
                .collect::<Vec<_>>(),
            vec![("x_t2_r", 10.0), ("x_t1_s", 2.0), ("x_t3_r", 2.0)]
        );
        assert_eq!(
            model.constraints[0].coefficients,
            vec![("x_t2_r".into(), 1.0), ("x_t3_r".into(), 1.0)]
        );
    }

    #[test]
    fn oversized_priority_preserves_python_overflow() {
        let assignments = vec![BareTaskCompilationAssignment {
            task_key: "t".into(),
            resource_key: "r".into(),
            priority: Some(BigInt::one() << 2048),
        }];
        assert_eq!(
            compile_model(&assignments, &[], 1.0),
            Err(BareTaskCompilationContextError::FloatOverflow {
                message: "int too large to convert to float".into(),
            })
        );
    }
}
