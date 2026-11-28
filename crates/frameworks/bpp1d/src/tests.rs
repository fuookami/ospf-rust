use crate::domain::*;
use num_rational::BigRational;
use num_traits::One;
use ospf_rust_core::error::{ModelError, Result};
use ospf_rust_core::model::flatten::Linear;
use ospf_rust_core::model::{MetaModel, SubObjective};
use ospf_rust_core::variable::{Binary, VariableType};
use ospf_rust_framework_bpp::infrastructure::{
    RuntimePackingValueAdapter, SameUnitPackingValueAdapter,
};
use ospf_rust_quantities::quantity::Quantity;
use ospf_rust_quantities::unit::{CTUnit, Kilogram, Meter};
use std::collections::{BTreeMap, BTreeSet};

fn problem() -> PackingProblem<f64, Meter, Kilogram> {
    PackingProblem {
        items: vec![
            Item {
                id: "a".into(),
                length: Quantity::new_ct(4.0),
                weight: Quantity::new_ct(3.0),
                amount: 2,
                materials: BTreeMap::from([("steel".into(), 2)]),
            },
            Item {
                id: "b".into(),
                length: Quantity::new_ct(2.0),
                weight: Quantity::new_ct(1.0),
                amount: 2,
                materials: BTreeMap::new(),
            },
        ],
        bin_types: vec![BinType {
            id: "box".into(),
            length: Quantity::new_ct(7.0),
            max_weight: Quantity::new_ct(5.0),
            cost: 2.0,
            inventory: Some(2),
        }],
        spacing: Quantity::new_ct(1.0),
        length_unit: Meter,
        weight_unit: Kilogram,
        objective: PackingObjective::BinCount,
    }
}

fn context() -> PackingContext<f64, Meter, Kilogram> {
    PackingContext::new(
        problem(),
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap()
}

fn pattern(amounts: &[(&str, u64)]) -> PackingPattern {
    PackingPattern {
        bin_type_id: "box".into(),
        amounts: amounts
            .iter()
            .map(|(id, count)| (id.to_string(), *count))
            .collect(),
    }
}

#[test]
fn performance_b10_pattern_reference_preserves_order_budgets_and_policy_errors() {
    struct RecordingPolicy {
        calls: std::cell::RefCell<Vec<PackingPattern>>,
        fail_at: usize,
    }
    impl PatternPolicy for RecordingPolicy {
        fn accept(&self, pattern: &PackingPattern) -> Result<bool> {
            let mut calls = self.calls.borrow_mut();
            calls.push(pattern.clone());
            if calls.len() == self.fail_at {
                return Err(ModelError::InvalidConstraint("recorded failure".into()).into());
            }
            Ok(pattern.amounts.values().sum::<u64>() % 2 == 1)
        }
    }
    for case in 0..12 {
        let mut input = problem();
        input.spacing.value = (case % 3) as f64 * 0.5;
        input.items[0].amount = (case % 4) as u64;
        input.items[1].id = "中文-β".into();
        for index in 0..case % 4 {
            input.items.push(Item {
                id: format!("extra_{index}"),
                amount: (index + 1) as u64,
                length: Quantity::new_ct(1.0),
                ..input.items[1].clone()
            });
        }
        input.bin_types[0].length.value = 3.0 + case as f64;
        let mut other = input.bin_types[0].clone();
        other.id = "other".into();
        other.inventory = Some(if case % 2 == 0 { 0 } else { 1 });
        input.bin_types.push(other);
        if case == 11 {
            input.items.clear();
        }
        let packing = PackingContext::new(
            input,
            &SameUnitPackingValueAdapter,
            &SameUnitPackingValueAdapter,
        )
        .unwrap();
        for max_nodes in [0, 1, 2, 3, 7, 16, 1000] {
            for max_patterns in [0, 1, 2, 1000] {
                for fail_at in [1, 3, usize::MAX] {
                    let make_policy = || RecordingPolicy {
                        calls: Default::default(),
                        fail_at,
                    };
                    let expected_policy = make_policy();
                    let actual_policy = make_policy();
                    let config = PatternGenerationConfig {
                        max_patterns,
                        max_nodes,
                    };
                    let expected = packing.generate_patterns_reference(config, &expected_policy);
                    let actual = packing.generate_patterns(config, &actual_policy);
                    assert_eq!(
                        format!("{actual:?}"),
                        format!("{expected:?}"),
                        "case={case}"
                    );
                    assert_eq!(
                        *actual_policy.calls.borrow(),
                        *expected_policy.calls.borrow()
                    );
                }
            }
        }
    }
}

#[test]
fn pattern_generation_keeps_checked_arithmetic_before_skip_branch() {
    let mut input = problem();
    input.items[0].length.value = f64::MAX;
    input.items[0].weight.value = 0.0;
    input.items[1].length.value = f64::MAX;
    input.items[1].weight.value = 0.0;
    input.bin_types[0].length.value = f64::MAX;
    input.spacing.value = 0.0;
    let packing = PackingContext::new(
        input,
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    for max_nodes in 1..16 {
        let config = PatternGenerationConfig {
            max_nodes,
            max_patterns: 100,
        };
        assert_eq!(
            format!(
                "{:?}",
                packing.generate_patterns(config, &AcceptAllPatterns)
            ),
            format!(
                "{:?}",
                packing.generate_patterns_reference(config, &AcceptAllPatterns)
            )
        );
    }
}

#[test]
#[ignore = "manual release timing; run with --ignored --nocapture --test-threads=1"]
fn performance_b10_pattern_generation() {
    for count in [4, 8, 12] {
        let mut input = problem();
        let item = input.items[0].clone();
        input.items = (0..count)
            .map(|i| Item {
                id: format!("item_{i:03}_long_business_id"),
                length: Quantity::new_ct(1.0),
                weight: Quantity::new_ct(1.0),
                amount: 2,
                ..item.clone()
            })
            .collect();
        input.bin_types[0].length.value = 12.0;
        input.bin_types[0].max_weight.value = 12.0;
        input.spacing.value = 0.0;
        let packing = PackingContext::new(
            input,
            &SameUnitPackingValueAdapter,
            &SameUnitPackingValueAdapter,
        )
        .unwrap();
        let config = PatternGenerationConfig {
            max_patterns: 100_000,
            max_nodes: 200_000,
        };
        for sample in 0..5 {
            for reference in if sample % 2 == 0 {
                [true, false]
            } else {
                [false, true]
            } {
                let started = std::time::Instant::now();
                let result = if reference {
                    packing.generate_patterns_reference(
                        std::hint::black_box(config),
                        &AcceptAllPatterns,
                    )
                } else {
                    packing.generate_patterns(std::hint::black_box(config), &AcceptAllPatterns)
                }
                .unwrap();
                let elapsed = started.elapsed();
                eprintln!(
                    "pattern_generation count={count} reference={reference} sample={sample} elapsed={elapsed:?} nodes={} patterns={} complete={}",
                    result.visited_nodes,
                    result.patterns.len(),
                    result.complete
                );
                std::hint::black_box(result);
            }
        }
    }
}

#[test]
fn spacing_has_no_trailing_gap_and_patterns_keep_identity() {
    let packing = context();
    packing
        .validate_pattern(&pattern(&[("a", 1), ("b", 1)]))
        .unwrap();
    assert!(packing.validate_pattern(&pattern(&[("a", 2)])).is_err());
    assert!(packing.validate_pattern(&pattern(&[("a", 0)])).is_err());
    assert!(
        packing
            .validate_pattern(&pattern(&[("unknown", 1)]))
            .is_err()
    );
    assert!(packing.validate_pattern(&pattern(&[])).is_err());
    let mut over = problem();
    over.bin_types[0].max_weight.value = 3.0;
    let packing = PackingContext::new(
        over,
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    assert!(
        packing
            .validate_pattern(&pattern(&[("a", 1), ("b", 1)]))
            .is_err()
    );
    assert_ne!(pattern(&[("a", 1)]).key(), pattern(&[("b", 1)]).key());
}

#[test]
fn validation_rejects_nonfinite_duplicate_and_negative_input() {
    for case in 0..5 {
        let mut input = problem();
        match case {
            0 => input.spacing.value = f64::NAN,
            1 => input.items[0].length.value = 0.0,
            2 => input.items[0].weight.value = -1.0,
            3 => input.bin_types[0].cost = f64::INFINITY,
            _ => input.items[1].id = input.items[0].id.clone(),
        }
        assert!(
            PackingContext::new(
                input,
                &SameUnitPackingValueAdapter,
                &SameUnitPackingValueAdapter
            )
            .is_err()
        );
    }
}

fn float_witness_context(items: [(&str, f64, f64); 3]) -> PackingContext<f64, Meter, Kilogram> {
    PackingContext::new(
        PackingProblem {
            items: items
                .into_iter()
                .map(|(id, length, weight)| Item {
                    id: id.into(),
                    length: Quantity::new_ct(length),
                    weight: Quantity::new_ct(weight),
                    amount: 1,
                    materials: BTreeMap::new(),
                })
                .collect(),
            bin_types: vec![BinType {
                id: "box".into(),
                length: Quantity::new_ct(0.33),
                max_weight: Quantity::new_ct(1.0),
                cost: 1.0,
                inventory: None,
            }],
            spacing: Quantity::new_ct(0.0),
            length_unit: Meter,
            weight_unit: Kilogram,
            objective: PackingObjective::BinCount,
        },
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap()
}

fn exact_binary(value: f64) -> BigRational {
    BigRational::from_float(value).unwrap()
}

fn rational_float_witness_context(
    items: [(&str, f64, f64); 3],
) -> PackingContext<BigRational, Meter, Kilogram> {
    PackingContext::new(
        PackingProblem {
            items: items
                .into_iter()
                .map(|(id, length, weight)| Item {
                    id: id.into(),
                    length: Quantity::new_ct(exact_binary(length)),
                    weight: Quantity::new_ct(exact_binary(weight)),
                    amount: 1,
                    materials: BTreeMap::new(),
                })
                .collect(),
            bin_types: vec![BinType {
                id: "box".into(),
                length: Quantity::new_ct(exact_binary(0.33)),
                max_weight: Quantity::new_ct(exact_binary(1.0)),
                cost: exact_binary(1.0),
                inventory: None,
            }],
            spacing: Quantity::new_ct(exact_binary(0.0)),
            length_unit: Meter,
            weight_unit: Kilogram,
            objective: PackingObjective::BinCount,
        },
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap()
}

#[test]
fn float64_candidates_and_placements_use_exact_binary_capacity() {
    let order = [("a", 0.1, 0.1), ("b", 0.03, 0.1), ("c", 0.2, 0.1)];
    let reordered = [order[0], order[2], order[1]];
    let expected = BTreeSet::from([
        pattern(&[("a", 1)]),
        pattern(&[("b", 1)]),
        pattern(&[("c", 1)]),
        pattern(&[("a", 1), ("b", 1)]),
        pattern(&[("a", 1), ("c", 1)]),
        pattern(&[("b", 1), ("c", 1)]),
        pattern(&[("a", 1), ("b", 1), ("c", 1)]),
    ]);
    for items in [order, reordered] {
        let packing = float_witness_context(items);
        let generated = packing
            .generate_patterns(Default::default(), &AcceptAllPatterns)
            .unwrap();
        assert!(generated.complete);
        assert_eq!(
            generated.patterns.into_iter().collect::<BTreeSet<_>>(),
            expected
        );
        let all = pattern(&[("a", 1), ("b", 1), ("c", 1)]);
        packing.validate_pattern(&all).unwrap();
        for best_fit in [false, true] {
            assert!(
                packing
                    .initial_patterns(best_fit, 3, &AcceptAllPatterns)
                    .unwrap()
                    .contains(&all)
            );
        }
        let result = packing.pack(&BTreeMap::from([(all, 1)]), 3).unwrap();
        assert_eq!(result.plans.len(), 1);
        assert_eq!(
            result.plans[0]
                .placements
                .iter()
                .map(|placement| placement.start.value)
                .collect::<Vec<_>>(),
            [0.0, 0.1, 0.13]
        );
        assert_eq!(result.total_length.value, 0.33);
        assert_eq!(result.packed_length.value, 0.33);
        assert_eq!(result.objective, 1.0);
    }
}

#[test]
fn float64_capacity_checks_never_round_away_length_or_weight_excess() {
    let packing = PackingContext::new(
        PackingProblem {
            items: vec![
                Item {
                    id: "a".into(),
                    length: Quantity::new_ct(1e16),
                    weight: Quantity::new_ct(0.1),
                    amount: 1,
                    materials: BTreeMap::new(),
                },
                Item {
                    id: "b".into(),
                    length: Quantity::new_ct(1.0),
                    weight: Quantity::new_ct(1e16),
                    amount: 1,
                    materials: BTreeMap::new(),
                },
            ],
            bin_types: vec![BinType {
                id: "box".into(),
                length: Quantity::new_ct(1e16),
                max_weight: Quantity::new_ct(1e16),
                cost: 1.0,
                inventory: None,
            }],
            spacing: Quantity::new_ct(0.0),
            length_unit: Meter,
            weight_unit: Kilogram,
            objective: PackingObjective::BinCount,
        },
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    let combined = pattern(&[("a", 1), ("b", 1)]);
    assert!(packing.validate_pattern(&combined).is_err());
    let generated = packing
        .generate_patterns(Default::default(), &AcceptAllPatterns)
        .unwrap();
    assert!(generated.complete);
    assert!(!generated.patterns.contains(&combined));
    for best_fit in [false, true] {
        assert!(
            !packing
                .initial_patterns(best_fit, 2, &AcceptAllPatterns)
                .unwrap()
                .contains(&combined)
        );
    }
    assert!(packing.pack(&BTreeMap::from([(combined, 1)]), 2).is_err());

    let packing = PackingContext::new(
        PackingProblem {
            items: [("a", 0.4), ("b", 0.1), ("c", 0.1)]
                .into_iter()
                .map(|(id, length)| Item {
                    id: id.into(),
                    length: Quantity::new_ct(length),
                    weight: Quantity::new_ct(0.0),
                    amount: 1,
                    materials: BTreeMap::new(),
                })
                .collect(),
            bin_types: vec![BinType {
                id: "box".into(),
                length: Quantity::new_ct(0.6),
                max_weight: Quantity::new_ct(0.0),
                cost: 1.0,
                inventory: None,
            }],
            spacing: Quantity::new_ct(0.0),
            length_unit: Meter,
            weight_unit: Kilogram,
            objective: PackingObjective::BinCount,
        },
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    let combined = pattern(&[("a", 1), ("b", 1), ("c", 1)]);
    assert!(packing.validate_pattern(&combined).is_err());
    assert!(
        !packing
            .generate_patterns(Default::default(), &AcceptAllPatterns)
            .unwrap()
            .patterns
            .contains(&combined)
    );
}

#[test]
fn float64_unrepresentable_coordinates_and_objective_totals_fail_explicitly() {
    let packing = float_witness_context([("a", 0.1, 0.1), ("b", 0.2, 0.1), ("c", 0.03, 0.1)]);
    let all = pattern(&[("a", 1), ("b", 1), ("c", 1)]);
    packing.validate_pattern(&all).unwrap();
    let reordered = packing.pack(&BTreeMap::from([(all, 1)]), 3).unwrap();
    assert_eq!(
        reordered.plans[0]
            .placements
            .iter()
            .map(|placement| placement.start.value)
            .collect::<Vec<_>>(),
        [0.0, 0.03, 0.13]
    );

    let packing = PackingContext::new(
        PackingProblem {
            items: [("a", 0.35), ("b", 0.62), ("c", 0.68), ("d", 0.62)]
                .into_iter()
                .map(|(id, length)| Item {
                    id: id.into(),
                    length: Quantity::new_ct(length),
                    weight: Quantity::new_ct(0.0),
                    amount: 1,
                    materials: BTreeMap::new(),
                })
                .collect(),
            bin_types: vec![BinType {
                id: "box".into(),
                length: Quantity::new_ct(2.27),
                max_weight: Quantity::new_ct(0.0),
                cost: 1.0,
                inventory: None,
            }],
            spacing: Quantity::new_ct(0.0),
            length_unit: Meter,
            weight_unit: Kilogram,
            objective: PackingObjective::BinCount,
        },
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    let all = pattern(&[("a", 1), ("b", 1), ("c", 1), ("d", 1)]);
    packing.validate_pattern(&all).unwrap();
    let coordinate_error = packing
        .pack(&BTreeMap::from([(all, 1)]), 4)
        .unwrap_err()
        .to_string();
    assert!(coordinate_error.contains("losslessly"));

    let mut cost_problem = problem();
    cost_problem.items = vec![Item {
        id: "a".into(),
        length: Quantity::new_ct(1.0),
        weight: Quantity::new_ct(0.0),
        amount: 3,
        materials: BTreeMap::new(),
    }];
    cost_problem.bin_types[0].length.value = 1.0;
    cost_problem.bin_types[0].max_weight.value = 0.0;
    cost_problem.bin_types[0].cost = 0.1;
    cost_problem.bin_types[0].inventory = None;
    cost_problem.spacing.value = 0.0;
    cost_problem.objective = PackingObjective::Cost;
    let packing = PackingContext::new(
        cost_problem,
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    let objective_error = packing
        .pack(&BTreeMap::from([(pattern(&[("a", 1)]), 3)]), 3)
        .unwrap_err()
        .to_string();
    assert!(objective_error.contains("losslessly"));
}

#[test]
fn enumeration_is_complete_only_when_every_node_is_exhausted() {
    let packing = context();
    let result = packing
        .generate_patterns(PatternGenerationConfig::default(), &AcceptAllPatterns)
        .unwrap();
    assert!(result.complete);
    assert!(result.visited_nodes > 0);
    assert_eq!(
        result.patterns.into_iter().collect::<BTreeSet<_>>(),
        BTreeSet::from([
            pattern(&[("a", 1)]),
            pattern(&[("b", 1)]),
            pattern(&[("b", 2)]),
            pattern(&[("a", 1), ("b", 1)]),
        ])
    );
    let result = packing
        .generate_patterns(
            PatternGenerationConfig {
                max_nodes: 2,
                max_patterns: 100,
            },
            &AcceptAllPatterns,
        )
        .unwrap();
    assert!(!result.complete);
    assert_eq!(result.visited_nodes, 2);
    let result = packing
        .generate_patterns(
            PatternGenerationConfig {
                max_nodes: 100,
                max_patterns: 1,
            },
            &AcceptAllPatterns,
        )
        .unwrap();
    assert!(!result.complete);
    assert_eq!(result.patterns.len(), 1);
    assert!(
        packing
            .generate_patterns(
                PatternGenerationConfig {
                    max_nodes: 0,
                    max_patterns: 1
                },
                &AcceptAllPatterns
            )
            .is_err()
    );
}

#[test]
fn policies_propagate_errors_and_zero_stock_yields_no_candidates() {
    struct FailedPolicy;
    impl PatternPolicy for FailedPolicy {
        fn accept(&self, _: &PackingPattern) -> Result<bool> {
            Err(ModelError::InvalidConstraint("policy failed".into()).into())
        }
    }
    assert!(
        context()
            .generate_patterns(PatternGenerationConfig::default(), &FailedPolicy)
            .is_err()
    );
    assert!(
        context()
            .initial_patterns(false, 100, &FailedPolicy)
            .is_err()
    );
    let mut input = problem();
    input.bin_types[0].inventory = Some(0);
    let packing = PackingContext::new(
        input,
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    let result = packing
        .generate_patterns(PatternGenerationConfig::default(), &AcceptAllPatterns)
        .unwrap();
    assert!(result.complete);
    assert!(result.patterns.is_empty());
    assert!(
        packing
            .initial_patterns(true, 100, &AcceptAllPatterns)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn ffd_and_bfd_seeds_are_valid_and_bounded_but_not_completeness_proofs() {
    for best_fit in [false, true] {
        let packing = context();
        let seeds = packing
            .initial_patterns(best_fit, 4, &AcceptAllPatterns)
            .unwrap();
        assert!(seeds.contains(&pattern(&[("a", 1), ("b", 1)])));
        for seed in seeds {
            packing.validate_pattern(&seed).unwrap();
        }
        assert!(
            packing
                .initial_patterns(best_fit, 3, &AcceptAllPatterns)
                .is_err()
        );
    }
}

#[test]
fn packing_verifies_demands_inventory_materials_and_exact_coordinates() {
    let packing = context();
    let usages = BTreeMap::from([(pattern(&[("a", 1), ("b", 1)]), 2)]);
    let result = packing.pack(&usages, 4).unwrap();
    assert_eq!(result.plans.len(), 2);
    assert_eq!(result.plans[0].placements[1].start.value, 5.0);
    assert_eq!(result.materials["steel"], 4);
    assert_eq!(result.total_length.value, 14.0);
    assert_eq!(result.packed_length.value, 12.0);
    assert_eq!(result.free_intervals.len(), 2);
    assert_eq!(result.free_intervals[0].length.value, 1.0);
    assert_eq!(result.objective, 2.0);
    assert!(packing.pack(&usages, 3).is_err());
    assert!(
        packing
            .verify_usages(&BTreeMap::from([(pattern(&[("a", 1)]), 2)]))
            .is_err()
    );
    for case in 0..4 {
        let mut plans = result.plans.clone();
        match case {
            0 => plans[0].placements[1].start.value = 4.5,
            1 => plans[0].placements[0].length.value = 1.0,
            2 => plans[1].bin_id = plans[0].bin_id.clone(),
            _ => plans[0].placements[0].start.value = f64::NAN,
        }
        assert!(packing.verify_plans(plans).is_err());
    }
}

#[test]
fn all_registration_stages_share_rows_objective_and_full_pool() {
    let packing = context();
    let pool = packing
        .generate_patterns(Default::default(), &AcceptAllPatterns)
        .unwrap()
        .patterns;
    for stage in [
        PackingModelStage::Milp,
        PackingModelStage::Lp,
        PackingModelStage::FinalMilp,
    ] {
        let assignment =
            PatternAssignmentContext::new(packing.clone(), pool.clone(), stage, NoPatternExtension)
                .unwrap();
        let snapshot = assignment.model().linear_model_snapshot().unwrap();
        assert_eq!(snapshot.variables.len(), 4);
        assert_eq!(snapshot.rows.len(), 3);
        assert_eq!(snapshot.objective.len(), 4);
        assert!(
            snapshot
                .variables
                .iter()
                .all(|state| state.var_type.is_integer() == (stage != PackingModelStage::Lp))
        );
        let final_master = assignment.final_master().unwrap();
        assert_eq!(final_master.patterns(), assignment.patterns());
        assert_ne!(
            final_master.model().model_identity(),
            assignment.model().model_identity()
        );
    }
}

#[derive(Clone)]
struct Extension {
    fail_after_columns: usize,
}

impl PatternModelingExtension<f64, Meter, Kilogram> for Extension {
    fn register(
        &self,
        model: &mut MetaModel,
        _: &PackingContext<f64, Meter, Kilogram>,
        aggregation: &PatternAggregation<f64>,
        _: PackingModelStage,
    ) -> Result<()> {
        let helper = model.register_auto_variable::<Binary>("extension_helper")?;
        model.add_le_constraint(&[(helper, 1.0)], 0.0, "extension_limit")?;
        model.add_sub_objective(SubObjective::minimize(
            Linear::new(vec![], 7.0),
            "extension_cost",
        ));
        if aggregation.variables.len() > self.fail_after_columns {
            return Err(ModelError::InvalidConstraint("late extension failure".into()).into());
        }
        Ok(())
    }
}

#[test]
fn extension_helpers_relax_for_lp_restore_for_final_and_validate_on_extraction() {
    let pool = vec![pattern(&[("a", 1), ("b", 1)])];
    let extension = Extension {
        fail_after_columns: usize::MAX,
    };
    let lp = PatternAssignmentContext::new(
        context(),
        pool.clone(),
        PackingModelStage::Lp,
        extension.clone(),
    )
    .unwrap();
    assert!(
        lp.model()
            .linear_model_snapshot()
            .unwrap()
            .variables
            .iter()
            .all(|state| state.var_type == VariableType::Continuous)
    );
    let final_master = lp.final_master().unwrap();
    let snapshot = final_master.model().linear_model_snapshot().unwrap();
    assert_eq!(snapshot.variables[1].var_type, VariableType::Binary);
    assert_eq!(snapshot.objective_constant, 7.0);
    let solution = final_master.extract_solution(&[2.0, 0.0], &1e-8).unwrap();
    assert_eq!(solution.usages[&pool[0]], 2);
    assert!(final_master.extract_solution(&[2.0, 1.0], &1e-8).is_err());
    assert!(final_master.extract_solution(&[2.0], &1e-8).is_err());
    assert!(lp.extract_solution(&[2.0, 0.0], &1e-8).is_err());
}

#[derive(Clone)]
struct CancellingObjective;

impl PatternModelingExtension<f64, Meter, Kilogram> for CancellingObjective {
    fn register(
        &self,
        model: &mut MetaModel,
        _: &PackingContext<f64, Meter, Kilogram>,
        _: &PatternAggregation<f64>,
        _: PackingModelStage,
    ) -> Result<()> {
        use ospf_rust_core::model::flatten::LinearMonomial;
        use ospf_rust_core::variable::{Continuous, VariableRange};
        let mut terms = Vec::new();
        for (index, coefficient) in [1e16, -1.0, -1e16].into_iter().enumerate() {
            let variable = model.register_auto_variable_with_range::<Continuous>(
                &format!("objective_aux_{index}"),
                VariableRange::bounded(1.0, 1.0),
            )?;
            terms.push(LinearMonomial::new(coefficient, variable));
        }
        model.add_sub_objective(SubObjective::minimize(
            Linear::new(terms, 7.0),
            "cancelling",
        ));
        Ok(())
    }
}

#[test]
fn application_accepts_exact_cancelling_extension_objective() {
    use crate::application::Bpp1dMilp;
    use ospf_rust_core::solver::{
        ProblemStatus, SolveFingerprints, SolveHandle, SolveProof, SolveReport, SolveSolution,
        TerminationReason, linear_model_fingerprint, linear_model_mapping,
    };
    let mut input = problem();
    input.items.truncate(1);
    input.items[0].length.value = 7.0;
    input.items[0].amount = 1;
    input.objective = PackingObjective::Cost;
    let packing = PackingContext::new(
        input,
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    let result = Bpp1dMilp::solve_with_extension(
        packing,
        CancellingObjective,
        &AcceptAllPatterns,
        Default::default(),
        &SolveHandle::new(),
        |model, _, _| {
            assert_eq!(model.num_variables(), 4);
            let mut solution = SolveSolution::vector(vec![1.0; 4]);
            solution.objective_value = Some(8.0);
            SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
                .solution(solution)
                .proof(SolveProof::optimality())
                .model_mapping(Some(linear_model_mapping(model)?))
                .fingerprints(SolveFingerprints {
                    model: Some(linear_model_fingerprint(model)?),
                    ..Default::default()
                })
                .build()
        },
    )
    .unwrap();
    assert!(result.packing.is_some());
    assert_eq!(result.report.solution.unwrap().objective_value, Some(8.0));
    assert!(!result.globally_optimal);
}

#[test]
fn column_batch_and_extension_failure_leave_old_model_pool_and_indices_intact() {
    let seed = pattern(&[("a", 1)]);
    let mut assignment = PatternAssignmentContext::new(
        context(),
        vec![seed.clone()],
        PackingModelStage::Milp,
        Extension {
            fail_after_columns: 1,
        },
    )
    .unwrap();
    let before = assignment.model().linear_model_snapshot().unwrap();
    assert!(
        assignment
            .add_columns(vec![pattern(&[("b", 1)]), pattern(&[("unknown", 1)])])
            .is_err()
    );
    assert_eq!(assignment.model().linear_model_snapshot().unwrap(), before);
    assert!(assignment.add_columns(vec![pattern(&[("b", 1)])]).is_err());
    assert_eq!(assignment.model().linear_model_snapshot().unwrap(), before);
    assert_eq!(assignment.patterns(), &BTreeSet::from([seed.clone()]));
    assignment.remove_columns(&BTreeSet::from([seed])).unwrap();
    assert_eq!(assignment.model().num_tokens(), 1);
    assert!(assignment.patterns().is_empty());
}

#[test]
fn fractional_and_nonfinite_solution_values_never_become_pattern_usages() {
    let assignment = PatternAssignmentContext::new(
        context(),
        vec![pattern(&[("a", 1), ("b", 1)])],
        PackingModelStage::Milp,
        NoPatternExtension,
    )
    .unwrap();
    assert_eq!(
        assignment
            .extract_solution(&[1.999999999], &1e-8)
            .unwrap()
            .usages
            .values()
            .next(),
        Some(&2)
    );
    for value in [1.5, f64::NAN, f64::INFINITY, -1.0] {
        assert!(assignment.extract_solution(&[value], &1e-8).is_err());
    }
    assert!(assignment.extract_solution(&[2.0], &0.5).is_err());
}

#[test]
fn high_precision_capacities_never_pass_through_f64() {
    use bigdecimal::BigDecimal;
    use std::str::FromStr;
    let tiny = BigDecimal::from_str("0.00000000000000000000000000001").unwrap();
    let one = BigDecimal::one();
    let input = PackingProblem {
        items: vec![Item {
            id: "a".into(),
            length: Quantity::<_, Meter>::new_ct(one.clone() + tiny),
            weight: Quantity::<_, Kilogram>::new_ct(one.clone()),
            amount: 1,
            materials: BTreeMap::new(),
        }],
        bin_types: vec![BinType {
            id: "box".into(),
            length: Quantity::new_ct(one.clone()),
            max_weight: Quantity::new_ct(one.clone()),
            cost: one.clone(),
            inventory: None,
        }],
        spacing: Quantity::new_ct(BigDecimal::from(0)),
        length_unit: Meter,
        weight_unit: Kilogram,
        objective: PackingObjective::Cost,
    };
    let packing = PackingContext::new(
        input,
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    assert!(packing.validate_pattern(&pattern(&[("a", 1)])).is_err());
    assert!(
        packing
            .generate_patterns(Default::default(), &AcceptAllPatterns)
            .unwrap()
            .patterns
            .is_empty()
    );
    use num_rational::BigRational;
    let one = BigRational::one();
    let half = one.clone() / BigRational::from_integer(2.into());
    let input = PackingProblem {
        items: vec![Item {
            id: "a".into(),
            length: Quantity::<_, Meter>::new_ct(half),
            weight: Quantity::<_, Kilogram>::new_ct(one.clone()),
            amount: 2,
            materials: BTreeMap::new(),
        }],
        bin_types: vec![BinType {
            id: "box".into(),
            length: Quantity::new_ct(one.clone()),
            max_weight: Quantity::new_ct(one.clone() + one.clone()),
            cost: one,
            inventory: None,
        }],
        spacing: Quantity::new_ct(BigRational::from_integer(0.into())),
        length_unit: Meter,
        weight_unit: Kilogram,
        objective: PackingObjective::BinCount,
    };
    let packing = PackingContext::new(
        input,
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    let assignment = PatternAssignmentContext::new(
        packing.clone(),
        vec![pattern(&[("a", 2)])],
        PackingModelStage::Milp,
        NoPatternExtension,
    )
    .unwrap();
    assert_eq!(
        assignment
            .extract_solution(&[BigRational::one()], &BigRational::from_integer(0.into()))
            .unwrap()
            .usages[&pattern(&[("a", 2)])],
        1
    );
    assert_eq!(
        packing
            .pack(&BTreeMap::from([(pattern(&[("a", 2)]), 1)]), 2)
            .unwrap()
            .packed_length
            .value,
        BigRational::one()
    );
}

#[test]
fn runtime_mixed_units_are_normalized_explicitly() {
    use ospf_rust_quantities::unit::Centimeter;
    let meter = Meter::INSTANT;
    let centimeter = Centimeter::INSTANT;
    let kilogram = Kilogram::INSTANT;
    let input = PackingProblem {
        items: vec![Item {
            id: "a".into(),
            length: Quantity::new(50.0, centimeter.clone()),
            weight: Quantity::new(1.0, kilogram.clone()),
            amount: 2,
            materials: BTreeMap::new(),
        }],
        bin_types: vec![BinType {
            id: "box".into(),
            length: Quantity::new(1.0, meter.clone()),
            max_weight: Quantity::new(2.0, kilogram.clone()),
            cost: 1.0,
            inventory: None,
        }],
        spacing: Quantity::new(0.0, meter.clone()),
        length_unit: meter.clone(),
        weight_unit: kilogram.clone(),
        objective: PackingObjective::BinCount,
    };
    assert!(
        PackingContext::new(
            input.clone(),
            &SameUnitPackingValueAdapter,
            &SameUnitPackingValueAdapter
        )
        .is_err()
    );
    let packing = PackingContext::new(
        input,
        &RuntimePackingValueAdapter,
        &RuntimePackingValueAdapter,
    )
    .unwrap();
    assert_eq!(packing.problem().items[0].length.value, 0.5);
    packing.validate_pattern(&pattern(&[("a", 2)])).unwrap();
}

#[test]
fn csv_closed_schema_quotes_counts_and_native_parser_are_strict() {
    use crate::infrastructure::{PackingCsvOptions, load_packing_csv};
    let load = |items: &str, bins: &str| {
        load_packing_csv(
            items,
            bins,
            PackingCsvOptions {
                length_unit: Meter,
                weight_unit: Kilogram,
                spacing: Quantity::new_ct(0.0),
                objective: PackingObjective::BinCount,
            },
            |text| {
                text.parse::<f64>()
                    .map_err(|_| ModelError::InvalidConstraint("number".into()).into())
            },
            &SameUnitPackingValueAdapter,
            &SameUnitPackingValueAdapter,
        )
    };
    let bins = "id,length,max_weight,cost,inventory\r\nbox,10,10,1,";
    let packing = load("\u{feff}id,length,weight,amount\r\n\"a,b\",4,2,2", bins).unwrap();
    assert_eq!(packing.problem().items[0].id, "a,b");
    assert_eq!(packing.problem().bin_types[0].inventory, None);
    for text in [
        "id,length,weight,amount\na,4,2,+1",
        "id,length,weight,amount\na,4,2,-1",
        "id,length,weight,amount\na,4,2,18446744073709551616",
        "id,length,weight,amount\n\"a,4,2,1",
        "id,length,weight,amount\n\"a\"x,4,2,1",
        "id,length,weight,amount\na,4,2,1,extra",
        "id,length,weight,length\na,4,2,1",
        "id,length,weight,amount\na,NaN,2,1",
        "id,length,weight,amount\na,4,2,1\na,4,2,1",
    ] {
        assert!(load(text, bins).is_err(), "{text}");
    }
    use bigdecimal::BigDecimal;
    use std::str::FromStr;
    let precise = load_packing_csv(
        "id,length,weight,amount\na,1.00000000000000000000000000001,0,1",
        "id,length,max_weight,cost,inventory\nbox,1,1,1,",
        PackingCsvOptions {
            length_unit: Meter,
            weight_unit: Kilogram,
            spacing: Quantity::new_ct(BigDecimal::from(0)),
            objective: PackingObjective::BinCount,
        },
        |text| {
            BigDecimal::from_str(text)
                .map_err(|_| ModelError::InvalidConstraint("decimal".into()).into())
        },
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    assert!(precise.validate_pattern(&pattern(&[("a", 1)])).is_err());
}

#[test]
fn tail_preserves_prefix_coordinates_and_subtracts_demand_and_stock() {
    let packing = context();
    let current = packing
        .pack(&BTreeMap::from([(pattern(&[("a", 1), ("b", 1)]), 2)]), 4)
        .unwrap();
    let result = packing
        .optimize_tail(
            &current,
            1,
            |local| {
                assert_eq!(local.problem().items[0].amount, 1);
                assert_eq!(local.problem().items[1].amount, 1);
                assert_eq!(local.problem().bin_types[0].inventory, Some(1));
                Ok(local
                    .pack(&BTreeMap::from([(pattern(&[("a", 1), ("b", 1)]), 1)]), 2)?
                    .plans)
            },
            |complete| {
                assert_eq!(complete.plans.len(), 2);
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(result.plans[0].bin_id, current.plans[0].bin_id);
    assert_eq!(
        result.plans[0].placements[1].start.value,
        current.plans[0].placements[1].start.value
    );
    assert_ne!(result.plans[0].bin_id, result.plans[1].bin_id);
    let mut forged = current.clone();
    forged.plans[0].placements[1].start.value = 0.0;
    assert!(
        packing
            .optimize_tail(
                &forged,
                1,
                |_| panic!("invalid current must not be solved"),
                |_| Ok(())
            )
            .is_err()
    );
    assert!(
        packing
            .optimize_tail(&current, 0, |_| unreachable!(), |_| Ok(()))
            .is_err()
    );
    assert!(
        packing
            .optimize_tail(
                &current,
                1,
                |local| {
                    Ok(local
                        .pack(&BTreeMap::from([(pattern(&[("a", 1), ("b", 1)]), 1)]), 2)?
                        .plans)
                },
                |complete| {
                    assert_eq!(complete.plans.len(), 2);
                    Err(ModelError::InvalidConstraint("global acceptance veto".into()).into())
                }
            )
            .is_err()
    );
    packing.verify_plans(current.plans.clone()).unwrap();
}

#[test]
fn kpi_and_render_revalidate_actual_plans_and_keep_display_conversion_explicit() {
    use crate::infrastructure::PackingRendererAdapter;
    let packing = context();
    let mut result = packing
        .pack(&BTreeMap::from([(pattern(&[("a", 1), ("b", 1)]), 2)]), 4)
        .unwrap();
    result.packed_length.value = 999.0;
    let kpi = packing.kpi(&result).unwrap();
    assert_eq!(kpi.bin_count, 2);
    assert_eq!(kpi.item_count, 4);
    assert_eq!(kpi.cost, 4.0);
    assert_eq!(kpi.remnant_length.value, 0.0);
    assert_eq!(kpi.utilization, 12.0 / 14.0);
    let schema = PackingRendererAdapter::to_schema(
        &packing,
        &result,
        &Meter,
        &SameUnitPackingValueAdapter,
        |value| Ok(*value),
    )
    .unwrap();
    assert_eq!(schema.bins.len(), 2);
    assert_eq!(schema.bins[0].items[1].start, 5.0);
    assert_eq!(schema.utilization, 12.0 / 14.0);
    assert!(
        PackingRendererAdapter::to_schema(
            &packing,
            &result,
            &Meter,
            &SameUnitPackingValueAdapter,
            |_| Ok(f64::NAN)
        )
        .is_err()
    );
    result.plans[0].placements[0].length.value = 1.0;
    assert!(packing.kpi(&result).is_err());
    assert!(
        PackingRendererAdapter::to_schema(
            &packing,
            &result,
            &Meter,
            &SameUnitPackingValueAdapter,
            |value| Ok(*value)
        )
        .is_err()
    );
}

#[test]
fn one_dimensional_loading_adapter_uses_shared_nontransitive_conflicts_and_spaces() {
    use ospf_rust_framework_bpp::{
        DiscreteLoadingProblem, LoadingInterval, LoadingPosition, PositionConflict,
    };
    let intervals = [
        ("a", "main", 0.0, 2.0),
        ("b", "main", 1.0, 3.0),
        ("c", "main", 2.0, 4.0),
        ("other", "lower", 0.0, 3.0),
    ]
    .into_iter()
    .map(|(id, space, start, end)| LoadingInterval {
        id: id.into(),
        space_id: space.into(),
        start: Quantity::<_, Meter>::new_ct(start),
        end: Quantity::new_ct(end),
    })
    .collect::<Vec<_>>();
    let problem = DiscreteLoadingProblem {
        items: vec![],
        positions: ["a", "b", "c", "other"]
            .into_iter()
            .map(|id| LoadingPosition {
                id: id.into(),
                max_count: 1,
                max_weight: Quantity::<_, Kilogram>::new_ct(1.0),
                fixed_occupied: false,
                enabled: true,
            })
            .collect(),
        allowed_assignments: BTreeSet::new(),
        conflicts: BTreeSet::new(),
        layout_groups: vec![],
        weight_unit: Kilogram,
    };
    let context = Bpp1dDiscreteLoading::context(
        problem.clone(),
        &intervals,
        &Meter,
        &SameUnitPackingValueAdapter,
        &SameUnitPackingValueAdapter,
    )
    .unwrap();
    assert_eq!(
        context.conflict_index().edges(),
        &BTreeSet::from([
            PositionConflict::new("a", "b"),
            PositionConflict::new("b", "c")
        ])
    );
    assert!(context.problem().layout_groups.is_empty());
    assert!(
        Bpp1dDiscreteLoading::context(
            problem,
            &intervals[..1],
            &Meter,
            &SameUnitPackingValueAdapter,
            &SameUnitPackingValueAdapter
        )
        .is_err()
    );
}

mod application {
    use super::*;
    use crate::application::*;
    use ospf_rust_core::model::LinearObjectiveEvaluationFlt64;
    use ospf_rust_core::model::intermediate::LinearTriadModel;
    use ospf_rust_core::solver::audit::linear_model_mapping;
    use ospf_rust_core::solver::cancellation::{CancellationOrigin, SolveHandle};
    use ospf_rust_core::solver::fingerprint::linear_model_fingerprint;
    use ospf_rust_core::solver::{
        ProblemStatus, SolveFingerprints, SolveProof, SolveReport, SolveSolution, TerminationReason,
    };
    use std::time::Duration;

    fn certified_report(model: &LinearTriadModel, values: Vec<f64>) -> Result<SolveReport<f64>> {
        let mut solution = SolveSolution::vector(values);
        solution.objective_value = Some(
            LinearObjectiveEvaluationFlt64::new(
                solution.values.iter().copied().zip(model.c.iter().copied()),
                model.objective_constant,
            )?
            .total_value()?,
        );
        if !model.has_integer_variables() {
            let mut dual = vec![0.0; model.num_constraints()];
            // 本夹具两个需求等式的 GE 拆行。 / GE split rows of this fixture's two demand equalities.
            dual[1] = -0.5;
            dual[3] = -0.5;
            solution.dual_solution = Some(dual);
        }
        SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(model)?),
                ..Default::default()
            })
            .model_mapping(Some(linear_model_mapping(model)?))
            .build()
    }

    fn ab_solution(model: &LinearTriadModel) -> Vec<f64> {
        let mut values = vec![0.0; model.num_variables()];
        let index = (0..model.num_variables())
            .find(|index| {
                model.basic.A.rows[0].entries.contains(&(*index, 1.0))
                    && model.basic.A.rows[2].entries.contains(&(*index, 1.0))
            })
            .unwrap();
        values[index] = 2.0;
        values
    }

    #[test]
    fn ordinary_milp_checks_actual_report_and_candidate_completeness() {
        let solved = Bpp1dMilp::solve(
            context(),
            Default::default(),
            &SolveHandle::new(),
            |model, remaining, _| {
                assert!(remaining > Duration::ZERO && remaining <= Duration::from_secs(60));
                assert!(model.has_integer_variables());
                certified_report(model, ab_solution(model))
            },
        )
        .unwrap();
        assert!(solved.candidate_complete);
        assert!(solved.globally_optimal);
        assert!(!solved.globally_infeasible);
        assert_eq!(solved.packing.unwrap().plans.len(), 2);
        assert_eq!(solved.column_count, 4);
    }

    #[test]
    fn positive_reported_gap_blocks_global_optimality_with_a_verified_report() {
        let solved = Bpp1dMilp::solve(
            context(),
            Default::default(),
            &SolveHandle::new(),
            |model, _, _| {
                let mut report = certified_report(model, ab_solution(model))?;
                report.statistics.best_bound_value = Some(1.0);
                report.statistics.absolute_gap = Some(1.0);
                report.statistics.relative_gap = Some(0.5);
                report.validate()?;
                Ok(report)
            },
        )
        .unwrap();

        assert!(solved.report.is_optimal());
        assert!(solved.candidate_complete);
        assert!(solved.packing.is_some());
        assert!(solved.validation_error.is_none());
        assert_eq!(solved.report.statistics.absolute_gap, Some(1.0));
        assert_eq!(solved.report.statistics.relative_gap, Some(0.5));
        assert!(!solved.globally_optimal);
    }

    #[test]
    fn nonbinary_native_domain_fails_at_strict_backend_boundary_without_fallback() {
        let third = BigRational::new(1.into(), 3.into());
        let packing = PackingContext::new(
            PackingProblem {
                items: vec![Item {
                    id: "third".into(),
                    length: Quantity::new_ct(third.clone()),
                    weight: Quantity::new_ct(BigRational::from_integer(0.into())),
                    amount: 1,
                    materials: BTreeMap::new(),
                }],
                bin_types: vec![BinType {
                    id: "box".into(),
                    length: Quantity::new_ct(BigRational::from_integer(1.into())),
                    max_weight: Quantity::new_ct(BigRational::from_integer(1.into())),
                    cost: third.clone(),
                    inventory: None,
                }],
                spacing: Quantity::new_ct(BigRational::from_integer(0.into())),
                length_unit: Meter,
                weight_unit: Kilogram,
                objective: PackingObjective::Cost,
            },
            &SameUnitPackingValueAdapter,
            &SameUnitPackingValueAdapter,
        )
        .unwrap();
        let mut backend_started = false;
        assert!(
            Bpp1dMilp::solve(
                packing,
                Default::default(),
                &SolveHandle::new(),
                |_, _, _| {
                    backend_started = true;
                    panic!("strict conversion must fail before the backend starts")
                },
            )
            .is_err()
        );
        assert!(!backend_started);
    }

    #[test]
    fn cg_verifies_lp_duals_and_final_uses_full_pool_not_only_active_columns() {
        let mut calls = 0;
        let solved = Bpp1dColumnGeneration::solve(
            context(),
            Default::default(),
            &SolveHandle::new(),
            |model, _, _| {
                calls += 1;
                assert_eq!(model.num_variables(), 4);
                if calls == 1 {
                    assert!(!model.has_integer_variables());
                } else {
                    assert!(model.has_integer_variables());
                }
                certified_report(model, ab_solution(model))
            },
        )
        .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(solved.pricing_iterations, 1);
        assert!(solved.pricing_converged);
        assert!(solved.globally_optimal);
        assert_eq!(solved.column_count, 4);
        assert_eq!(solved.patterns.len(), solved.column_count);
        assert_eq!(solved.model_objective, Some(2.0));
        assert!(solved.final_model_identity.is_some());
        assert_eq!(
            solved
                .pattern_usages
                .as_ref()
                .unwrap()
                .values()
                .copied()
                .sum::<u64>(),
            2
        );
        assert!(solved.validation_error.is_none());
    }

    #[test]
    fn cg_validation_failure_keeps_report_pool_and_exact_objective() {
        let solved = Bpp1dColumnGeneration::solve(
            context(),
            Default::default(),
            &SolveHandle::new(),
            |model, _, _| {
                let mut report = certified_report(model, ab_solution(model))?;
                if model.has_integer_variables() {
                    report.solution.as_mut().unwrap().objective_value = Some(99.0);
                }
                Ok(report)
            },
        )
        .unwrap();
        assert!(solved.report.is_optimal());
        assert!(solved.packing.is_some());
        assert!(solved.validation_error.is_some());
        assert!(!solved.patterns.is_empty());
        assert!(solved.final_model_identity.is_some());
        assert_eq!(solved.model_objective, Some(2.0));
        assert!(solved.pattern_usages.is_some());
        assert!(!solved.globally_optimal);
    }

    #[test]
    fn incomplete_candidates_keep_candidate_model_optimality_scoped_to_that_model() {
        let solved = Bpp1dColumnGeneration::solve(
            context(),
            Bpp1dSolveConfig {
                generation: PatternGenerationConfig {
                    max_nodes: 1,
                    ..Default::default()
                },
                ..Default::default()
            },
            &SolveHandle::new(),
            |model, _, _| certified_report(model, ab_solution(model)),
        )
        .unwrap();
        assert!(solved.report.is_optimal());
        assert!(solved.packing.is_some());
        assert!(!solved.candidate_complete);
        assert!(!solved.globally_optimal);
        assert!(!solved.globally_infeasible);
    }

    #[test]
    fn invalid_lp_proof_or_duals_never_reach_final_or_claim_convergence() {
        for case in 0..4 {
            let mut calls = 0;
            assert!(
                Bpp1dColumnGeneration::solve(
                    context(),
                    Default::default(),
                    &SolveHandle::new(),
                    |model, _, _| {
                        calls += 1;
                        let mut report = certified_report(model, ab_solution(model))?;
                        match case {
                            0 => report.model_mapping = None,
                            1 => report.proof = None,
                            2 => {
                                report
                                    .solution
                                    .as_mut()
                                    .unwrap()
                                    .dual_solution
                                    .as_mut()
                                    .unwrap()[1] = -9.0
                            }
                            _ => report
                                .solution
                                .as_mut()
                                .unwrap()
                                .dual_solution
                                .as_mut()
                                .unwrap()
                                .clear(),
                        }
                        Ok(report)
                    }
                )
                .is_err()
            );
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn zero_budget_and_cancellation_do_not_launch_a_backend() {
        let config = Bpp1dSolveConfig {
            time_limit: Duration::ZERO,
            ..Default::default()
        };
        let solved = Bpp1dMilp::solve(context(), config, &SolveHandle::new(), |_, _, _| {
            panic!("no budget")
        })
        .unwrap();
        assert_eq!(
            solved.report.termination_reason,
            TerminationReason::TimeLimit
        );
        let handle = SolveHandle::new();
        handle.cancel(CancellationOrigin::User);
        let solved =
            Bpp1dColumnGeneration::solve(context(), Default::default(), &handle, |_, _, _| {
                panic!("cancelled")
            })
            .unwrap();
        assert_eq!(
            solved.report.termination_reason,
            TerminationReason::Cancelled
        );
        assert!(solved.patterns.is_empty());
        assert_eq!(solved.column_count, 0);
        assert!(solved.final_model_identity.is_none());
        assert!(solved.model_objective.is_none());
        let mut calls = 0;
        let handle = SolveHandle::new();
        let solved = Bpp1dColumnGeneration::solve(
            context(),
            Default::default(),
            &handle,
            |model, _, handle| {
                calls += 1;
                handle.cancel(CancellationOrigin::User);
                certified_report(model, ab_solution(model))
            },
        )
        .unwrap();
        assert_eq!(calls, 1);
        assert!(solved.packing.is_none());
        assert!(!solved.pricing_converged);
    }

    #[test]
    fn column_generation_uses_policy_without_an_extension() {
        struct FailedPolicy;
        impl PatternPolicy for FailedPolicy {
            fn accept(&self, _: &PackingPattern) -> Result<bool> {
                Err(ModelError::InvalidConstraint("policy failed".into()).into())
            }
        }
        assert!(
            Bpp1dColumnGeneration::solve_with_policy(
                context(),
                &FailedPolicy,
                Default::default(),
                &SolveHandle::new(),
                |_, _, _| panic!("policy failure must stop before the backend"),
            )
            .is_err()
        );
    }

    #[test]
    fn progress_cancellation_does_not_require_a_complete_child_report() {
        for cancel_at in 1..=2 {
            let handle = SolveHandle::new();
            let mut calls = 0;
            let solved = Bpp1dColumnGeneration::solve(
                context(),
                Default::default(),
                &handle,
                |model, _, handle| {
                    calls += 1;
                    if calls == cancel_at {
                        handle.cancel(CancellationOrigin::User);
                        return SolveReport::builder(
                            ProblemStatus::Unknown,
                            TerminationReason::Cancelled,
                        )
                        .build();
                    }
                    certified_report(model, ab_solution(model))
                },
            )
            .unwrap();
            assert_eq!(
                solved.report.termination_reason,
                TerminationReason::Cancelled
            );
            assert_eq!(calls, cancel_at);
            assert!(solved.patterns.is_empty());
            assert_eq!(solved.column_count, 0);
            assert!(solved.final_model_identity.is_none());
        }
    }

    #[test]
    fn cancellation_during_candidate_search_stops_before_seeds_and_backend() {
        struct CancellingPolicy<'a>(&'a SolveHandle);

        impl PatternPolicy for CancellingPolicy<'_> {
            fn accept(&self, _: &PackingPattern) -> Result<bool> {
                self.0.cancel(CancellationOrigin::User);
                Ok(true)
            }
        }

        let handle = SolveHandle::new();
        let solved = Bpp1dColumnGeneration::solve_with_policy(
            context(),
            &CancellingPolicy(&handle),
            Default::default(),
            &handle,
            |_, _, _| panic!("cancelled search must not launch a backend"),
        )
        .unwrap();
        assert_eq!(
            solved.report.termination_reason,
            TerminationReason::Cancelled
        );
        assert!(solved.patterns.is_empty());
        assert_eq!(solved.column_count, 0);
        assert!(solved.final_model_identity.is_none());
    }

    #[test]
    fn time_limit_during_candidate_search_stops_before_backend() {
        let config = Bpp1dSolveConfig {
            time_limit: Duration::from_nanos(1),
            ..Default::default()
        };
        let solved =
            Bpp1dColumnGeneration::solve(context(), config, &SolveHandle::new(), |_, _, _| {
                panic!("expired search must not launch a backend")
            })
            .unwrap();
        assert_eq!(
            solved.report.termination_reason,
            TerminationReason::TimeLimit
        );
        assert!(solved.patterns.is_empty());
        assert_eq!(solved.column_count, 0);
        assert!(solved.final_model_identity.is_none());
    }

    #[test]
    fn inventory_infeasible_seed_lp_goes_to_full_final_without_convergence() {
        let mut calls = 0;
        let solved = Bpp1dColumnGeneration::solve(
            context(),
            Default::default(),
            &SolveHandle::new(),
            |model, _, _| {
                calls += 1;
                if !model.has_integer_variables() {
                    // 此夹具仅测试报告终态分支，不构成原生不可行证据。 / This fixture tests the report branch, not native infeasibility evidence.
                    SolveReport::builder(ProblemStatus::Infeasible, TerminationReason::Completed)
                        .proof(SolveProof::infeasibility())
                        .fingerprints(SolveFingerprints {
                            model: Some(linear_model_fingerprint(model)?),
                            ..Default::default()
                        })
                        .model_mapping(Some(linear_model_mapping(model)?))
                        .build()
                } else {
                    certified_report(model, ab_solution(model))
                }
            },
        )
        .unwrap();
        assert_eq!(calls, 2);
        assert!(!solved.pricing_converged);
        assert_eq!(solved.pricing_iterations, 0);
        assert!(solved.packing.is_some());
    }

    #[test]
    fn custom_extension_is_validated_but_not_promoted_to_global_optimality() {
        let solved = Bpp1dMilp::solve_with_extension(
            context(),
            Extension {
                fail_after_columns: usize::MAX,
            },
            &AcceptAllPatterns,
            Default::default(),
            &SolveHandle::new(),
            |model, _, _| certified_report(model, ab_solution(model)),
        )
        .unwrap();
        assert!(solved.report.is_optimal());
        assert!(solved.packing.is_some());
        assert!(!solved.globally_optimal);
        let invalid = Bpp1dMilp::solve(
            context(),
            Default::default(),
            &SolveHandle::new(),
            |model, _, _| {
                let mut report = certified_report(model, ab_solution(model))?;
                report.solution.as_mut().unwrap().objective_value = Some(99.0);
                Ok(report)
            },
        )
        .unwrap();
        assert!(invalid.report.is_optimal());
        assert!(invalid.packing.is_some());
        assert!(invalid.validation_error.is_some());
        assert_eq!(invalid.model_objective, Some(2.0));
        assert!(!invalid.globally_optimal);
    }
}

#[cfg(any(
    feature = "scip",
    feature = "gurobi10",
    feature = "gurobi11",
    feature = "gurobi12"
))]
mod native {
    use super::*;
    use crate::application::*;
    use ospf_rust_core::model::intermediate::LinearTriadModel;
    use ospf_rust_core::solver::{
        LinearSolver, SolveHandle, SolveOptions, SolveReport, TerminationReason,
    };
    use std::time::Duration;

    fn verify_backend(solver: &dyn LinearSolver) {
        let solve = |model: &LinearTriadModel,
                     remaining: Duration,
                     handle: &SolveHandle|
         -> Result<SolveReport<f64>> {
            solver.solve_linear_report_with_options(
                model,
                &SolveOptions {
                    time_limit: Some(remaining),
                    cancellation_handle: Some(handle),
                    ..Default::default()
                },
            )
        };
        let ordinary =
            Bpp1dMilp::solve(context(), Default::default(), &SolveHandle::new(), solve).unwrap();
        assert!(ordinary.globally_optimal);
        assert_eq!(ordinary.packing.unwrap().plans.len(), 2);
        let cg =
            Bpp1dColumnGeneration::solve(context(), Default::default(), &SolveHandle::new(), solve)
                .unwrap();
        assert!(cg.globally_optimal);
        assert!(cg.pricing_converged);
        assert!(cg.pricing_iterations > 0);

        // FFD/BFD 均需三个箱，但完整池存在两个箱方案。 / FFD/BFD both need three bins, but the complete pool admits two.
        let mut input = problem();
        input.items = [
            ("six", 6.0, 1),
            ("five", 5.0, 1),
            ("three", 3.0, 1),
            ("two", 2.0, 3),
        ]
        .into_iter()
        .map(|(id, length, amount)| Item {
            id: id.into(),
            length: Quantity::new_ct(length),
            weight: Quantity::new_ct(0.0),
            amount,
            materials: BTreeMap::new(),
        })
        .collect();
        input.spacing.value = 0.0;
        input.bin_types[0].length.value = 10.0;
        input.bin_types[0].inventory = Some(2);
        let packing = PackingContext::new(
            input,
            &SameUnitPackingValueAdapter,
            &SameUnitPackingValueAdapter,
        )
        .unwrap();
        let cg =
            Bpp1dColumnGeneration::solve(packing, Default::default(), &SolveHandle::new(), solve)
                .unwrap();
        assert_eq!(cg.packing.unwrap().plans.len(), 2);
        assert!(!cg.pricing_converged);
        assert_eq!(cg.pricing_iterations, 0);
        assert!(cg.globally_optimal);
    }

    fn verify_float_exact_backend(solver: &dyn LinearSolver) {
        let packing = float_witness_context([("a", 0.1, 0.1), ("c", 0.2, 0.1), ("b", 0.03, 0.1)]);
        let ordinary = Bpp1dMilp::solve(
            packing.clone(),
            Default::default(),
            &SolveHandle::new(),
            |model, remaining, handle| {
                solver.solve_linear_report_with_options(
                    model,
                    &SolveOptions {
                        time_limit: Some(remaining),
                        cancellation_handle: Some(handle),
                        ..Default::default()
                    },
                )
            },
        )
        .unwrap();
        assert!(ordinary.candidate_complete);
        assert!(ordinary.globally_optimal);
        assert_eq!(ordinary.column_count, 7);
        let packed = ordinary.packing.unwrap();
        assert_eq!(packed.plans.len(), 1);
        assert_eq!(
            packed.plans[0]
                .placements
                .iter()
                .map(|placement| placement.start.value)
                .collect::<Vec<_>>(),
            [0.0, 0.1, 0.13]
        );
        assert_eq!(packed.objective, 1.0);

        let column_generation = Bpp1dColumnGeneration::solve(
            packing,
            Default::default(),
            &SolveHandle::new(),
            |model, remaining, handle| {
                solver.solve_linear_report_with_options(
                    model,
                    &SolveOptions {
                        time_limit: Some(remaining),
                        cancellation_handle: Some(handle),
                        ..Default::default()
                    },
                )
            },
        )
        .unwrap();
        assert!(column_generation.candidate_complete);
        assert!(column_generation.globally_optimal);
        assert_eq!(column_generation.column_count, 7);
        assert_eq!(column_generation.packing.unwrap().plans.len(), 1);

        let rational_packing =
            rational_float_witness_context([("a", 0.1, 0.1), ("c", 0.2, 0.1), ("b", 0.03, 0.1)]);
        let rational = Bpp1dMilp::solve(
            rational_packing.clone(),
            Default::default(),
            &SolveHandle::new(),
            |model, remaining, handle| {
                solver.solve_linear_report_with_options(
                    model,
                    &SolveOptions {
                        time_limit: Some(remaining),
                        cancellation_handle: Some(handle),
                        ..Default::default()
                    },
                )
            },
        )
        .unwrap();
        assert!(rational.candidate_complete);
        assert!(rational.globally_optimal);
        let rational_packed = rational.packing.unwrap();
        assert_eq!(rational_packed.plans.len(), 1);
        assert_eq!(
            rational_packed.plans[0]
                .placements
                .iter()
                .map(|placement| placement.start.value.clone())
                .collect::<Vec<_>>(),
            [0.0, 0.1, 0.13].map(exact_binary)
        );
        assert_eq!(rational_packed.objective, exact_binary(1.0));

        let rational_cg = Bpp1dColumnGeneration::solve(
            rational_packing,
            Default::default(),
            &SolveHandle::new(),
            |model, remaining, handle| {
                solver.solve_linear_report_with_options(
                    model,
                    &SolveOptions {
                        time_limit: Some(remaining),
                        cancellation_handle: Some(handle),
                        ..Default::default()
                    },
                )
            },
        )
        .unwrap();
        assert!(rational_cg.candidate_complete);
        assert!(rational_cg.globally_optimal);
        assert_eq!(rational_cg.column_count, 7);
        assert_eq!(rational_cg.packing.unwrap().plans.len(), 1);
    }

    #[cfg(feature = "scip")]
    #[test]
    fn scip_native_milp_optimal_lp_duals_and_inventory_seed_recovery() {
        use ospf_rust_core_plugin_scip::{SCIPConfig, SCIPSolver};
        let solver = SCIPSolver::with_config(
            SCIPConfig::new()
                .with_lp_subproblem_defaults()
                .with_output(false),
        );
        verify_backend(&solver);
        verify_float_exact_backend(&solver);
    }

    #[cfg(any(feature = "gurobi10", feature = "gurobi11", feature = "gurobi12"))]
    #[test]
    fn gurobi_native_milp_optimal_lp_duals_and_inventory_seed_recovery() {
        use ospf_rust_core_plugin_gurobi::{GurobiConfig, GurobiSolver};
        let solver = GurobiSolver::with_config(GurobiConfig::new().with_output(false));
        verify_backend(&solver);
        let exact =
            GurobiSolver::with_config(GurobiConfig::new().with_mip_gap(0.0).with_output(false));
        verify_float_exact_backend(&exact);
    }

    #[cfg(any(feature = "gurobi10", feature = "gurobi11", feature = "gurobi12"))]
    #[test]
    fn gurobi_default_gap_does_not_promote_an_incumbent_to_global_optimality() {
        use ospf_rust_core_plugin_gurobi::{GurobiConfig, GurobiSolver};

        let lengths = [
            32.0, 32.0, 22.0, 29.0, 25.0, 43.0, 38.0, 42.0, 44.0, 22.0, 27.0, 47.0,
        ];
        let mut input = problem();
        input.items = lengths
            .into_iter()
            .enumerate()
            .map(|(index, length)| Item {
                id: format!("item_{index}"),
                length: Quantity::new_ct(length),
                weight: Quantity::new_ct(1.0),
                amount: 1,
                materials: BTreeMap::new(),
            })
            .collect();
        input.items.push(Item {
            id: "oversize".into(),
            length: Quantity::new_ct(101.0),
            weight: Quantity::new_ct(0.0),
            amount: 1,
            materials: BTreeMap::new(),
        });
        input.bin_types = vec![
            BinType {
                id: "cheap".into(),
                length: Quantity::new_ct(100.0),
                max_weight: Quantity::new_ct(12.0),
                cost: 1.0,
                inventory: None,
            },
            BinType {
                id: "expensive".into(),
                length: Quantity::new_ct(101.0),
                max_weight: Quantity::new_ct(0.0),
                cost: 1_000_000_000.0,
                inventory: Some(1),
            },
        ];
        input.spacing = Quantity::new_ct(0.0);
        input.objective = PackingObjective::Cost;
        let packing = PackingContext::new(
            input,
            &SameUnitPackingValueAdapter,
            &SameUnitPackingValueAdapter,
        )
        .unwrap();
        let solver = GurobiSolver::with_config(GurobiConfig::new().with_output(false));
        let solve = |model: &LinearTriadModel,
                     remaining: Duration,
                     handle: &SolveHandle|
         -> Result<SolveReport<f64>> {
            solver.solve_linear_report_with_options(
                model,
                &SolveOptions {
                    time_limit: Some(remaining),
                    cancellation_handle: Some(handle),
                    ..Default::default()
                },
            )
        };

        let approximate = Bpp1dMilp::solve(
            packing.clone(),
            Default::default(),
            &SolveHandle::new(),
            solve,
        )
        .unwrap();
        assert!(approximate.packing.is_some());
        assert!(approximate.candidate_complete);
        assert_eq!(
            approximate.report.termination_reason,
            TerminationReason::GapLimit
        );
        assert!(!approximate.report.is_optimal());
        assert!(!approximate.globally_optimal);

        let exact_solver =
            GurobiSolver::with_config(GurobiConfig::new().with_mip_gap(0.0).with_output(false));
        let exact = Bpp1dMilp::solve(
            packing,
            Default::default(),
            &SolveHandle::new(),
            |model, remaining, handle| {
                exact_solver.solve_linear_report_with_options(
                    model,
                    &SolveOptions {
                        time_limit: Some(remaining),
                        cancellation_handle: Some(handle),
                        ..Default::default()
                    },
                )
            },
        )
        .unwrap();
        assert!(exact.report.is_optimal());
        assert!(exact.globally_optimal);
        let exact_packing = exact.packing.unwrap();
        assert_eq!(exact_packing.plans.len(), 6);
        assert_eq!(
            exact_packing.objective, 1_000_000_005.0,
            "the exact run must recover five cheap bins plus the required oversize bin"
        );
    }
}
