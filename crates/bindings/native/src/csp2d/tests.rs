use super::*;
use ospf_rust_bridge::{
    Csp2dExecutionStop, JobStatus, ModelKind, decode_csp2d_execution_report, encode_csp2d_problem,
};
use ospf_rust_core::model::intermediate::LinearTriadModel;
use ospf_rust_core::solver::{
    CancellationOrigin, ProblemStatus, SolveFingerprints, SolveHandle, SolveProof, SolveReport,
    SolveSolution, SolverCapability, SolverInfo, SolverOutput, TerminationReason,
    linear_model_fingerprint, linear_model_mapping,
};
use std::sync::{Mutex, mpsc::sync_channel};

struct Fake<F>(F);
impl<F: Send + Sync> SolverInfo for Fake<F> {
    fn name(&self) -> &str {
        "csp2d-native-contract"
    }
    fn capabilities(&self) -> Vec<SolverCapability> {
        vec![SolverCapability::Linear]
    }
}
impl<F> LinearSolver for Fake<F>
where
    F: Fn(&LinearTriadModel, &SolveOptions<'_>) -> ospf_rust_core::Result<SolveReport<f64>>
        + Send
        + Sync,
{
    fn solve_linear(&self, _: &LinearTriadModel) -> ospf_rust_core::Result<SolverOutput> {
        panic!("report path required")
    }
    fn solve_linear_report_with_options(
        &self,
        model: &LinearTriadModel,
        options: &SolveOptions<'_>,
    ) -> ospf_rust_core::Result<SolveReport<f64>> {
        (self.0)(model, options)
    }
}

fn request() -> SolveRequest {
    let source = encode_csp2d_problem(serde_json::from_str(r#"{"products":[{"id":"a","name":"A","geometry":{"width":{"value":1,"unit":"m"},"height":{"value":1,"unit":"m"}},"allowRotate":false}],"materials":[{"id":"s","name":"S","shape":{"kind":"sheet","geometry":{"width":{"value":4,"unit":"m"},"height":{"value":2,"unit":"m"}}},"availableBatches":"10","process":"freeform","maxSegmentHeight":null,"products":[{"productId":"a","count":"4"}]}],"demands":[{"kind":"count","productId":"a","count":"3","upperBound":null}],"initialColumns":[{"id":"seed","materialId":"s","region":{"origin":{"x":{"value":0,"unit":"m"},"y":{"value":0,"unit":"m"}},"size":{"width":{"value":2,"unit":"m"},"height":{"value":1,"unit":"m"}}},"placements":[{"shape":{"kind":"rectangle","width":{"value":1,"unit":"m"},"height":{"value":1,"unit":"m"}},"position":{"x":{"value":0,"unit":"m"},"y":{"value":0,"unit":"m"}},"rotated":false,"itemId":"a"}],"cutTree":null}],"kerf":{"value":0,"unit":"m"},"objective":{"areaWeight":1,"wasteWeight":0,"heightWeight":0,"usageWeight":0}}"#).unwrap()).unwrap();
    SolveRequest {
        schedule_log_probe: None,
        operator_capability_probe: None,
        hypervolume_probe: None,
        acceptance_recovery_probe: None,
        training_split_probe: None,
        non_stationary_probe: None,
        selection_policy_probe: None,
        solve_value_probe: None,
        native_lowering_probe: None,
        native_terminal_proof_probe: None,
        predicate_scope_probe: None,
        persistence_schema_probe: None,
        persistence_sort_probe: None,
        effectiveness_ranking_probe: None,
        funnel_ranking: None,
        sensitivity_probe: None,
        correction_probe: None,
        blocking_set: None,
        fingerprint_probe: None,
        diagnostics_probe: None,
        gap_probe: None,
        proof_probe: None,
        evidence_probe: None,
        band_probe: None,
        group_summary: None,
        critical_report: None,
        effectiveness_probe: None,
        funnel: None,
        solution_status: None,
        diversity: None,
        piecewise: None,
        archive_probe: None,
        migration: None,
        topology: None,
        ranking_probe: None,
        acceptance: None,
        boundary: None,
        population_config: None,
        constraint_priority: None,
        constraint_ranking: None,
        pareto_archive: None,
        reference_points: None,
        dispersion: None,
        dominance: None,
        evidence_remap: None,
        tier_selection: None,
        activation_set: None,
        container_surface: None,
        identity_wrap: None,
        domain_surface: None,
        expression_bounds: None,
        assignment_eval: None,
        constraint_canon: None,
        snapshot_gate: None,
        cp_model_build: None,
        no_good_oracle: None,
        subproblem_result: None,
        cp_support_merge: None,
        capability_matrix: None,
        analysis_options: None,
        model_view: None,
        polynomial_probe: None,
        matrix_rows: None,
        sparse_triad: None,
        master_assignment: None,
        stable_value: None,
        quadratic_elastic: None,
        dump_batch: None,
        lazy_flatten_init: None,
        candidate_shortlist: None,
        writer_registry: None,
        native_write_scope: None,
        dump_options: None,
        assignment_composition: None,
        cut_validity: None,
        source_identity: None,
        binding_assignment: None,
        auxiliary_domain: None,
        activity_report_check: None,
        evidence_predicates: None,
        activity_bands: None,
        encoding_label: None,
        expression_key: None,
        canonical_monomial: None,
        backend_features: None,
        deferred_materialize: None,
        quadratic_monomial: None,
        polarity_encoding: None,
        tier_classification: None,
        assumption_binding: None,
        effectiveness_aggregate: None,
        bounded_no_good: None,
        polynomial_lift: None,
        scalar_function: None,
        field_resolution: None,
        boolean_fold: None,
        master_cut: None,
        flatten_identity: None,
        critical_assembly: None,
        variable_kind_domain: None,
        sort_by: None,
        predicate_schema: None,
        search_budget: None,
        conditional_semantics: None,
        big_m_policy: None,
        number_text: None,
        combine_status: None,
        elastic_model: None,
        native_write: None,
        input_domain: None,
        function_usage: None,
        repository_call: None,
        unsupported_predicate: None,
        boolean_scope: None,
        update_assignment: None,
        flatten_cache: None,
        cache_key_address: None,
        cache_key_identity: None,
        model_configuration: None,
        predicate_field_filter: None,
        predicate_field_resolution: None,
        analysis_group_aggregate: None,
        master_cut_encoding: None,
        q_table: None,
        heuristic_schedule: None,
        symbol_core_relations: None,
        symbol_linearization: None,
        symbol_condition: None,
        benders_cut_request: None,
        benders_metrics: None,
        cp_checkpoint_request: None,
        lbb_resume_identity: None,
        linear_mapping_request: None,
        checkpoint_request: None,
        reward_policy: None,
        hyper_heuristic_config: None,
        criticality_request: None,
        multi_target_report: None,
        relaxation_policy: None,
        target_spec: None,
        target_report: None,
        perturbation_policy: None,
        fixed_integer_report: None,
        fixed_integer_config: None,
        relaxation_request: None,
        critical_analysis: None,
        effectiveness_ranking: None,
        shortlist_limit: None,
        candidate_funnel: None,
        conflict_explanation: None,
        remote_artifact: None,
        logic_based_benders_plan: None,
        master_solution: None,
        benders_quadratic_cuts: None,
        pipeline_steps: None,
        repository_query: None,
        assignments: None,
        sort_plan: None,
        predicate: None,
        benders_cuts: None,
        relational_query_plan: None,
        linear_lifecycle: None,
        indexed_registration: None,
        column_batch: None,
        column_scope: None,
        heart_beat: None,
        response_envelope: None,
        quadratic_orchestration: None,
        vrp_problem: None,
        network_resilience_problem: None,
        allocation_problem: None,
        network_structure_problem: None,
        network_design_problem: None,
        network_generalized_flow_problem: None,
        network_flow_problem: None,
        sweep_cases: None,
        solution_pool_options: None,
        incumbent_values: None,
        gantt_activity_options: None,
        bpp3d_options: None,
        protocol_version: 1,
        solver: "csp2d".into(),
        model: source,
        model_kind: Some(ModelKind::Csp2d),
        time_limit_ms: Some(1000),
        tuning_options: None,
        cp_options: None,
        serial_options: None,
        parallel_options: None,
        iis_options: None,
        fixed_recourse_options: None,
        column_generation_options: None,
        bpp1d_options: None,
        csp1d_options: None,
        bpp2d_options: None,
        bpp_loading_options: None,
        csp2d_options: Some(
            serde_json::from_str(r#"{"backend":"scip","iterationLimit":0}"#).unwrap(),
        ),
    }
}

fn report(
    model: &LinearTriadModel,
    reason: TerminationReason,
) -> ospf_rust_core::Result<SolveReport<f64>> {
    let mut builder = SolveReport::builder(
        if reason == TerminationReason::Completed {
            ProblemStatus::Feasible
        } else {
            ProblemStatus::Unknown
        },
        reason,
    )
    .fingerprints(SolveFingerprints {
        model: Some(linear_model_fingerprint(model)?),
        ..Default::default()
    })
    .model_mapping(Some(linear_model_mapping(model)?));
    if reason == TerminationReason::Completed {
        let mut solution = SolveSolution::vector(vec![3.0]);
        solution.objective_value = Some(3.0 * model.c[0]);
        if !model.has_integer_variables() {
            solution.dual_solution = Some(vec![-2.0, 0.0]);
        }
        builder = builder.solution(solution).proof(SolveProof::optimality());
    }
    builder.build()
}

#[test]
fn domain_configuration_is_exclusive_bounded_and_advertised_without_runtime_promises() {
    let engine = NativeEngine::default();
    let request = request();
    for invalid in [
        SolveRequest {
            schedule_log_probe: None,
            operator_capability_probe: None,
            hypervolume_probe: None,
            acceptance_recovery_probe: None,
            training_split_probe: None,
            non_stationary_probe: None,
            selection_policy_probe: None,
            solve_value_probe: None,
            native_lowering_probe: None,
            native_terminal_proof_probe: None,
            predicate_scope_probe: None,
            persistence_schema_probe: None,
            persistence_sort_probe: None,
            effectiveness_ranking_probe: None,
            funnel_ranking: None,
            sensitivity_probe: None,
            correction_probe: None,
            blocking_set: None,
            fingerprint_probe: None,
            diagnostics_probe: None,
            gap_probe: None,
            proof_probe: None,
            evidence_probe: None,
            band_probe: None,
            group_summary: None,
            critical_report: None,
            effectiveness_probe: None,
            funnel: None,
            solution_status: None,
            diversity: None,
            piecewise: None,
            archive_probe: None,
            migration: None,
            topology: None,
            ranking_probe: None,
            acceptance: None,
            boundary: None,
            population_config: None,
            constraint_priority: None,
            constraint_ranking: None,
            pareto_archive: None,
            reference_points: None,
            dispersion: None,
            dominance: None,
            evidence_remap: None,
            tier_selection: None,
            activation_set: None,
            container_surface: None,
            identity_wrap: None,
            domain_surface: None,
            expression_bounds: None,
            assignment_eval: None,
            constraint_canon: None,
            snapshot_gate: None,
            cp_model_build: None,
            no_good_oracle: None,
            subproblem_result: None,
            cp_support_merge: None,
            capability_matrix: None,
            analysis_options: None,
            model_view: None,
            polynomial_probe: None,
            matrix_rows: None,
            sparse_triad: None,
            master_assignment: None,
            stable_value: None,
            quadratic_elastic: None,
            dump_batch: None,
            lazy_flatten_init: None,
            candidate_shortlist: None,
            writer_registry: None,
            native_write_scope: None,
            dump_options: None,
            assignment_composition: None,
            cut_validity: None,
            source_identity: None,
            binding_assignment: None,
            auxiliary_domain: None,
            activity_report_check: None,
            evidence_predicates: None,
            activity_bands: None,
            encoding_label: None,
            expression_key: None,
            canonical_monomial: None,
            backend_features: None,
            deferred_materialize: None,
            quadratic_monomial: None,
            polarity_encoding: None,
            tier_classification: None,
            assumption_binding: None,
            effectiveness_aggregate: None,
            bounded_no_good: None,
            polynomial_lift: None,
            scalar_function: None,
            field_resolution: None,
            boolean_fold: None,
            master_cut: None,
            flatten_identity: None,
            critical_assembly: None,
            variable_kind_domain: None,
            sort_by: None,
            predicate_schema: None,
            search_budget: None,
            conditional_semantics: None,
            big_m_policy: None,
            number_text: None,
            combine_status: None,
            elastic_model: None,
            native_write: None,
            input_domain: None,
            function_usage: None,
            repository_call: None,
            unsupported_predicate: None,
            boolean_scope: None,
            update_assignment: None,
            flatten_cache: None,
            cache_key_address: None,
            cache_key_identity: None,
            model_configuration: None,
            predicate_field_filter: None,
            predicate_field_resolution: None,
            analysis_group_aggregate: None,
            master_cut_encoding: None,
            q_table: None,
            heuristic_schedule: None,
            symbol_core_relations: None,
            symbol_linearization: None,
            symbol_condition: None,
            benders_cut_request: None,
            benders_metrics: None,
            cp_checkpoint_request: None,
            lbb_resume_identity: None,
            linear_mapping_request: None,
            checkpoint_request: None,
            reward_policy: None,
            hyper_heuristic_config: None,
            criticality_request: None,
            multi_target_report: None,
            relaxation_policy: None,
            target_spec: None,
            target_report: None,
            perturbation_policy: None,
            fixed_integer_report: None,
            fixed_integer_config: None,
            relaxation_request: None,
            critical_analysis: None,
            effectiveness_ranking: None,
            shortlist_limit: None,
            candidate_funnel: None,
            conflict_explanation: None,
            remote_artifact: None,
            logic_based_benders_plan: None,
            master_solution: None,
            benders_quadratic_cuts: None,
            pipeline_steps: None,
            repository_query: None,
            assignments: None,
            sort_plan: None,
            predicate: None,
            benders_cuts: None,
            relational_query_plan: None,
            linear_lifecycle: None,
            indexed_registration: None,
            column_batch: None,
            column_scope: None,
            heart_beat: None,
            response_envelope: None,
            quadratic_orchestration: None,
            vrp_problem: None,
            network_resilience_problem: None,
            allocation_problem: None,
            network_structure_problem: None,
            network_design_problem: None,
            network_generalized_flow_problem: None,
            network_flow_problem: None,
            sweep_cases: None,
            solution_pool_options: None,
            incumbent_values: None,
            gantt_activity_options: None,
            bpp3d_options: None,
            bpp_loading_options: None,
            csp2d_options: None,
            ..request.clone()
        },
        SolveRequest {
            schedule_log_probe: None,
            operator_capability_probe: None,
            hypervolume_probe: None,
            acceptance_recovery_probe: None,
            training_split_probe: None,
            non_stationary_probe: None,
            selection_policy_probe: None,
            solve_value_probe: None,
            native_lowering_probe: None,
            native_terminal_proof_probe: None,
            predicate_scope_probe: None,
            persistence_schema_probe: None,
            persistence_sort_probe: None,
            effectiveness_ranking_probe: None,
            funnel_ranking: None,
            sensitivity_probe: None,
            correction_probe: None,
            blocking_set: None,
            fingerprint_probe: None,
            diagnostics_probe: None,
            gap_probe: None,
            proof_probe: None,
            evidence_probe: None,
            band_probe: None,
            group_summary: None,
            critical_report: None,
            effectiveness_probe: None,
            funnel: None,
            solution_status: None,
            diversity: None,
            piecewise: None,
            archive_probe: None,
            migration: None,
            topology: None,
            ranking_probe: None,
            acceptance: None,
            boundary: None,
            population_config: None,
            constraint_priority: None,
            constraint_ranking: None,
            pareto_archive: None,
            reference_points: None,
            dispersion: None,
            dominance: None,
            evidence_remap: None,
            tier_selection: None,
            activation_set: None,
            container_surface: None,
            identity_wrap: None,
            domain_surface: None,
            expression_bounds: None,
            assignment_eval: None,
            constraint_canon: None,
            snapshot_gate: None,
            cp_model_build: None,
            no_good_oracle: None,
            subproblem_result: None,
            cp_support_merge: None,
            capability_matrix: None,
            analysis_options: None,
            model_view: None,
            polynomial_probe: None,
            matrix_rows: None,
            sparse_triad: None,
            master_assignment: None,
            stable_value: None,
            quadratic_elastic: None,
            dump_batch: None,
            lazy_flatten_init: None,
            candidate_shortlist: None,
            writer_registry: None,
            native_write_scope: None,
            dump_options: None,
            assignment_composition: None,
            cut_validity: None,
            source_identity: None,
            binding_assignment: None,
            auxiliary_domain: None,
            activity_report_check: None,
            evidence_predicates: None,
            activity_bands: None,
            encoding_label: None,
            expression_key: None,
            canonical_monomial: None,
            backend_features: None,
            deferred_materialize: None,
            quadratic_monomial: None,
            polarity_encoding: None,
            tier_classification: None,
            assumption_binding: None,
            effectiveness_aggregate: None,
            bounded_no_good: None,
            polynomial_lift: None,
            scalar_function: None,
            field_resolution: None,
            boolean_fold: None,
            master_cut: None,
            flatten_identity: None,
            critical_assembly: None,
            variable_kind_domain: None,
            sort_by: None,
            predicate_schema: None,
            search_budget: None,
            conditional_semantics: None,
            big_m_policy: None,
            number_text: None,
            combine_status: None,
            elastic_model: None,
            native_write: None,
            input_domain: None,
            function_usage: None,
            repository_call: None,
            unsupported_predicate: None,
            boolean_scope: None,
            update_assignment: None,
            flatten_cache: None,
            cache_key_address: None,
            cache_key_identity: None,
            model_configuration: None,
            predicate_field_filter: None,
            predicate_field_resolution: None,
            analysis_group_aggregate: None,
            master_cut_encoding: None,
            q_table: None,
            heuristic_schedule: None,
            symbol_core_relations: None,
            symbol_linearization: None,
            symbol_condition: None,
            benders_cut_request: None,
            benders_metrics: None,
            cp_checkpoint_request: None,
            lbb_resume_identity: None,
            linear_mapping_request: None,
            checkpoint_request: None,
            reward_policy: None,
            hyper_heuristic_config: None,
            criticality_request: None,
            multi_target_report: None,
            relaxation_policy: None,
            target_spec: None,
            target_report: None,
            perturbation_policy: None,
            fixed_integer_report: None,
            fixed_integer_config: None,
            relaxation_request: None,
            critical_analysis: None,
            effectiveness_ranking: None,
            shortlist_limit: None,
            candidate_funnel: None,
            conflict_explanation: None,
            remote_artifact: None,
            logic_based_benders_plan: None,
            master_solution: None,
            benders_quadratic_cuts: None,
            pipeline_steps: None,
            repository_query: None,
            assignments: None,
            sort_plan: None,
            predicate: None,
            benders_cuts: None,
            relational_query_plan: None,
            linear_lifecycle: None,
            indexed_registration: None,
            column_batch: None,
            column_scope: None,
            heart_beat: None,
            response_envelope: None,
            quadratic_orchestration: None,
            vrp_problem: None,
            network_resilience_problem: None,
            allocation_problem: None,
            network_structure_problem: None,
            network_design_problem: None,
            network_generalized_flow_problem: None,
            network_flow_problem: None,
            sweep_cases: None,
            solution_pool_options: None,
            incumbent_values: None,
            bpp3d_options: None,
            solver: "scip".into(),
            ..request.clone()
        },
        SolveRequest {
            schedule_log_probe: None,
            operator_capability_probe: None,
            hypervolume_probe: None,
            acceptance_recovery_probe: None,
            training_split_probe: None,
            non_stationary_probe: None,
            selection_policy_probe: None,
            solve_value_probe: None,
            native_lowering_probe: None,
            native_terminal_proof_probe: None,
            predicate_scope_probe: None,
            persistence_schema_probe: None,
            persistence_sort_probe: None,
            effectiveness_ranking_probe: None,
            funnel_ranking: None,
            sensitivity_probe: None,
            correction_probe: None,
            blocking_set: None,
            fingerprint_probe: None,
            diagnostics_probe: None,
            gap_probe: None,
            proof_probe: None,
            evidence_probe: None,
            band_probe: None,
            group_summary: None,
            critical_report: None,
            effectiveness_probe: None,
            funnel: None,
            solution_status: None,
            diversity: None,
            piecewise: None,
            archive_probe: None,
            migration: None,
            topology: None,
            ranking_probe: None,
            acceptance: None,
            boundary: None,
            population_config: None,
            constraint_priority: None,
            constraint_ranking: None,
            pareto_archive: None,
            reference_points: None,
            dispersion: None,
            dominance: None,
            evidence_remap: None,
            tier_selection: None,
            activation_set: None,
            container_surface: None,
            identity_wrap: None,
            domain_surface: None,
            expression_bounds: None,
            assignment_eval: None,
            constraint_canon: None,
            snapshot_gate: None,
            cp_model_build: None,
            no_good_oracle: None,
            subproblem_result: None,
            cp_support_merge: None,
            capability_matrix: None,
            analysis_options: None,
            model_view: None,
            polynomial_probe: None,
            matrix_rows: None,
            sparse_triad: None,
            master_assignment: None,
            stable_value: None,
            quadratic_elastic: None,
            dump_batch: None,
            lazy_flatten_init: None,
            candidate_shortlist: None,
            writer_registry: None,
            native_write_scope: None,
            dump_options: None,
            assignment_composition: None,
            cut_validity: None,
            source_identity: None,
            binding_assignment: None,
            auxiliary_domain: None,
            activity_report_check: None,
            evidence_predicates: None,
            activity_bands: None,
            encoding_label: None,
            expression_key: None,
            canonical_monomial: None,
            backend_features: None,
            deferred_materialize: None,
            quadratic_monomial: None,
            polarity_encoding: None,
            tier_classification: None,
            assumption_binding: None,
            effectiveness_aggregate: None,
            bounded_no_good: None,
            polynomial_lift: None,
            scalar_function: None,
            field_resolution: None,
            boolean_fold: None,
            master_cut: None,
            flatten_identity: None,
            critical_assembly: None,
            variable_kind_domain: None,
            sort_by: None,
            predicate_schema: None,
            search_budget: None,
            conditional_semantics: None,
            big_m_policy: None,
            number_text: None,
            combine_status: None,
            elastic_model: None,
            native_write: None,
            input_domain: None,
            function_usage: None,
            repository_call: None,
            unsupported_predicate: None,
            boolean_scope: None,
            update_assignment: None,
            flatten_cache: None,
            cache_key_address: None,
            cache_key_identity: None,
            model_configuration: None,
            predicate_field_filter: None,
            predicate_field_resolution: None,
            analysis_group_aggregate: None,
            master_cut_encoding: None,
            q_table: None,
            heuristic_schedule: None,
            symbol_core_relations: None,
            symbol_linearization: None,
            symbol_condition: None,
            benders_cut_request: None,
            benders_metrics: None,
            cp_checkpoint_request: None,
            lbb_resume_identity: None,
            linear_mapping_request: None,
            checkpoint_request: None,
            reward_policy: None,
            hyper_heuristic_config: None,
            criticality_request: None,
            multi_target_report: None,
            relaxation_policy: None,
            target_spec: None,
            target_report: None,
            perturbation_policy: None,
            fixed_integer_report: None,
            fixed_integer_config: None,
            relaxation_request: None,
            critical_analysis: None,
            effectiveness_ranking: None,
            shortlist_limit: None,
            candidate_funnel: None,
            conflict_explanation: None,
            remote_artifact: None,
            logic_based_benders_plan: None,
            master_solution: None,
            benders_quadratic_cuts: None,
            pipeline_steps: None,
            repository_query: None,
            assignments: None,
            sort_plan: None,
            predicate: None,
            benders_cuts: None,
            relational_query_plan: None,
            linear_lifecycle: None,
            indexed_registration: None,
            column_batch: None,
            column_scope: None,
            heart_beat: None,
            response_envelope: None,
            quadratic_orchestration: None,
            vrp_problem: None,
            network_resilience_problem: None,
            allocation_problem: None,
            network_structure_problem: None,
            network_design_problem: None,
            network_generalized_flow_problem: None,
            network_flow_problem: None,
            sweep_cases: None,
            solution_pool_options: None,
            incumbent_values: None,
            gantt_activity_options: None,
            bpp3d_options: None,
            model_kind: None,
            ..request.clone()
        },
        SolveRequest {
            schedule_log_probe: None,
            operator_capability_probe: None,
            hypervolume_probe: None,
            acceptance_recovery_probe: None,
            training_split_probe: None,
            non_stationary_probe: None,
            selection_policy_probe: None,
            solve_value_probe: None,
            native_lowering_probe: None,
            native_terminal_proof_probe: None,
            predicate_scope_probe: None,
            persistence_schema_probe: None,
            persistence_sort_probe: None,
            effectiveness_ranking_probe: None,
            funnel_ranking: None,
            sensitivity_probe: None,
            correction_probe: None,
            blocking_set: None,
            fingerprint_probe: None,
            diagnostics_probe: None,
            gap_probe: None,
            proof_probe: None,
            evidence_probe: None,
            band_probe: None,
            group_summary: None,
            critical_report: None,
            effectiveness_probe: None,
            funnel: None,
            solution_status: None,
            diversity: None,
            piecewise: None,
            archive_probe: None,
            migration: None,
            topology: None,
            ranking_probe: None,
            acceptance: None,
            boundary: None,
            population_config: None,
            constraint_priority: None,
            constraint_ranking: None,
            pareto_archive: None,
            reference_points: None,
            dispersion: None,
            dominance: None,
            evidence_remap: None,
            tier_selection: None,
            activation_set: None,
            container_surface: None,
            identity_wrap: None,
            domain_surface: None,
            expression_bounds: None,
            assignment_eval: None,
            constraint_canon: None,
            snapshot_gate: None,
            cp_model_build: None,
            no_good_oracle: None,
            subproblem_result: None,
            cp_support_merge: None,
            capability_matrix: None,
            analysis_options: None,
            model_view: None,
            polynomial_probe: None,
            matrix_rows: None,
            sparse_triad: None,
            master_assignment: None,
            stable_value: None,
            quadratic_elastic: None,
            dump_batch: None,
            lazy_flatten_init: None,
            candidate_shortlist: None,
            writer_registry: None,
            native_write_scope: None,
            dump_options: None,
            assignment_composition: None,
            cut_validity: None,
            source_identity: None,
            binding_assignment: None,
            auxiliary_domain: None,
            activity_report_check: None,
            evidence_predicates: None,
            activity_bands: None,
            encoding_label: None,
            expression_key: None,
            canonical_monomial: None,
            backend_features: None,
            deferred_materialize: None,
            quadratic_monomial: None,
            polarity_encoding: None,
            tier_classification: None,
            assumption_binding: None,
            effectiveness_aggregate: None,
            bounded_no_good: None,
            polynomial_lift: None,
            scalar_function: None,
            field_resolution: None,
            boolean_fold: None,
            master_cut: None,
            flatten_identity: None,
            critical_assembly: None,
            variable_kind_domain: None,
            sort_by: None,
            predicate_schema: None,
            search_budget: None,
            conditional_semantics: None,
            big_m_policy: None,
            number_text: None,
            combine_status: None,
            elastic_model: None,
            native_write: None,
            input_domain: None,
            function_usage: None,
            repository_call: None,
            unsupported_predicate: None,
            boolean_scope: None,
            update_assignment: None,
            flatten_cache: None,
            cache_key_address: None,
            cache_key_identity: None,
            model_configuration: None,
            predicate_field_filter: None,
            predicate_field_resolution: None,
            analysis_group_aggregate: None,
            master_cut_encoding: None,
            q_table: None,
            heuristic_schedule: None,
            symbol_core_relations: None,
            symbol_linearization: None,
            symbol_condition: None,
            benders_cut_request: None,
            benders_metrics: None,
            cp_checkpoint_request: None,
            lbb_resume_identity: None,
            linear_mapping_request: None,
            checkpoint_request: None,
            reward_policy: None,
            hyper_heuristic_config: None,
            criticality_request: None,
            multi_target_report: None,
            relaxation_policy: None,
            target_spec: None,
            target_report: None,
            perturbation_policy: None,
            fixed_integer_report: None,
            fixed_integer_config: None,
            relaxation_request: None,
            critical_analysis: None,
            effectiveness_ranking: None,
            shortlist_limit: None,
            candidate_funnel: None,
            conflict_explanation: None,
            remote_artifact: None,
            logic_based_benders_plan: None,
            master_solution: None,
            benders_quadratic_cuts: None,
            pipeline_steps: None,
            repository_query: None,
            assignments: None,
            sort_plan: None,
            predicate: None,
            benders_cuts: None,
            relational_query_plan: None,
            linear_lifecycle: None,
            indexed_registration: None,
            column_batch: None,
            column_scope: None,
            heart_beat: None,
            response_envelope: None,
            quadratic_orchestration: None,
            vrp_problem: None,
            network_resilience_problem: None,
            allocation_problem: None,
            network_structure_problem: None,
            network_design_problem: None,
            network_generalized_flow_problem: None,
            network_flow_problem: None,
            sweep_cases: None,
            solution_pool_options: None,
            incumbent_values: None,
            bpp3d_options: None,
            cp_options: Some(Default::default()),
            ..request.clone()
        },
        SolveRequest {
            schedule_log_probe: None,
            operator_capability_probe: None,
            hypervolume_probe: None,
            acceptance_recovery_probe: None,
            training_split_probe: None,
            non_stationary_probe: None,
            selection_policy_probe: None,
            solve_value_probe: None,
            native_lowering_probe: None,
            native_terminal_proof_probe: None,
            predicate_scope_probe: None,
            persistence_schema_probe: None,
            persistence_sort_probe: None,
            effectiveness_ranking_probe: None,
            funnel_ranking: None,
            sensitivity_probe: None,
            correction_probe: None,
            blocking_set: None,
            fingerprint_probe: None,
            diagnostics_probe: None,
            gap_probe: None,
            proof_probe: None,
            evidence_probe: None,
            band_probe: None,
            group_summary: None,
            critical_report: None,
            effectiveness_probe: None,
            funnel: None,
            solution_status: None,
            diversity: None,
            piecewise: None,
            archive_probe: None,
            migration: None,
            topology: None,
            ranking_probe: None,
            acceptance: None,
            boundary: None,
            population_config: None,
            constraint_priority: None,
            constraint_ranking: None,
            pareto_archive: None,
            reference_points: None,
            dispersion: None,
            dominance: None,
            evidence_remap: None,
            tier_selection: None,
            activation_set: None,
            container_surface: None,
            identity_wrap: None,
            domain_surface: None,
            expression_bounds: None,
            assignment_eval: None,
            constraint_canon: None,
            snapshot_gate: None,
            cp_model_build: None,
            no_good_oracle: None,
            subproblem_result: None,
            cp_support_merge: None,
            capability_matrix: None,
            analysis_options: None,
            model_view: None,
            polynomial_probe: None,
            matrix_rows: None,
            sparse_triad: None,
            master_assignment: None,
            stable_value: None,
            quadratic_elastic: None,
            dump_batch: None,
            lazy_flatten_init: None,
            candidate_shortlist: None,
            writer_registry: None,
            native_write_scope: None,
            dump_options: None,
            assignment_composition: None,
            cut_validity: None,
            source_identity: None,
            binding_assignment: None,
            auxiliary_domain: None,
            activity_report_check: None,
            evidence_predicates: None,
            activity_bands: None,
            encoding_label: None,
            expression_key: None,
            canonical_monomial: None,
            backend_features: None,
            deferred_materialize: None,
            quadratic_monomial: None,
            polarity_encoding: None,
            tier_classification: None,
            assumption_binding: None,
            effectiveness_aggregate: None,
            bounded_no_good: None,
            polynomial_lift: None,
            scalar_function: None,
            field_resolution: None,
            boolean_fold: None,
            master_cut: None,
            flatten_identity: None,
            critical_assembly: None,
            variable_kind_domain: None,
            sort_by: None,
            predicate_schema: None,
            search_budget: None,
            conditional_semantics: None,
            big_m_policy: None,
            number_text: None,
            combine_status: None,
            elastic_model: None,
            native_write: None,
            input_domain: None,
            function_usage: None,
            repository_call: None,
            unsupported_predicate: None,
            boolean_scope: None,
            update_assignment: None,
            flatten_cache: None,
            cache_key_address: None,
            cache_key_identity: None,
            model_configuration: None,
            predicate_field_filter: None,
            predicate_field_resolution: None,
            analysis_group_aggregate: None,
            master_cut_encoding: None,
            q_table: None,
            heuristic_schedule: None,
            symbol_core_relations: None,
            symbol_linearization: None,
            symbol_condition: None,
            benders_cut_request: None,
            benders_metrics: None,
            cp_checkpoint_request: None,
            lbb_resume_identity: None,
            linear_mapping_request: None,
            checkpoint_request: None,
            reward_policy: None,
            hyper_heuristic_config: None,
            criticality_request: None,
            multi_target_report: None,
            relaxation_policy: None,
            target_spec: None,
            target_report: None,
            perturbation_policy: None,
            fixed_integer_report: None,
            fixed_integer_config: None,
            relaxation_request: None,
            critical_analysis: None,
            effectiveness_ranking: None,
            shortlist_limit: None,
            candidate_funnel: None,
            conflict_explanation: None,
            remote_artifact: None,
            logic_based_benders_plan: None,
            master_solution: None,
            benders_quadratic_cuts: None,
            pipeline_steps: None,
            repository_query: None,
            assignments: None,
            sort_plan: None,
            predicate: None,
            benders_cuts: None,
            relational_query_plan: None,
            linear_lifecycle: None,
            indexed_registration: None,
            column_batch: None,
            column_scope: None,
            heart_beat: None,
            response_envelope: None,
            quadratic_orchestration: None,
            vrp_problem: None,
            network_resilience_problem: None,
            allocation_problem: None,
            network_structure_problem: None,
            network_design_problem: None,
            network_generalized_flow_problem: None,
            network_flow_problem: None,
            sweep_cases: None,
            solution_pool_options: None,
            incumbent_values: None,
            gantt_activity_options: None,
            bpp3d_options: None,
            model_kind: Some(ModelKind::Csp1d),
            ..request.clone()
        },
    ] {
        assert_eq!(engine.submit(invalid).unwrap_err().code, "InvalidInput");
    }
    let mut invalid = request.clone();
    invalid.csp2d_options.as_mut().unwrap().report_limit = Some(0);
    assert_eq!(engine.submit(invalid).unwrap_err().code, "InvalidInput");
    let mut invalid = request.clone();
    invalid.model.fingerprint = "foreign".into();
    assert_eq!(
        engine.submit(invalid).unwrap_err().code,
        "FingerprintMismatch"
    );
    let descriptor = engine
        .capabilities()
        .backends
        .into_iter()
        .find(|backend| backend.id == "csp2d")
        .unwrap();
    assert_eq!(
        descriptor.compiled,
        cfg!(any(
            feature = "scip",
            feature = "gurobi10",
            feature = "gurobi11",
            feature = "gurobi12"
        ))
    );
    assert_eq!(
        descriptor
            .capabilities
            .iter()
            .any(|value| value == "csp2dColumnGeneration"),
        descriptor.compiled
    );
    #[cfg(not(any(
        feature = "scip",
        feature = "gurobi10",
        feature = "gurobi11",
        feature = "gurobi12"
    )))]
    assert_eq!(
        engine.submit(request).unwrap_err().code,
        "BackendNotCompiled"
    );
}

#[test]
fn mixed_strategy_options_and_oversized_initial_pools_fail_before_creating_jobs() {
    let engine = NativeEngine::default();
    let request = request();
    for (field, value) in [
        ("cpOptions", serde_json::json!({})),
        ("serialOptions", serde_json::json!({ "backends": ["scip"] })),
        (
            "parallelOptions",
            serde_json::json!({ "backends": ["scip"] }),
        ),
        (
            "fixedRecourseOptions",
            serde_json::json!({ "backend": "scip" }),
        ),
        (
            "columnGenerationOptions",
            serde_json::json!({ "backend": "scip", "blocks": [] }),
        ),
        (
            "bpp1dOptions",
            serde_json::json!({ "backend": "scip", "algorithm": "milp" }),
        ),
        (
            "csp1dOptions",
            serde_json::json!({ "backend": "scip", "algorithm": "milp" }),
        ),
        ("bpp2dOptions", serde_json::json!({ "backend": "scip" })),
    ] {
        let mut wire = serde_json::to_value(&request).unwrap();
        wire[field] = value;
        assert_eq!(
            engine
                .submit(serde_json::from_value(wire).unwrap())
                .unwrap_err()
                .code,
            "InvalidInput",
            "{field}"
        );
    }
    let (mut problem, _) = decode_csp2d_problem(&request.model).unwrap();
    problem
        .initial_columns
        .push(problem.initial_columns[0].clone());
    let mut request = SolveRequest {
        schedule_log_probe: None,
        operator_capability_probe: None,
        hypervolume_probe: None,
        acceptance_recovery_probe: None,
        training_split_probe: None,
        non_stationary_probe: None,
        selection_policy_probe: None,
        solve_value_probe: None,
        native_lowering_probe: None,
        native_terminal_proof_probe: None,
        predicate_scope_probe: None,
        persistence_schema_probe: None,
        persistence_sort_probe: None,
        effectiveness_ranking_probe: None,
        funnel_ranking: None,
        sensitivity_probe: None,
        correction_probe: None,
        blocking_set: None,
        fingerprint_probe: None,
        diagnostics_probe: None,
        gap_probe: None,
        proof_probe: None,
        evidence_probe: None,
        band_probe: None,
        group_summary: None,
        critical_report: None,
        effectiveness_probe: None,
        funnel: None,
        solution_status: None,
        diversity: None,
        piecewise: None,
        archive_probe: None,
        migration: None,
        topology: None,
        ranking_probe: None,
        acceptance: None,
        boundary: None,
        population_config: None,
        constraint_priority: None,
        constraint_ranking: None,
        pareto_archive: None,
        reference_points: None,
        dispersion: None,
        dominance: None,
        evidence_remap: None,
        tier_selection: None,
        activation_set: None,
        container_surface: None,
        identity_wrap: None,
        domain_surface: None,
        expression_bounds: None,
        assignment_eval: None,
        constraint_canon: None,
        snapshot_gate: None,
        cp_model_build: None,
        no_good_oracle: None,
        subproblem_result: None,
        cp_support_merge: None,
        capability_matrix: None,
        analysis_options: None,
        model_view: None,
        polynomial_probe: None,
        matrix_rows: None,
        sparse_triad: None,
        master_assignment: None,
        stable_value: None,
        quadratic_elastic: None,
        dump_batch: None,
        lazy_flatten_init: None,
        candidate_shortlist: None,
        writer_registry: None,
        native_write_scope: None,
        dump_options: None,
        assignment_composition: None,
        cut_validity: None,
        source_identity: None,
        binding_assignment: None,
        auxiliary_domain: None,
        activity_report_check: None,
        evidence_predicates: None,
        activity_bands: None,
        encoding_label: None,
        expression_key: None,
        canonical_monomial: None,
        backend_features: None,
        deferred_materialize: None,
        quadratic_monomial: None,
        polarity_encoding: None,
        tier_classification: None,
        assumption_binding: None,
        effectiveness_aggregate: None,
        bounded_no_good: None,
        polynomial_lift: None,
        scalar_function: None,
        field_resolution: None,
        boolean_fold: None,
        master_cut: None,
        flatten_identity: None,
        critical_assembly: None,
        variable_kind_domain: None,
        sort_by: None,
        predicate_schema: None,
        search_budget: None,
        conditional_semantics: None,
        big_m_policy: None,
        number_text: None,
        combine_status: None,
        elastic_model: None,
        native_write: None,
        input_domain: None,
        function_usage: None,
        repository_call: None,
        unsupported_predicate: None,
        boolean_scope: None,
        update_assignment: None,
        flatten_cache: None,
        cache_key_address: None,
        cache_key_identity: None,
        model_configuration: None,
        predicate_field_filter: None,
        predicate_field_resolution: None,
        analysis_group_aggregate: None,
        master_cut_encoding: None,
        q_table: None,
        heuristic_schedule: None,
        symbol_core_relations: None,
        symbol_linearization: None,
        symbol_condition: None,
        benders_cut_request: None,
        benders_metrics: None,
        cp_checkpoint_request: None,
        lbb_resume_identity: None,
        linear_mapping_request: None,
        checkpoint_request: None,
        reward_policy: None,
        hyper_heuristic_config: None,
        criticality_request: None,
        multi_target_report: None,
        relaxation_policy: None,
        target_spec: None,
        target_report: None,
        perturbation_policy: None,
        fixed_integer_report: None,
        fixed_integer_config: None,
        relaxation_request: None,
        critical_analysis: None,
        effectiveness_ranking: None,
        shortlist_limit: None,
        candidate_funnel: None,
        conflict_explanation: None,
        remote_artifact: None,
        logic_based_benders_plan: None,
        master_solution: None,
        benders_quadratic_cuts: None,
        pipeline_steps: None,
        repository_query: None,
        assignments: None,
        sort_plan: None,
        predicate: None,
        benders_cuts: None,
        relational_query_plan: None,
        linear_lifecycle: None,
        indexed_registration: None,
        column_batch: None,
        column_scope: None,
        heart_beat: None,
        response_envelope: None,
        quadratic_orchestration: None,
        vrp_problem: None,
        network_resilience_problem: None,
        allocation_problem: None,
        network_structure_problem: None,
        network_design_problem: None,
        network_generalized_flow_problem: None,
        network_flow_problem: None,
        sweep_cases: None,
        incumbent_values: None,
        solution_pool_options: None,
        tuning_options: None,
        gantt_activity_options: None,
        bpp3d_options: None,
        model: encode_csp2d_problem(problem).unwrap(),
        ..request
    };
    request.csp2d_options.as_mut().unwrap().pool_limit = Some(1);
    assert_eq!(engine.submit(request).unwrap_err().code, "InvalidInput");
    assert!(crate::lock(&engine.state).jobs.is_empty());
}

#[test]
fn terminal_lp_reports_preserve_actual_stops_and_never_open_an_unjustified_final() {
    let request = request();
    let handle = SolveHandle::new();
    for reason in [
        TerminationReason::Completed,
        TerminationReason::TimeLimit,
        TerminationReason::Cancelled,
        TerminationReason::Interrupted,
        TerminationReason::BackendFailure,
    ] {
        let text = execute(
            &request.model,
            request.csp2d_options.clone().unwrap(),
            Arc::new(Fake(
                move |model: &LinearTriadModel, _: &SolveOptions<'_>| report(model, reason),
            )),
            &SolveOptions {
                cancellation_handle: Some(&handle),
                ..Default::default()
            },
        )
        .unwrap();
        let decoded = decode_csp2d_execution_report(&text, &request.model).unwrap();
        assert_eq!(
            decoded.production.is_some(),
            reason == TerminationReason::Completed
        );
        assert_eq!(
            decoded.summary.stage_count,
            if reason == TerminationReason::Completed {
                2
            } else {
                1
            }
        );
        assert_eq!(
            decoded.summary.stop,
            match reason {
                TerminationReason::Completed => Csp2dExecutionStop::IterationLimit,
                TerminationReason::TimeLimit => Csp2dExecutionStop::TimeLimit,
                TerminationReason::Cancelled => Csp2dExecutionStop::Cancelled,
                _ => Csp2dExecutionStop::MasterStopped,
            }
        );
    }
}

#[test]
fn precancellation_expired_budget_and_backend_failure_never_generate_substitute_production() {
    let request = request();
    for cancel in [false, true] {
        let handle = SolveHandle::new();
        if cancel {
            handle.cancel(CancellationOrigin::External);
        }
        let solver = Arc::new(Fake(
            |_: &LinearTriadModel,
             _: &SolveOptions<'_>|
             -> ospf_rust_core::Result<SolveReport<f64>> {
                panic!("stopped execution must not call the solver")
            },
        ));
        let text = execute(
            &request.model,
            request.csp2d_options.clone().unwrap(),
            solver,
            &SolveOptions {
                cancellation_handle: Some(&handle),
                time_limit: Some(if cancel {
                    Duration::from_secs(60)
                } else {
                    Duration::ZERO
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let result = decode_csp2d_execution_report(&text, &request.model).unwrap();
        assert!(result.production.is_none());
        assert_eq!(result.summary.stage_count, 0);
        assert_eq!(
            result.summary.stop,
            if cancel {
                Csp2dExecutionStop::Cancelled
            } else {
                Csp2dExecutionStop::TimeLimit
            }
        );
    }
    let handle = SolveHandle::new();
    assert!(
        execute(
            &request.model,
            request.csp2d_options.unwrap(),
            Arc::new(Fake(|_: &LinearTriadModel, _: &SolveOptions<'_>| {
                Err(
                    ospf_rust_core::SolverError::NotAvailable("test runtime unavailable".into())
                        .into(),
                )
            })),
            &SolveOptions {
                cancellation_handle: Some(&handle),
                ..Default::default()
            }
        )
        .is_err()
    );
}

#[test]
fn failed_workers_retain_diagnostics_without_substitute_reports_or_leaked_capacity() {
    let engine = NativeEngine::new(1);
    for panic in [false, true] {
        let request = request();
        let source = request.model.clone();
        let configuration = request.csp2d_options.clone().unwrap();
        let solver = Arc::new(Fake(
            move |_: &LinearTriadModel,
                  _: &SolveOptions<'_>|
                  -> ospf_rust_core::Result<SolveReport<f64>> {
                if panic {
                    panic!("CSP2D test backend panic");
                }
                Err(ospf_rust_core::SolverError::NotAvailable(
                    "CSP2D test runtime unavailable".into(),
                )
                .into())
            },
        ));
        let submitted = engine
            .start_encoded(request, move |options| {
                execute(&source, configuration, solver, options)
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let view = loop {
            let view = engine.get(&submitted.id).unwrap();
            if view.status != JobStatus::Running {
                break view;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert_eq!(view.status, JobStatus::Failed);
        assert!(view.report_json.is_none());
        let error = view.error.unwrap();
        if panic {
            assert_eq!(error.code, "SolverPanic");
        } else {
            assert!(error.message.contains("CSP2D test runtime unavailable"));
        }
        let retained = engine.cancel(&submitted.id).unwrap();
        assert_eq!(retained.status, JobStatus::Failed);
        assert!(retained.report_json.is_none());
        engine.release(&submitted.id).unwrap();
        assert_eq!(engine.get(&submitted.id).unwrap_err().code, "NotFound");
    }
}

#[test]
fn cancellation_waits_for_the_actual_child_and_completed_results_win_late_cancel() {
    let request = request();
    let source = request.model.clone();
    let engine = NativeEngine::new(1);
    let (entered_tx, entered_rx) = sync_channel(1);
    let (finish_tx, finish_rx) = sync_channel(1);
    let finish_rx = Mutex::new(finish_rx);
    let solver = Arc::new(Fake(
        move |model: &LinearTriadModel, options: &SolveOptions<'_>| {
            entered_tx.send(()).unwrap();
            finish_rx.lock().unwrap().recv().unwrap();
            assert!(options.cancellation_handle.unwrap().is_cancelled());
            report(model, TerminationReason::Cancelled)
        },
    ));
    let configuration = request.csp2d_options.clone().unwrap();
    let copy = source.clone();
    let submitted = engine
        .start_encoded(request, move |options| {
            execute(&copy, configuration, solver, options)
        })
        .unwrap();
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        engine.cancel(&submitted.id).unwrap().status,
        JobStatus::Running
    );
    assert_eq!(engine.release(&submitted.id).unwrap_err().code, "Busy");
    finish_tx.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let view = loop {
        let view = engine.get(&submitted.id).unwrap();
        if view.status != JobStatus::Running {
            break view;
        }
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    };
    assert_eq!(view.status, JobStatus::Completed, "{:?}", view.error);
    let text = view.report_json.unwrap();
    assert_eq!(
        decode_csp2d_execution_report(&text, &source)
            .unwrap()
            .summary
            .stop,
        Csp2dExecutionStop::Cancelled
    );
    assert_eq!(
        engine.cancel(&submitted.id).unwrap().report_json.as_ref(),
        Some(&text)
    );
    engine.release(&submitted.id).unwrap();
    assert_eq!(engine.get(&submitted.id).unwrap_err().code, "NotFound");
}

#[test]
fn completed_final_incumbent_is_not_rewritten_when_parent_cancellation_arrives_late() {
    let request = request();
    let parent = SolveHandle::new();
    let captured = parent.clone();
    let solver = Arc::new(Fake(
        move |model: &LinearTriadModel, _: &SolveOptions<'_>| {
            if model.has_integer_variables() {
                captured.cancel(CancellationOrigin::External);
            }
            report(model, TerminationReason::Completed)
        },
    ));
    let text = execute(
        &request.model,
        request.csp2d_options.unwrap(),
        solver,
        &SolveOptions {
            cancellation_handle: Some(&parent),
            ..Default::default()
        },
    )
    .unwrap();
    let decoded = decode_csp2d_execution_report(&text, &request.model).unwrap();
    assert!(parent.is_cancelled());
    assert_eq!(decoded.summary.stop, Csp2dExecutionStop::IterationLimit);
    assert_eq!(
        decoded.summary.integer.unwrap().termination_reason,
        "COMPLETED"
    );
    assert_eq!(decoded.production.unwrap().produced_counts["a"], "3");
}
