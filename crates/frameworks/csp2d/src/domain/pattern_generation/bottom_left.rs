//! 左下启发式切割方案生成 / Bottom-left heuristic cutting-plan generation
//!
//! 本模块承接 Python `CuttingPlanGenerator.generate_guillotine` 的历史可观察语义。
//! 当前公开名称虽然包含 guillotine，实际排布规则是左下网格扫描；本模块保留现有输出，
//! 不在迁移时替换为货架式或断头台树算法。
//! This module carries the observable historical semantics of Python
//! `CuttingPlanGenerator.generate_guillotine`. Although the public name mentions guillotine,
//! the current placement rule is a bottom-left grid scan. The migration preserves those outputs
//! instead of substituting the shelf or cut-tree algorithms.

use num_bigint::{BigInt, Sign};
use num_traits::One;

use crate::domain::compat_sort::{PythonSortable, python_list_sort};

// ============================================================================
// 输入快照 / Input snapshots
// ============================================================================

/// 切割板材料快照 / Cutting sheet snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct BottomLeftSheet2 {
    /// 材料名称 / Material name
    pub name: String,
    /// 板材宽度 / Sheet width
    pub width: f64,
    /// 板材高度 / Sheet height
    pub height: f64,
}

/// 切割形状快照 / Cutting-shape snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct BottomLeftShape2 {
    /// 形状编号 / Shape identifier
    pub shape_key: String,
    /// 形状宽度 / Shape width
    pub width: f64,
    /// 形状高度 / Shape height
    pub height: f64,
    /// 是否允许旋转 / Whether rotation is allowed
    pub rotatable: bool,
}

/// 切割需求快照 / Cutting-demand snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct BottomLeftDemand2 {
    /// 形状编号 / Shape identifier
    pub shape_key: String,
    /// 需求件数 / Demand quantity
    pub quantity: BigInt,
}

// ============================================================================
// 输出快照 / Output snapshots
// ============================================================================

/// 单个切割项 / One cutting item
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedCuttingItem2 {
    /// 形状编号 / Shape identifier
    pub shape_key: String,
    /// 放置 X 坐标 / Placement X coordinate
    pub x: f64,
    /// 放置 Y 坐标 / Placement Y coordinate
    pub y: f64,
    /// 放置宽度 / Placed width
    pub width: f64,
    /// 放置高度 / Placed height
    pub height: f64,
    /// 是否旋转 / Whether rotated
    pub rotated: bool,
}

/// 一块材料上的切割方案 / Cutting plan for one material sheet
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedCuttingPlan2 {
    /// 方案编号 / Plan key
    pub plan_key: String,
    /// 材料编号 / Material key
    pub material_key: String,
    /// 有序切割项 / Ordered cutting items
    pub items: Vec<GeneratedCuttingItem2>,
    /// 浪费率 / Waste ratio
    pub waste_ratio: f64,
}

// ============================================================================
// 左下方案生成器 / Bottom-left plan generator
// ============================================================================

/// 左下启发式切割方案生成器 / Bottom-left heuristic cutting-plan generator
#[derive(Debug, Clone, Copy, Default)]
pub struct BottomLeftCuttingPlanGenerator2;

impl BottomLeftCuttingPlanGenerator2 {
    /// 创建生成器 / Create the generator
    pub fn new() -> Self {
        Self
    }

    /// 生成与 Python 历史入口兼容的切割方案 / Generate plans compatible with the historical Python entry
    pub fn generate(
        &self,
        sheet: &BottomLeftSheet2,
        shapes: &[BottomLeftShape2],
        demands: &[BottomLeftDemand2],
    ) -> Vec<GeneratedCuttingPlan2> {
        if shapes.is_empty() || demands.is_empty() {
            return Vec::new();
        }

        let mut remaining = build_remaining(demands);
        let mut plans = Vec::new();
        let mut plan_index = 0usize;

        while has_positive_quantity(&remaining) {
            let placements = pack_one_sheet(sheet, shapes, &mut remaining);
            if placements.is_empty() {
                break;
            }

            let used_area =
                python_sum_floats(placements.iter().map(|item| item.width * item.height));
            let sheet_area = sheet.width * sheet.height;
            let waste_ratio = 1.0
                - if sheet_area > 0.0 {
                    used_area / sheet_area
                } else {
                    0.0
                };
            let waste_ratio = python_max(0.0, python_min(1.0, waste_ratio));

            plans.push(GeneratedCuttingPlan2 {
                plan_key: format!("{}_plan_{plan_index}", sheet.name),
                material_key: sheet.name.clone(),
                items: placements,
                waste_ratio,
            });
            plan_index += 1;
        }

        plans
    }
}

#[derive(Debug, Clone)]
struct RemainingDemand2 {
    shape_key: String,
    quantity: BigInt,
}

#[derive(Debug, Clone)]
struct PlacementCandidate2 {
    shape_key: String,
    width: f64,
    height: f64,
    rotated: bool,
}

impl PlacementCandidate2 {
    fn area(&self) -> f64 {
        self.width * self.height
    }
}

impl PythonSortable for PlacementCandidate2 {
    fn python_less(&self, right: &Self) -> bool {
        self.area() < right.area()
    }
}

fn build_remaining(demands: &[BottomLeftDemand2]) -> Vec<RemainingDemand2> {
    let mut remaining = Vec::<RemainingDemand2>::new();
    for demand in demands {
        if let Some(existing) = remaining
            .iter_mut()
            .find(|item| item.shape_key == demand.shape_key)
        {
            existing.quantity += &demand.quantity;
        } else {
            remaining.push(RemainingDemand2 {
                shape_key: demand.shape_key.clone(),
                quantity: demand.quantity.clone(),
            });
        }
    }
    remaining
}

fn has_positive_quantity(remaining: &[RemainingDemand2]) -> bool {
    remaining
        .iter()
        .any(|item| item.quantity.sign() == Sign::Plus)
}

fn pack_one_sheet(
    sheet: &BottomLeftSheet2,
    shapes: &[BottomLeftShape2],
    remaining: &mut [RemainingDemand2],
) -> Vec<GeneratedCuttingItem2> {
    let mut placements = Vec::new();
    let mut occupied = Vec::<(f64, f64, f64, f64)>::new();
    let candidates = sorted_candidates(shapes, remaining);

    for candidate in candidates {
        let Some(remaining_index) = remaining
            .iter()
            .position(|item| item.shape_key == candidate.shape_key)
        else {
            continue;
        };
        if remaining[remaining_index].quantity.sign() != Sign::Plus {
            continue;
        }

        while remaining[remaining_index].quantity.sign() == Sign::Plus {
            let Some((x, y)) = find_bottom_left_position(
                sheet.width,
                sheet.height,
                candidate.width,
                candidate.height,
                &occupied,
            ) else {
                break;
            };

            let item = GeneratedCuttingItem2 {
                shape_key: candidate.shape_key.clone(),
                x,
                y,
                width: candidate.width,
                height: candidate.height,
                rotated: candidate.rotated,
            };
            occupied.push((item.x, item.y, item.x + item.width, item.y + item.height));
            remaining[remaining_index].quantity -= BigInt::one();
            placements.push(item);
        }
    }

    placements
}

fn sorted_candidates(
    shapes: &[BottomLeftShape2],
    remaining: &[RemainingDemand2],
) -> Vec<PlacementCandidate2> {
    let mut candidates = Vec::new();
    for demand in remaining {
        if demand.quantity.sign() != Sign::Plus {
            continue;
        }
        let Some(shape) = shapes
            .iter()
            .rev()
            .find(|shape| shape.shape_key == demand.shape_key)
        else {
            continue;
        };

        candidates.push(PlacementCandidate2 {
            shape_key: shape.shape_key.clone(),
            width: shape.width,
            height: shape.height,
            rotated: false,
        });
        if shape.rotatable && shape.width != shape.height {
            candidates.push(PlacementCandidate2 {
                shape_key: shape.shape_key.clone(),
                width: shape.height,
                height: shape.width,
                rotated: true,
            });
        }
    }

    // CPython 通过反转输入、执行升序稳定排序、再反转结果实现 `reverse=True`；
    // 对不可比较的 NaN 键，该比较序列可观察，因此必须原样保留。
    // CPython implements `reverse=True` by reversing the input, running its
    // ascending stable sort, and reversing the result. That sequence is
    // observable for unordered NaN keys, so preserve it exactly.
    candidates.reverse();
    python_list_sort(&mut candidates);
    candidates.reverse();
    candidates
}

fn find_bottom_left_position(
    bin_width: f64,
    bin_height: f64,
    item_width: f64,
    item_height: f64,
    occupied: &[(f64, f64, f64, f64)],
) -> Option<(f64, f64)> {
    if item_width > bin_width || item_height > bin_height {
        return None;
    }

    let step = python_max(python_max(item_width, item_height) / 2.0, 1.0);
    let mut y = 0.0;
    while y + item_height <= bin_height + 1e-9 {
        let mut x = 0.0;
        while x + item_width <= bin_width + 1e-9 {
            if !overlaps(x, y, item_width, item_height, occupied) {
                return Some((x, y));
            }
            x += step;
        }
        y += step;
    }

    // 精细扫描 / Fine-grained scan
    y = 0.0;
    while y + item_height <= bin_height + 1e-9 {
        let mut x = 0.0;
        while x + item_width <= bin_width + 1e-9 {
            if !overlaps(x, y, item_width, item_height, occupied) {
                return Some((x, y));
            }
            x += 1.0;
        }
        y += 1.0;
    }

    None
}

fn overlaps(x: f64, y: f64, width: f64, height: f64, occupied: &[(f64, f64, f64, f64)]) -> bool {
    let new_right = x + width;
    let new_top = y + height;
    occupied.iter().any(|(left, bottom, right, top)| {
        x < *right && new_right > *left && y < *top && new_top > *bottom
    })
}

fn python_max(left: f64, right: f64) -> f64 {
    if right > left { right } else { left }
}

fn python_min(left: f64, right: f64) -> f64 {
    if right < left { right } else { left }
}

fn python_sum_floats(values: impl Iterator<Item = f64>) -> f64 {
    let mut values = values;
    let Some(mut total) = values.next() else {
        return 0.0;
    };
    let mut compensation = 0.0;
    for value in values {
        // CPython 3.13 的 `sum()` 使用 Neumaier 补偿求和。
        // CPython 3.13 `sum()` uses Neumaier compensated summation.
        let next = total + value;
        if total.abs() >= value.abs() {
            compensation += (total - next) + value;
        } else {
            compensation += (value - next) + total;
        }
        total = next;
    }
    if compensation != 0.0 && compensation.is_finite() {
        total += compensation;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demand(shape_key: &str, quantity: i64) -> BottomLeftDemand2 {
        BottomLeftDemand2 {
            shape_key: shape_key.into(),
            quantity: BigInt::from(quantity),
        }
    }

    fn shape(shape_key: &str, width: f64, height: f64, rotatable: bool) -> BottomLeftShape2 {
        BottomLeftShape2 {
            shape_key: shape_key.into(),
            width,
            height,
            rotatable,
        }
    }

    fn sheet() -> BottomLeftSheet2 {
        BottomLeftSheet2 {
            name: "S".into(),
            width: 10.0,
            height: 10.0,
        }
    }

    #[test]
    fn packs_exact_and_multiple_plans_in_plan_order() {
        let plans = BottomLeftCuttingPlanGenerator2.generate(
            &sheet(),
            &[shape("a", 10.0, 10.0, false)],
            &[demand("a", 2)],
        );

        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].plan_key, "S_plan_0");
        assert_eq!(plans[1].plan_key, "S_plan_1");
        assert_eq!(plans[0].items[0].shape_key, "a");
        assert_eq!(plans[0].waste_ratio, 0.0);
    }

    #[test]
    fn preserves_stable_equal_area_candidate_order() {
        let plans = BottomLeftCuttingPlanGenerator2.generate(
            &sheet(),
            &[shape("a", 2.0, 3.0, false), shape("b", 3.0, 2.0, false)],
            &[demand("a", 1), demand("b", 1)],
        );

        assert_eq!(
            plans[0]
                .items
                .iter()
                .map(|item| item.shape_key.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
    }

    #[test]
    fn rotation_is_tried_after_the_original_orientation() {
        let plans = BottomLeftCuttingPlanGenerator2.generate(
            &BottomLeftSheet2 {
                name: "S".into(),
                width: 100.0,
                height: 50.0,
            },
            &[shape("a", 20.0, 80.0, true)],
            &[demand("a", 1)],
        );

        assert_eq!(plans[0].items[0].width, 80.0);
        assert_eq!(plans[0].items[0].height, 20.0);
        assert!(plans[0].items[0].rotated);
    }

    #[test]
    fn duplicate_shape_keys_use_the_last_shape_and_missing_demands_stop() {
        let plans = BottomLeftCuttingPlanGenerator2.generate(
            &sheet(),
            &[shape("a", 99.0, 99.0, false), shape("a", 5.0, 5.0, false)],
            &[demand("a", 1), demand("missing", 1)],
        );

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].items.len(), 1);
        assert_eq!(plans[0].items[0].width, 5.0);
    }

    #[test]
    fn candidate_sort_preserves_cpython_reverse_order_with_nan_areas() {
        let shapes = (0..64)
            .map(|index| {
                shape(
                    &format!("{index:02}"),
                    if index % 7 == 3 {
                        f64::NAN
                    } else {
                        ((index * 13) % 11) as f64
                    },
                    1.0,
                    false,
                )
            })
            .collect::<Vec<_>>();
        let remaining = (0..64)
            .map(|index| RemainingDemand2 {
                shape_key: format!("{index:02}"),
                quantity: BigInt::from(1),
            })
            .collect::<Vec<_>>();

        let indexes = sorted_candidates(&shapes, &remaining)
            .into_iter()
            .map(|candidate| candidate.shape_key.parse::<usize>().unwrap())
            .collect::<Vec<_>>();

        assert_eq!(
            indexes,
            [
                3, 5, 10, 16, 17, 24, 27, 21, 32, 4, 15, 26, 9, 20, 14, 25, 8, 19, 30, 2, 13, 7,
                18, 1, 12, 23, 6, 0, 11, 22, 31, 29, 28, 38, 45, 49, 43, 37, 48, 42, 52, 54, 53,
                36, 58, 59, 60, 47, 41, 63, 35, 46, 57, 40, 51, 62, 34, 56, 39, 50, 61, 33, 44, 55,
            ]
        );
    }

    #[test]
    fn zero_and_negative_finite_dimensions_keep_legacy_placements() {
        let plans = BottomLeftCuttingPlanGenerator2.generate(
            &sheet(),
            &[
                shape("zero", 0.0, 2.0, false),
                shape("negative", -2.0, 2.0, false),
            ],
            &[demand("zero", 2), demand("negative", 1)],
        );

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].items.len(), 3);
        assert!(
            plans[0]
                .items
                .iter()
                .all(|item| item.x == 0.0 && item.y == 0.0)
        );
        assert_eq!(plans[0].waste_ratio, 1.0);
    }

    #[test]
    fn nan_geometry_produces_no_plans() {
        let plans = BottomLeftCuttingPlanGenerator2.generate(
            &sheet(),
            &[shape("a", f64::NAN, 2.0, false)],
            &[demand("a", 1)],
        );
        assert!(plans.is_empty());

        let plans = BottomLeftCuttingPlanGenerator2.generate(
            &BottomLeftSheet2 {
                name: "S".into(),
                width: f64::NAN,
                height: 10.0,
            },
            &[shape("a", 1.0, 2.0, false)],
            &[demand("a", 1)],
        );
        assert!(plans.is_empty());
    }
}
