//! 材料选择优化 / Material selection optimization
//!
//! 该策略承接 Python `MaterialOptimizer` 的轻量贪婪语义：按需求总面积估算候选板材，
//! 以单位有效成本选择最优材料，并按总成本给出稳定排名。所有业务计算在 Rust 完成。
//! This strategy carries the lightweight greedy semantics of Python `MaterialOptimizer`: estimate candidate
//! sheets from the total demand area, select by effective unit cost, and produce a stable total-cost ranking.
//! All business calculations are performed in Rust.

use std::fmt;

use num_bigint::BigInt;
use num_traits::{FromPrimitive, ToPrimitive};

mod compat_sort;

use compat_sort::python_list_sort;

// ============================================================================
// 输入快照 / Input snapshots
// ============================================================================

/// 需求快照 / Demand snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialOptimizationDemand2 {
    /// 形状编号 / Shape identifier
    pub shape_key: String,
    /// 需求件数 / Demand quantity
    pub quantity: f64,
}

/// 形状快照 / Shape snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialOptimizationShape2 {
    /// 形状编号 / Shape identifier
    pub shape_key: String,
    /// 宽度 / Width
    pub width: f64,
    /// 高度 / Height
    pub height: f64,
    /// 是否允许旋转 / Whether rotation is allowed
    pub rotatable: bool,
}

/// 板材快照 / Sheet snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialOptimizationSheet2 {
    /// 板材名称 / Sheet name
    pub name: String,
    /// 宽度 / Width
    pub width: f64,
    /// 高度 / Height
    pub height: f64,
    /// 单张成本 / Cost per sheet
    pub cost: f64,
}

// ============================================================================
// 输出 / Outputs
// ============================================================================

/// 材料选择结果 / Material selection result
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialSelection2 {
    /// 材料名称 / Material name
    pub material_name: String,
    /// 所需方案数 / Number of plans required
    pub plan_count: BigInt,
    /// 总浪费率 / Total waste ratio
    pub total_waste_ratio: f64,
    /// 总成本 / Total cost
    pub total_cost: f64,
}

/// 材料优化错误 / Material optimization error
#[derive(Debug, Clone, PartialEq)]
pub enum MaterialOptimizationError {
    /// 需求件数超出 Python 浮点乘法可接受的范围 / Demand quantity exceeds the Python float-multiplication range
    /// 方案数转换遇到非有限值 / Plan-count conversion encountered a non-finite value
    NonFinitePlanCount {
        /// 原始比值 / Original ratio
        ratio: f64,
    },
    /// 方案数无法转换为 Python 浮点乘法所需的有限值 / Plan count cannot be converted for Python float multiplication
    PlanCountOutOfFloatRange,
}

impl fmt::Display for MaterialOptimizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinitePlanCount { ratio } => write!(
                formatter,
                "方案数比值不是有限值: {ratio} / Plan-count ratio is not finite: {ratio}"
            ),
            Self::PlanCountOutOfFloatRange => formatter
                .write_str("方案数无法转换为浮点数 / Plan count cannot be converted to a float"),
        }
    }
}

impl std::error::Error for MaterialOptimizationError {}

// ============================================================================
// 材料优化器 / Material optimizer
// ============================================================================

/// 材料选择优化器 / Material selection optimizer
#[derive(Debug, Clone, Copy, Default)]
pub struct MaterialOptimizer2;

impl MaterialOptimizer2 {
    /// 创建优化器 / Create the optimizer
    pub fn new() -> Self {
        Self
    }

    /// 选择单位有效成本最低的材料 / Select the material with the lowest effective unit cost
    pub fn optimize(
        &self,
        demands: &[MaterialOptimizationDemand2],
        shapes: &[MaterialOptimizationShape2],
        materials: &[MaterialOptimizationSheet2],
    ) -> Result<Option<MaterialSelection2>, MaterialOptimizationError> {
        let Some(shapes) = unique_shapes(shapes) else {
            return Ok(None);
        };
        if demands.is_empty() || materials.is_empty() {
            return Ok(None);
        }

        let total_area = total_demand_area(demands, &shapes)?;
        if total_area <= 0.0 {
            return Ok(None);
        }

        let mut best = None;
        let mut best_effective_cost = f64::INFINITY;
        for material in materials {
            if material_area(material) <= 0.0 {
                continue;
            }
            let Some(selection) = evaluate_material(material, total_area, &shapes)? else {
                continue;
            };
            if selection.total_waste_ratio >= 1.0 {
                continue;
            }

            let effective_cost = selection.total_cost / (1.0 - selection.total_waste_ratio);
            if effective_cost < best_effective_cost {
                best_effective_cost = effective_cost;
                best = Some(selection);
            }
        }
        Ok(best)
    }

    /// 按总成本稳定排序全部可行材料 / Rank all feasible materials stably by total cost
    pub fn rank_materials(
        &self,
        demands: &[MaterialOptimizationDemand2],
        shapes: &[MaterialOptimizationShape2],
        materials: &[MaterialOptimizationSheet2],
    ) -> Result<Vec<MaterialSelection2>, MaterialOptimizationError> {
        let Some(shapes) = unique_shapes(shapes) else {
            return Ok(Vec::new());
        };
        if demands.is_empty() || materials.is_empty() {
            return Ok(Vec::new());
        }

        let total_area = total_demand_area(demands, &shapes)?;
        if total_area <= 0.0 {
            return Ok(Vec::new());
        }

        let mut selections = Vec::new();
        for material in materials {
            if material_area(material) <= 0.0 {
                continue;
            }
            let Some(selection) = evaluate_material(material, total_area, &shapes)? else {
                continue;
            };
            if selection.total_waste_ratio < 1.0 {
                selections.push(selection);
            }
        }
        python_list_sort(&mut selections);
        Ok(selections)
    }
}

fn unique_shapes<'a>(
    shapes: &'a [MaterialOptimizationShape2],
) -> Option<Vec<&'a MaterialOptimizationShape2>> {
    if shapes.is_empty() {
        return None;
    }

    let mut unique = Vec::<&MaterialOptimizationShape2>::new();
    for shape in shapes {
        if let Some(index) = unique
            .iter()
            .position(|existing| existing.shape_key == shape.shape_key)
        {
            unique[index] = shape;
        } else {
            unique.push(shape);
        }
    }
    Some(unique)
}

fn total_demand_area(
    demands: &[MaterialOptimizationDemand2],
    shapes: &[&MaterialOptimizationShape2],
) -> Result<f64, MaterialOptimizationError> {
    let mut total = 0.0;
    for demand in demands {
        let Some(shape) = shapes
            .iter()
            .find(|shape| shape.shape_key == demand.shape_key)
        else {
            continue;
        };
        total += (shape.width * shape.height) * demand.quantity;
    }
    Ok(total)
}

fn evaluate_material(
    material: &MaterialOptimizationSheet2,
    total_area: f64,
    shapes: &[&MaterialOptimizationShape2],
) -> Result<Option<MaterialSelection2>, MaterialOptimizationError> {
    if !shapes
        .iter()
        .any(|shape| shape_fits_in(shape, material.width, material.height))
    {
        return Ok(None);
    }

    let area = material_area(material);
    let raw_count = total_area / area;
    let plan_count = plan_count(raw_count)?;
    let material_count = bigint_to_float_multiplicand(&plan_count)
        .ok_or(MaterialOptimizationError::PlanCountOutOfFloatRange)?;

    let total_material_area = area * material_count;
    let waste_ratio = 1.0
        - if total_material_area > 0.0 {
            total_area / total_material_area
        } else {
            0.0
        };
    let total_cost = material.cost * material_count;

    Ok(Some(MaterialSelection2 {
        material_name: material.name.clone(),
        plan_count,
        total_waste_ratio: waste_ratio.max(0.0),
        total_cost,
    }))
}

fn plan_count(raw_count: f64) -> Result<BigInt, MaterialOptimizationError> {
    if !raw_count.is_finite() {
        return Err(MaterialOptimizationError::NonFinitePlanCount { ratio: raw_count });
    }

    let nearest = raw_count.round_ties_even();
    let near_integer = (raw_count - nearest).abs() <= 1e-9 * raw_count.abs().max(1.0);
    let count = if near_integer {
        nearest
    } else {
        raw_count.ceil()
    };
    let count = count.max(1.0);
    BigInt::from_f64(count).ok_or(MaterialOptimizationError::PlanCountOutOfFloatRange)
}

fn material_area(material: &MaterialOptimizationSheet2) -> f64 {
    material.width * material.height
}

fn shape_fits_in(shape: &MaterialOptimizationShape2, width: f64, height: f64) -> bool {
    if width <= 0.0 || height <= 0.0 {
        return false;
    }
    if shape.width <= width && shape.height <= height {
        return true;
    }
    shape.rotatable && shape.height <= width && shape.width <= height
}

fn bigint_to_float_multiplicand(value: &BigInt) -> Option<f64> {
    let maximum = BigInt::from_f64(f64::MAX)?;
    if value.magnitude() > maximum.magnitude() {
        return None;
    }
    value.to_f64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::material::optimization::compat_sort::python_list_sort;

    fn demand(shape_key: &str, quantity: i64) -> MaterialOptimizationDemand2 {
        MaterialOptimizationDemand2 {
            shape_key: shape_key.into(),
            quantity: quantity as f64,
        }
    }

    fn shape(
        shape_key: &str,
        width: f64,
        height: f64,
        rotatable: bool,
    ) -> MaterialOptimizationShape2 {
        MaterialOptimizationShape2 {
            shape_key: shape_key.into(),
            width,
            height,
            rotatable,
        }
    }

    fn sheet(name: &str, width: f64, height: f64, cost: f64) -> MaterialOptimizationSheet2 {
        MaterialOptimizationSheet2 {
            name: name.into(),
            width,
            height,
            cost,
        }
    }

    #[test]
    fn optimize_uses_effective_cost_and_keeps_first_tie() {
        let demands = [demand("s", 2)];
        let shapes = [shape("s", 1.0, 0.5, false)];
        let materials = [
            sheet("small", 1.0, 1.0, 3.0),
            sheet("large", 2.0, 1.0, 2.0),
            sheet("first-tie", 1.0, 1.0, 3.0),
        ];

        let selection = MaterialOptimizer2
            .optimize(&demands, &shapes, &materials)
            .unwrap()
            .unwrap();

        assert_eq!(selection.material_name, "small");
        assert_eq!(selection.plan_count, BigInt::from(1));
        assert_eq!(selection.total_cost, 3.0);
        assert_eq!(selection.total_waste_ratio, 0.0);
    }

    #[test]
    fn ranking_uses_total_cost_and_is_stable() {
        let demands = [demand("s", 2)];
        let shapes = [shape("s", 1.0, 0.5, false)];
        let materials = [
            sheet("small", 1.0, 1.0, 3.0),
            sheet("large", 2.0, 1.0, 2.0),
            sheet("tie", 1.0, 1.0, 3.0),
        ];

        let selections = MaterialOptimizer2
            .rank_materials(&demands, &shapes, &materials)
            .unwrap();

        assert_eq!(
            selections
                .iter()
                .map(|selection| selection.material_name.as_str())
                .collect::<Vec<_>>(),
            ["large", "small", "tie"]
        );
    }

    #[test]
    fn duplicate_shape_keys_use_last_value_and_any_shape_can_make_a_sheet_feasible() {
        let demands = [demand("wanted", 1)];
        let shapes = [
            shape("wanted", 2.0, 2.0, false),
            shape("undemanded", 1.0, 1.0, false),
            shape("wanted", 100.0, 100.0, false),
        ];
        let materials = [sheet("sheet", 1.0, 1.0, 1.0)];

        let selection = MaterialOptimizer2
            .optimize(&demands, &shapes, &materials)
            .unwrap()
            .unwrap();

        assert_eq!(selection.plan_count, BigInt::from(10_000));
        assert_eq!(selection.total_waste_ratio, 0.0);
    }

    #[test]
    fn empty_nonpositive_and_unfittable_inputs_have_no_selection() {
        let optimizer = MaterialOptimizer2;
        let demands = [demand("s", 1)];
        let shapes = [shape("s", 2.0, 2.0, false)];
        let materials = [sheet("sheet", 1.0, 1.0, 1.0)];

        assert!(
            optimizer
                .optimize(&[], &shapes, &materials)
                .unwrap()
                .is_none()
        );
        assert!(
            optimizer
                .optimize(&demands, &[], &materials)
                .unwrap()
                .is_none()
        );
        assert!(
            optimizer
                .optimize(&demands, &shapes, &[])
                .unwrap()
                .is_none()
        );
        assert!(
            optimizer
                .optimize(&[demand("s", 0)], &shapes, &[sheet("s", 2.0, 2.0, 1.0)])
                .unwrap()
                .is_none()
        );
        assert!(
            optimizer
                .optimize(&demands, &shapes, &materials)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn near_integer_plan_count_is_rounded_and_real_fraction_is_ceiled() {
        assert_eq!(plan_count(2.999_999_999_9).unwrap(), BigInt::from(3));
        assert_eq!(plan_count(2.5).unwrap(), BigInt::from(3));
        assert_eq!(plan_count(0.2).unwrap(), BigInt::from(1));
    }

    #[test]
    fn non_finite_plan_count_keeps_nan_and_infinity_distinct() {
        assert!(matches!(
            plan_count(f64::NAN),
            Err(MaterialOptimizationError::NonFinitePlanCount { ratio }) if ratio.is_nan()
        ));
        assert!(matches!(
            plan_count(f64::INFINITY),
            Err(MaterialOptimizationError::NonFinitePlanCount { ratio }) if ratio.is_infinite()
        ));
    }

    #[test]
    fn ranking_preserves_cpython_nan_order_after_minrun_merges() {
        let compact_costs = [f64::NAN, 10.0, 2.0, 0.0, f64::NAN];
        let mut compact = selections_from_costs(&compact_costs);
        python_list_sort(&mut compact);
        assert_eq!(
            selection_indexes(&compact),
            [3, 4, 2, 0, 1],
            "compact input must keep CPython's observable NaN order"
        );

        let costs = [
            1.0,
            f64::NAN,
            3.0,
            2.0,
            7.0,
            3.0,
            2.0,
            6.0,
            f64::NAN,
            6.0,
            1.0,
            2.0,
            4.0,
            f64::NAN,
            0.0,
            2.0,
            3.0,
            8.0,
            f64::NAN,
            0.0,
            4.0,
            6.0,
            4.0,
            f64::NAN,
            8.0,
            5.0,
            1.0,
            0.0,
            3.0,
            5.0,
            5.0,
            4.0,
            6.0,
            8.0,
            f64::NAN,
            6.0,
            6.0,
            0.0,
            2.0,
            3.0,
            7.0,
            5.0,
            4.0,
            8.0,
            5.0,
            6.0,
            2.0,
            6.0,
            2.0,
            1.0,
            0.0,
            0.0,
            1.0,
            5.0,
            6.0,
            6.0,
            8.0,
            f64::NAN,
            6.0,
            0.0,
            3.0,
            7.0,
            7.0,
            0.0,
        ];
        let mut merged = selections_from_costs(&costs);
        python_list_sort(&mut merged);
        assert_eq!(
            selection_indexes(&merged),
            [
                0, 1, 14, 19, 27, 10, 26, 3, 6, 11, 15, 2, 5, 16, 28, 12, 20, 22, 7, 9, 21, 4, 8,
                13, 17, 18, 23, 37, 49, 32, 33, 34, 50, 51, 59, 63, 52, 38, 46, 48, 39, 60, 31, 42,
                25, 29, 30, 41, 44, 53, 35, 36, 45, 47, 54, 55, 58, 40, 61, 62, 24, 43, 56, 57,
            ],
            "a 64-element input must use the same galloping and merge path"
        );
    }

    fn selections_from_costs(costs: &[f64]) -> Vec<MaterialSelection2> {
        costs
            .iter()
            .enumerate()
            .map(|(index, cost)| MaterialSelection2 {
                material_name: format!("{index:02}"),
                plan_count: BigInt::from(1),
                total_waste_ratio: 0.0,
                total_cost: *cost,
            })
            .collect()
    }

    fn selection_indexes(selections: &[MaterialSelection2]) -> Vec<usize> {
        selections
            .iter()
            .map(|selection| selection.material_name.parse().unwrap())
            .collect()
    }
}
