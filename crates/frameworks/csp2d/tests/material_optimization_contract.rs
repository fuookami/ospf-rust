//! 材料优化 Rust 合同 / Material-optimization Rust contract

use num_bigint::BigInt;
use ospf_rust_framework_csp2d::domain::material::{
    MaterialOptimizationDemand2, MaterialOptimizationError, MaterialOptimizationShape2,
    MaterialOptimizationSheet2, MaterialOptimizer2,
};

fn demand(shape_key: &str, quantity: i64) -> MaterialOptimizationDemand2 {
    MaterialOptimizationDemand2 {
        shape_key: shape_key.into(),
        quantity: quantity as f64,
    }
}

fn shape(shape_key: &str, width: f64, height: f64, rotatable: bool) -> MaterialOptimizationShape2 {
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
fn effective_cost_selection_and_total_cost_ranking_keep_distinct_ordering() {
    let demands = [demand("s", 2)];
    let shapes = [shape("s", 1.0, 0.5, false)];
    let materials = [
        sheet("effective-cheaper", 1.0, 1.0, 3.0),
        sheet("total-cheaper", 2.0, 1.0, 2.0),
    ];
    let optimizer = MaterialOptimizer2;

    let best = optimizer
        .optimize(&demands, &shapes, &materials)
        .unwrap()
        .unwrap();
    assert_eq!(best.material_name, "effective-cheaper");
    assert_eq!(best.plan_count, BigInt::from(1));
    assert_eq!(best.total_cost, 3.0);

    let ranking = optimizer
        .rank_materials(&demands, &shapes, &materials)
        .unwrap();
    assert_eq!(
        ranking
            .iter()
            .map(|selection| selection.material_name.as_str())
            .collect::<Vec<_>>(),
        ["total-cheaper", "effective-cheaper"]
    );
}

#[test]
fn non_finite_and_negative_costs_keep_python_selection_semantics() {
    let demands = [demand("s", 1)];
    let shapes = [shape("s", 10.0, 10.0, true)];
    let optimizer = MaterialOptimizer2;

    let negative = optimizer
        .optimize(&demands, &shapes, &[sheet("negative", 100.0, 100.0, -1.0)])
        .unwrap()
        .unwrap();
    assert_eq!(negative.material_name, "negative");
    assert_eq!(negative.total_cost, -1.0);

    assert!(
        optimizer
            .optimize(&demands, &shapes, &[sheet("nan", 100.0, 100.0, f64::NAN)])
            .unwrap()
            .is_none()
    );
    assert!(
        optimizer
            .optimize(
                &demands,
                &shapes,
                &[sheet("infinity", 100.0, 100.0, f64::INFINITY)]
            )
            .unwrap()
            .is_none()
    );
    let ranking = optimizer
        .rank_materials(
            &demands,
            &shapes,
            &[
                sheet("nan", 100.0, 100.0, f64::NAN),
                sheet("infinity", 100.0, 100.0, f64::INFINITY),
            ],
        )
        .unwrap();
    assert_eq!(ranking.len(), 2);
}

#[test]
fn non_finite_area_ratio_is_reported_before_a_fallback() {
    let selection = MaterialOptimizer2
        .optimize(
            &[demand("s", 1)],
            &[shape("s", 10.0, 10.0, false)],
            &[sheet("nan-area", f64::NAN, 10.0, 1.0)],
        )
        .unwrap();
    assert!(selection.is_none());

    let error = MaterialOptimizer2
        .optimize(
            &[MaterialOptimizationDemand2 {
                shape_key: "s".into(),
                quantity: f64::NAN,
            }],
            &[shape("s", 10.0, 10.0, false)],
            &[sheet("sheet", 100.0, 100.0, 1.0)],
        )
        .unwrap_err();
    assert!(matches!(
        error,
        MaterialOptimizationError::NonFinitePlanCount { ratio } if ratio.is_nan()
    ));
}
