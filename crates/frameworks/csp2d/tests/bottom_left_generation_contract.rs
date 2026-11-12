//! 左下切割方案生成合同 / Bottom-left cutting-plan generation contract
//!
//! 冻结 Python `CuttingPlanGenerator.generate_guillotine` 的真实输出，包括候选顺序、
//! 坐标、旋转、方案编号、浪费率和浮点扫描边界。
//! Freeze the real outputs of Python `CuttingPlanGenerator.generate_guillotine`, including
//! candidate order, coordinates, rotation, plan numbering, waste ratios and floating scan bounds.

use num_bigint::BigInt;
use ospf_rust_framework_csp2d::{
    BottomLeftCuttingPlanGenerator2, BottomLeftDemand2, BottomLeftShape2, BottomLeftSheet2,
    GeneratedCuttingItem2, GeneratedCuttingPlan2,
};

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

fn sheet(name: &str, width: f64, height: f64) -> BottomLeftSheet2 {
    BottomLeftSheet2 {
        name: name.into(),
        width,
        height,
    }
}

fn item(shape_key: &str, x: f64, y: f64, rotated: bool) -> GeneratedCuttingItem2 {
    GeneratedCuttingItem2 {
        shape_key: shape_key.into(),
        x,
        y,
        width: if shape_key == "a" { 2.0 } else { 3.0 },
        height: if shape_key == "a" { 3.0 } else { 2.0 },
        rotated,
    }
}

fn plan(
    plan_key: &str,
    material_key: &str,
    items: Vec<GeneratedCuttingItem2>,
    waste_ratio: f64,
) -> GeneratedCuttingPlan2 {
    GeneratedCuttingPlan2 {
        plan_key: plan_key.into(),
        material_key: material_key.into(),
        items,
        waste_ratio,
    }
}

#[test]
fn equal_area_candidates_keep_first_shape_and_fill_bottom_left() {
    let plans = BottomLeftCuttingPlanGenerator2.generate(
        &sheet("S", 10.0, 10.0),
        &[shape("a", 2.0, 3.0, false), shape("b", 3.0, 2.0, false)],
        &[demand("a", 4), demand("b", 4)],
    );

    assert_eq!(
        plans,
        [plan(
            "S_plan_0",
            "S",
            vec![
                item("a", 0.0, 0.0, false),
                item("a", 3.0, 0.0, false),
                item("a", 6.0, 0.0, false),
                item("a", 0.0, 3.0, false),
                item("b", 3.0, 3.0, false),
                item("b", 6.0, 3.0, false),
                item("b", 0.0, 6.0, false),
                item("b", 3.0, 6.0, false),
            ],
            0.52,
        )]
    );
}

#[test]
fn stable_original_orientation_wins_before_rotation() {
    let plans = BottomLeftCuttingPlanGenerator2.generate(
        &sheet("S", 10.0, 10.0),
        &[shape("a", 2.0, 3.0, true)],
        &[demand("a", 5)],
    );

    assert_eq!(plans.len(), 1);
    assert_eq!(
        plans[0].items,
        [
            GeneratedCuttingItem2 {
                shape_key: "a".into(),
                x: 0.0,
                y: 0.0,
                width: 2.0,
                height: 3.0,
                rotated: false,
            },
            GeneratedCuttingItem2 {
                shape_key: "a".into(),
                x: 3.0,
                y: 0.0,
                width: 2.0,
                height: 3.0,
                rotated: false,
            },
            GeneratedCuttingItem2 {
                shape_key: "a".into(),
                x: 6.0,
                y: 0.0,
                width: 2.0,
                height: 3.0,
                rotated: false,
            },
            GeneratedCuttingItem2 {
                shape_key: "a".into(),
                x: 0.0,
                y: 3.0,
                width: 2.0,
                height: 3.0,
                rotated: false,
            },
            GeneratedCuttingItem2 {
                shape_key: "a".into(),
                x: 3.0,
                y: 3.0,
                width: 2.0,
                height: 3.0,
                rotated: false,
            },
        ]
    );
    assert_eq!(plans[0].waste_ratio, 0.7);
}

#[test]
fn duplicate_demands_and_last_shape_snapshot_match_python() {
    let plans = BottomLeftCuttingPlanGenerator2.generate(
        &sheet("S", 10.0, 10.0),
        &[
            shape("a", 99.0, 99.0, false),
            shape("a", 5.0, 5.0, false),
            shape("unused", 1.0, 1.0, false),
        ],
        &[demand("a", 2), demand("a", 1), demand("missing", 1)],
    );

    assert_eq!(plans.len(), 1);
    assert_eq!(
        plans[0]
            .items
            .iter()
            .map(|item| (item.x, item.y))
            .collect::<Vec<_>>(),
        [(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)]
    );
    assert_eq!(plans[0].waste_ratio, 0.25);
}

#[test]
fn floating_scan_and_plan_numbering_match_python_bit_for_bit() {
    let plans = BottomLeftCuttingPlanGenerator2.generate(
        &sheet("S", 10.2, 10.4),
        &[shape("a", 3.7, 2.6, false)],
        &[demand("a", 8)],
    );

    assert_eq!(plans.len(), 2);
    assert_eq!(plans[0].plan_key, "S_plan_0");
    assert_eq!(plans[1].plan_key, "S_plan_1");
    assert_eq!(
        plans[0]
            .items
            .iter()
            .map(|item| (item.x, item.y))
            .collect::<Vec<_>>(),
        [
            (0.0, 0.0),
            (3.7, 0.0),
            (0.0, 3.7),
            (3.7, 3.7),
            (0.0, 7.4),
            (3.7, 7.4),
        ]
    );
    assert_eq!(
        plans[0].waste_ratio.to_bits(),
        0.455_882_352_941_176_4_f64.to_bits()
    );
    assert_eq!(
        plans[1].waste_ratio.to_bits(),
        0.818_627_450_980_392_1_f64.to_bits()
    );
}

#[test]
fn nan_and_infinite_geometry_do_not_create_a_fallback_plan() {
    let nan_shape = BottomLeftCuttingPlanGenerator2.generate(
        &sheet("S", 10.0, 10.0),
        &[shape("a", f64::NAN, 2.0, false)],
        &[demand("a", 1)],
    );
    assert!(nan_shape.is_empty());

    let infinite_shape = BottomLeftCuttingPlanGenerator2.generate(
        &sheet("S", 10.0, 10.0),
        &[shape("a", f64::INFINITY, 2.0, false)],
        &[demand("a", 1)],
    );
    assert!(infinite_shape.is_empty());

    let nan_sheet = BottomLeftCuttingPlanGenerator2.generate(
        &sheet("S", f64::NAN, 10.0),
        &[shape("a", 1.0, 2.0, false)],
        &[demand("a", 1)],
    );
    assert!(nan_sheet.is_empty());
}
