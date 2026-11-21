//! 从 Gantt 实际后端解重建的精确证书合同。 / Exact-certificate contracts reconstructed from actual Gantt backend solutions.

#[cfg(test)]
mod tests {
    use num_rational::BigRational;
    use num_traits::{Signed, ToPrimitive};
    use ospf_rust_core::model::intermediate::LinearTriadModel;
    use ospf_rust_core::model::{
        ConstraintRelation, LinearModelSnapshot, LinearObjectiveInput, MetaModel,
    };
    use ospf_rust_core::solver::{
        ProblemStatus, SolveFingerprints, SolveProof, SolveReport, SolveSolution,
        TerminationReason, linear_model_fingerprint, linear_model_mapping,
        recover_exact_linear_optimal_certificate,
    };
    use ospf_rust_core::variable::{Continuous, VariableRange};
    use serde::Deserialize;
    use std::collections::BTreeMap;

    #[derive(Deserialize)]
    struct Fixture {
        variables: Vec<(String, String, Option<f64>, Option<f64>)>,
        rows: Vec<(String, BTreeMap<String, f64>, String, f64)>,
        objective: BTreeMap<String, f64>,
        solutions: BTreeMap<String, FixtureSolution>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct FixtureSolution {
        values: Vec<f64>,
        objective_value: f64,
        dual_solution: Vec<f64>,
    }

    fn reconstruct(case: &Fixture) -> LinearModelSnapshot<f64> {
        let mut model = MetaModel::<f64>::new("gantt_exact_certificate_fixture");
        let mut indices = BTreeMap::new();
        for (name, _kind, lower, upper) in &case.variables {
            let index = model
                .register_auto_variable_with_range::<Continuous>(
                    name,
                    VariableRange::new(*lower, *upper),
                )
                .unwrap();
            indices.insert(name, index);
        }
        for (name, coefficients, relation, rhs) in &case.rows {
            let terms = coefficients
                .iter()
                .map(|(name, value)| (indices[name], *value))
                .collect::<Vec<_>>();
            let relation = match relation.as_str() {
                "<=" => ConstraintRelation::LessEqual,
                ">=" => ConstraintRelation::GreaterEqual,
                "==" => ConstraintRelation::Equal,
                _ => panic!("invalid fixture relation"),
            };
            model
                .add_linear_constraint(&terms, relation, *rhs, name)
                .unwrap();
        }
        model.set_linear_objective_input(
            LinearObjectiveInput::minimize("objective").terms(
                case.objective
                    .iter()
                    .map(|(name, value)| (indices[name], *value)),
            ),
        );
        model.linear_model_snapshot().unwrap()
    }

    fn report(model: &LinearTriadModel, source: &FixtureSolution) -> SolveReport<f64> {
        let mut solution = SolveSolution::vector(source.values.clone());
        solution.objective_value = Some(source.objective_value);
        solution.dual_solution = Some(source.dual_solution.clone());
        SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .model_mapping(Some(linear_model_mapping(model).unwrap()))
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(model).unwrap()),
                ..Default::default()
            })
            .build()
            .unwrap()
    }

    #[test]
    fn task_and_bunch_backend_solutions_recover_exact_model_bound_evidence() {
        // 原模型矩阵、变量界和解取自 SCIP 9.2.4 与 Gurobi 10.0.1；报告身份绑定重建模型。
        // Matrix, bounds and solutions came from SCIP 9.2.4 and Gurobi 10.0.1; report identities bind the reconstructed models.
        let fixtures: BTreeMap<String, Fixture> =
            serde_json::from_str(include_str!("fixtures/gantt_exact_lp_reports.json")).unwrap();
        assert_eq!(fixtures.len(), 2);
        for (kind, fixture) in &fixtures {
            let snapshot = reconstruct(fixture);
            let model = snapshot.compile_flt64().unwrap().model;
            assert_eq!(fixture.solutions.len(), 2, "{kind}");
            for (backend, solution) in &fixture.solutions {
                let report = report(&model, solution);
                let certificate = recover_exact_linear_optimal_certificate(&report, &model)
                    .unwrap_or_else(|error| panic!("{kind}/{backend}: {error}"));
                assert_eq!(certificate.duals().len(), solution.dual_solution.len());
                assert!(
                    certificate
                        .duals()
                        .iter()
                        .any(|value| value.denom() == BigRational::new(1.into(), 3.into()).denom()),
                    "{kind}/{backend}"
                );
                for (exact, reported) in certificate.duals().iter().zip(&solution.dual_solution) {
                    assert_eq!(exact.to_f64().unwrap(), *reported, "{kind}/{backend}");
                }
                certificate.validate_for(&model).unwrap();
                let prices = certificate
                    .source_prices(&snapshot)
                    .unwrap_or_else(|error| panic!("{kind}/{backend}: {error}"));
                assert_eq!(prices.prices().len(), snapshot.rows.len());
                for row in &snapshot.rows {
                    assert_eq!(prices.prices()[&row.id].name(), row.source_name);
                }
                prices.validate_for(&snapshot).unwrap();
                let mut bad = report.clone();
                bad.solution.as_mut().unwrap().objective_value =
                    Some(solution.objective_value + 1.0);
                assert!(
                    recover_exact_linear_optimal_certificate(&bad, &model).is_err(),
                    "{kind}/{backend}"
                );
                let mut bad = report.clone();
                bad.model_mapping
                    .as_mut()
                    .unwrap()
                    .constraints_by_row
                    .swap(0, 1);
                assert!(
                    recover_exact_linear_optimal_certificate(&bad, &model).is_err(),
                    "{kind}/{backend}"
                );
                let mut bad = report.clone();
                bad.proof = None;
                assert!(
                    recover_exact_linear_optimal_certificate(&bad, &model).is_err(),
                    "{kind}/{backend}"
                );
                let mut bad = report.clone();
                bad.termination_reason = TerminationReason::Cancelled;
                assert!(
                    recover_exact_linear_optimal_certificate(&bad, &model).is_err(),
                    "{kind}/{backend}"
                );
            }
        }
    }

    #[test]
    fn denominator_budget_and_adjacent_floats_never_create_approximate_proof() {
        for denominator in [2, 3, 7, 997, 999_983, 1_000_000, 1_000_003] {
            let mut source = MetaModel::<f64>::new("denominator_budget");
            let x = source
                .register_auto_variable_with_range::<Continuous>(
                    "x",
                    VariableRange::with_lower(0.0),
                )
                .unwrap();
            source
                .add_linear_constraint(
                    &[(x, denominator as f64)],
                    ConstraintRelation::GreaterEqual,
                    denominator as f64,
                    "row",
                )
                .unwrap();
            source.set_linear_objective_input(
                LinearObjectiveInput::minimize("cost").terms([(x, 1.0)]),
            );
            let model = source
                .linear_model_snapshot()
                .unwrap()
                .compile_flt64()
                .unwrap()
                .model;
            let price = -1.0 / denominator as f64;
            let mut fixture = FixtureSolution {
                values: vec![1.0],
                objective_value: 1.0,
                dual_solution: vec![price],
            };
            let proof = recover_exact_linear_optimal_certificate(&report(&model, &fixture), &model);
            if denominator <= 1_000_000 {
                let certificate = proof.unwrap();
                assert_eq!(
                    certificate.duals(),
                    &[BigRational::new((-1).into(), denominator.into())]
                );
            } else {
                assert!(proof.is_err());
            }
            for adjacent in [price.next_down(), price.next_up()] {
                fixture.dual_solution[0] = adjacent;
                assert!(
                    recover_exact_linear_optimal_certificate(&report(&model, &fixture), &model)
                        .is_err(),
                    "{denominator} {adjacent}"
                );
            }
        }
    }

    #[test]
    fn growing_dual_denominators_fail_at_the_arithmetic_budget() {
        let mut source = MetaModel::<f64>::new("certificate_arithmetic_budget");
        let x = source
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::with_lower(0.0))
            .unwrap();
        let fixed = source
            .register_auto_variable_with_range::<Continuous>("fixed", VariableRange::fixed(0.0))
            .unwrap();
        source
            .add_linear_constraint(
                &[(x, 3.0)],
                ConstraintRelation::GreaterEqual,
                3.0,
                "required",
            )
            .unwrap();
        let mut duals = vec![-1.0 / 3.0];
        let mut candidate = 2_u32;
        while duals.len() < 2_001 {
            if (2..)
                .take_while(|divisor| divisor * divisor <= candidate)
                .all(|divisor| candidate % divisor != 0)
            {
                source
                    .add_linear_constraint(
                        &[(fixed, 1.0)],
                        ConstraintRelation::LessEqual,
                        0.0,
                        &format!("row_{candidate}"),
                    )
                    .unwrap();
                duals.push(-1.0 / candidate as f64);
            }
            candidate += 1;
        }
        source.set_linear_objective_input(LinearObjectiveInput::minimize("cost").terms([(x, 1.0)]));
        let model = source
            .linear_model_snapshot()
            .unwrap()
            .compile_flt64()
            .unwrap()
            .model;
        let solution = FixtureSolution {
            values: vec![1.0, 0.0],
            objective_value: 1.0,
            dual_solution: duals,
        };
        let error = recover_exact_linear_optimal_certificate(&report(&model, &solution), &model)
            .unwrap_err();
        assert!(error.to_string().contains("arithmetic budget"), "{error}");
    }

    #[test]
    fn rounding_a_certified_dual_can_change_a_pricing_decision() {
        let mut source = MetaModel::<f64>::new("pricing_rounding");
        let x = source
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::with_lower(0.0))
            .unwrap();
        source
            .add_linear_constraint(&[(x, 3.0)], ConstraintRelation::GreaterEqual, 3.0, "row")
            .unwrap();
        source.set_linear_objective_input(LinearObjectiveInput::minimize("cost").terms([(x, 1.0)]));
        let model = source
            .linear_model_snapshot()
            .unwrap()
            .compile_flt64()
            .unwrap()
            .model;
        let rounded = 1.0 / 3.0;
        let solution = FixtureSolution {
            values: vec![1.0],
            objective_value: 1.0,
            dual_solution: vec![-rounded],
        };
        let certificate =
            recover_exact_linear_optimal_certificate(&report(&model, &solution), &model).unwrap();
        let exact_source_price = -certificate.duals()[0].clone();
        let exact_reduced_cost = BigRational::from_float(rounded).unwrap() - exact_source_price;
        assert!(exact_reduced_cost.is_negative());
        assert_eq!(rounded - rounded, 0.0);
    }
}
