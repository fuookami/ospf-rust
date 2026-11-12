//! 裸值切割解恢复 / Bare-value cutting-solution recovery
//!
//! 从求解器变量快照恢复一维切割分配，不依赖 Python 对象或求解器句柄。
//! Recover one-dimensional cutting assignments from solver-variable snapshots
//! without depending on Python objects or solver handles.

use std::collections::BTreeMap;

use num_bigint::BigUint;
use num_traits::FromPrimitive;

/// 恢复后的切割分配 / Recovered cutting assignment
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dRecoveredAssignment {
    /// 原材料身份 / Material identity
    pub material: String,
    /// 切割方案身份 / Cutting-plan identity
    pub cutting_plan: String,
    /// 执行数量 / Execution quantity
    pub quantity: BigUint,
    /// 单次余料 / Waste per execution
    pub waste: f64,
}

/// 恢复后的切割解 / Recovered cutting solution
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dRecoveredSolution {
    /// 切割分配 / Cutting assignments
    pub assignments: Vec<BareCsp1dRecoveredAssignment>,
    /// 总余料 / Total waste
    pub total_waste: f64,
    /// 材料利用率 / Material utilization
    pub utilization: f64,
}

/// 裸值恢复错误 / Bare-value recovery error
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BareCsp1dRecoveryError {
    /// 没有恢复出有效分配 / No valid assignment was recovered
    #[error("cannot recover valid assignments from variable values")]
    NoAssignments,
    /// 舍入值不能表示为非负整数 / Rounded value cannot be represented as a non-negative integer
    #[error("rounded quantity cannot be represented as a non-negative integer: {value}")]
    InvalidQuantity {
        /// 无法转换的舍入值 / Value that cannot be converted
        value: f64,
    },
}

/// 从变量值恢复切割解 / Recover a cutting solution from variable values
///
/// 变量命名和利用率公式保持现有 Python 合同。重复变量名采用后者覆盖前者，
/// 原材料与方案循环顺序决定输出顺序。
/// Variable naming and the utilization formula preserve the existing Python
/// contract. Duplicate variable names are last-write-wins, and material/plan
/// traversal order determines output order.
pub fn recover_bare_cutting_solution(
    variable_values: &[(String, f64)],
    material_names: &[String],
    plan_names: &[String],
    material_lengths: Option<&BTreeMap<String, f64>>,
    tolerance: f64,
) -> Result<BareCsp1dRecoveredSolution, BareCsp1dRecoveryError> {
    let value_map = variable_values.iter().cloned().collect::<BTreeMap<_, _>>();
    let mut assignments = Vec::new();
    let mut total_waste = 0.0;

    for material in material_names {
        for plan in plan_names {
            let variable_name = format!("x_{material}_{plan}");
            let value = value_map.get(&variable_name).copied().unwrap_or_default();
            // 容差只过滤噪声，舍入到零时不得提升为一个真实单位。
            // Tolerance only filters noise; rounding to zero must not promote a real unit.
            let rounded = if value > tolerance {
                value.round_ties_even()
            } else {
                0.0
            };
            // Python 在整数转换前以 ``qty >= 1`` 过滤；负容差不得把负数量变成原生死失败。
            // Python filters with ``qty >= 1`` before integer conversion; a negative tolerance
            // must not turn a negative quantity into a native hard failure.
            if rounded < 1.0 {
                continue;
            }
            let quantity = BigUint::from_f64(rounded)
                .ok_or(BareCsp1dRecoveryError::InvalidQuantity { value: rounded })?;
            let waste_name = format!("w_{material}_{plan}");
            let waste = value_map.get(&waste_name).copied().unwrap_or_default();
            total_waste += waste * rounded;
            assignments.push(BareCsp1dRecoveredAssignment {
                material: material.clone(),
                cutting_plan: plan.clone(),
                quantity,
                waste,
            });
        }
    }

    if assignments.is_empty() {
        return Err(BareCsp1dRecoveryError::NoAssignments);
    }
    let utilization = recover_utilization(
        &assignments,
        total_waste,
        material_lengths.filter(|lengths| !lengths.is_empty()),
    );
    Ok(BareCsp1dRecoveredSolution {
        assignments,
        total_waste,
        utilization,
    })
}

fn recover_utilization(
    assignments: &[BareCsp1dRecoveredAssignment],
    total_waste: f64,
    material_lengths: Option<&BTreeMap<String, f64>>,
) -> f64 {
    let Some(material_lengths) = material_lengths else {
        return if total_waste > 0.0 { 0.0 } else { 1.0 };
    };
    let mut used = 0.0;
    let mut consumed = 0.0;
    for assignment in assignments {
        let Some(length) = material_lengths.get(&assignment.material).copied() else {
            return 0.0;
        };
        if length <= 0.0 {
            return 0.0;
        }
        let quantity = big_uint_to_f64(&assignment.quantity);
        consumed += length * quantity;
        used += positive_or_zero(length - assignment.waste) * quantity;
    }
    if consumed <= 0.0 {
        return 0.0;
    }
    python_clamp_unit(used / consumed)
}

fn big_uint_to_f64(value: &BigUint) -> f64 {
    // 数量来自 f64 的整数舍入，因此该转换不会引入新的精度损失。
    // Quantity comes from integer rounding of an f64, so this conversion adds no new precision loss.
    value.to_string().parse().unwrap_or(f64::INFINITY)
}

fn positive_or_zero(value: f64) -> f64 {
    if value > 0.0 { value } else { 0.0 }
}

fn python_clamp_unit(value: f64) -> f64 {
    // 对齐 Python ``max(0.0, min(1.0, value))`` 的 NaN 行为。
    // Match Python ``max(0.0, min(1.0, value))`` for NaN.
    if value.is_nan() {
        1.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_not_promoted_to_an_assignment() {
        let result = recover_bare_cutting_solution(
            &[("x_M1_P1".into(), 1e-5)],
            &["M1".into()],
            &["P1".into()],
            None,
            DEFAULT_TOLERANCE,
        );
        assert_eq!(result, Err(BareCsp1dRecoveryError::NoAssignments));
    }

    #[test]
    fn half_values_use_python_round_ties_to_even() {
        let result = recover_bare_cutting_solution(
            &[
                ("x_M1_P1".into(), 2.5),
                ("x_M1_P2".into(), 3.5),
                ("w_M1_P1".into(), 1.0),
                ("w_M1_P2".into(), 2.0),
            ],
            &["M1".into()],
            &["P1".into(), "P2".into()],
            None,
            DEFAULT_TOLERANCE,
        )
        .expect("recovery should succeed / 恢复应成功");
        assert_eq!(result.assignments[0].quantity, BigUint::from(2_u32));
        assert_eq!(result.assignments[1].quantity, BigUint::from(4_u32));
        assert_eq!(result.total_waste, 10.0);
    }

    #[test]
    fn utilization_uses_lengths_and_quantities() {
        let lengths = BTreeMap::from([("M1".into(), 100.0)]);
        let result = recover_bare_cutting_solution(
            &[("x_M1_P1".into(), 2.0), ("w_M1_P1".into(), 10.0)],
            &["M1".into()],
            &["P1".into()],
            Some(&lengths),
            DEFAULT_TOLERANCE,
        )
        .expect("recovery should succeed / 恢复应成功");
        assert_eq!(result.total_waste, 20.0);
        assert_eq!(result.utilization, 0.9);
    }

    #[test]
    fn negative_tolerance_skips_negative_quantities_like_python() {
        let result = recover_bare_cutting_solution(
            &[("x_M1_P1".into(), -2.0), ("x_M1_P2".into(), 3.0)],
            &["M1".into()],
            &["P1".into(), "P2".into()],
            None,
            -5.0,
        )
        .expect("negative values should be filtered / 负数量应被过滤");
        assert_eq!(result.assignments.len(), 1);
        assert_eq!(result.assignments[0].quantity, BigUint::from(3_u32));
    }

    #[test]
    fn quantity_is_not_limited_to_i64() {
        let quantity = 1e20;
        let result = recover_bare_cutting_solution(
            &[("x_M1_P1".into(), quantity)],
            &["M1".into()],
            &["P1".into()],
            None,
            DEFAULT_TOLERANCE,
        )
        .expect("large quantity should recover / 大数量应恢复成功");
        assert_eq!(
            result.assignments[0].quantity.to_string(),
            "100000000000000000000"
        );
    }

    const DEFAULT_TOLERANCE: f64 = 1e-6;
}
