use super::*;
use ospf_rust_bridge::{
    Csp1dBusinessStatus, Csp1dExecutionReportArtifact, JobStatus, ModelKind, NativeBackend,
    decode_csp1d_execution_report, encode_csp1d_problem,
};
use ospf_rust_core::model::intermediate::LinearTriadModel;
use ospf_rust_core::solver::{
    CancellationOrigin, ProblemStatus, SolveFingerprints, SolveReport, SolveSolution,
    SolverCapability, SolverInfo, SolverOutput, linear_model_fingerprint, linear_model_mapping,
};
use std::sync::Mutex;
use std::sync::mpsc::sync_channel;

struct Fake<F>(F);
impl<F: Send + Sync> SolverInfo for Fake<F> {
    fn name(&self) -> &str {
        "csp1d-contract"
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
    let source = encode_csp1d_problem(serde_json::from_str(r#"{"products":[{"id":"p","name":"p","width":[{"value":30,"unit":"mm"}]}],"materials":[{"id":"m","name":"m","widthRange":{"lowerBound":{"value":0,"unit":"cm"},"upperBound":{"value":10,"unit":"cm"}},"machineId":null,"availableBatches":"3"}],"machines":[],"demands":[{"productId":"p","mode":"roll","count":"5"}],"lengthUnit":"cm"}"#).unwrap()).unwrap();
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
        solver: "csp1d".into(),
        model: source,
        model_kind: Some(ModelKind::Csp1d),
        time_limit_ms: Some(1000),
        tuning_options: None,
        cp_options: None,
        serial_options: None,
        parallel_options: None,
        iis_options: None,
        fixed_recourse_options: None,
        column_generation_options: None,
        bpp1d_options: None,
        bpp2d_options: None,
        bpp_loading_options: None,
        csp2d_options: None,
        csp1d_options: Some(Csp1dOptions {
            backend: NativeBackend::Scip,
            algorithm: Csp1dAlgorithm::Milp,
            generation: None,
            iteration_limit: None,
            columns_per_iteration: None,
            pool_limit: None,
        }),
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
        let mut values = vec![0.0; model.num_variables()];
        values[model.num_variables() - 1] = 2.0;
        let mut solution = SolveSolution::vector(values);
        solution.objective_value = Some(2.0);
        builder = builder.solution(solution);
    }
    builder.build()
}

#[test]
fn csp_domain_strategy_options_and_model_kind_are_exclusive() {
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
            bpp2d_options: None,
            bpp_loading_options: None,
            csp2d_options: None,
            csp1d_options: None,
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
    ] {
        assert_eq!(engine.submit(invalid).unwrap_err().code, "InvalidInput");
    }
    for (field, value) in [
        ("iterationLimit", 0),
        ("iterationLimit", 65),
        ("columnsPerIteration", 0),
        ("poolLimit", 513),
        ("poolLimit", 1),
    ] {
        let mut configuration =
            serde_json::to_value(request.csp1d_options.as_ref().unwrap()).unwrap();
        configuration[field] = value.into();
        assert!(
            serde_json::from_value::<Csp1dOptions>(configuration)
                .unwrap()
                .config()
                .is_err()
        );
    }
    let mut unknown = serde_json::to_value(request.csp1d_options.as_ref().unwrap()).unwrap();
    unknown["callback"] = true.into();
    assert!(serde_json::from_value::<Csp1dOptions>(unknown).is_err());
    let descriptor = engine
        .capabilities()
        .backends
        .into_iter()
        .find(|backend| backend.id == "csp1d")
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
}

#[test]
fn workflow_trace_reports_and_source_bound_production_roundtrip_without_status_repair() {
    let request = request();
    let handle = SolveHandle::new();
    let options = SolveOptions {
        cancellation_handle: Some(&handle),
        ..Default::default()
    };
    for reason in [
        TerminationReason::Completed,
        TerminationReason::TimeLimit,
        TerminationReason::Cancelled,
        TerminationReason::BackendFailure,
    ] {
        let text = execute(
            &request.model,
            request.csp1d_options.clone().unwrap(),
            Arc::new(Fake(
                move |model: &LinearTriadModel, _: &SolveOptions<'_>| report(model, reason),
            )),
            &options,
        )
        .unwrap();
        let decoded = decode_csp1d_execution_report(&text, &request.model).unwrap();
        assert_eq!(decoded.summary.stage_count, 1);
        assert!(!decoded.summary.candidate_complete);
        assert_eq!(
            decoded.summary.business_status,
            if reason == TerminationReason::Completed {
                Csp1dBusinessStatus::Feasible
            } else {
                Csp1dBusinessStatus::Failed
            }
        );
        assert_eq!(
            decoded.production.is_some(),
            reason == TerminationReason::Completed
        );
        assert_eq!(
            decoded.summary.stop,
            match reason {
                TerminationReason::Cancelled => Csp1dExecutionStop::Cancelled,
                TerminationReason::TimeLimit => Csp1dExecutionStop::TimeLimit,
                _ => Csp1dExecutionStop::Completed,
            }
        );
        for variant in 0..6 {
            let mut forged: Csp1dExecutionReportArtifact = serde_json::from_str(&text).unwrap();
            match variant {
                0 => forged.source_fingerprint = "foreign".into(),
                1 => {
                    forged.business_status = if decoded.production.is_some() {
                        Csp1dBusinessStatus::Failed
                    } else {
                        Csp1dBusinessStatus::Feasible
                    }
                }
                2 => {
                    forged.plans.pop();
                }
                3 => forged.stages.push(forged.stages[0].clone()),
                4 => {
                    let mut trace: serde_json::Value =
                        serde_json::from_str(&forged.trace_json).unwrap();
                    trace["final_plan_count"] = 100.into();
                    forged.trace_json = serde_json::to_string(&trace).unwrap();
                }
                _ => forged.schema_version = "2.0".into(),
            }
            assert!(
                decode_csp1d_execution_report(
                    &serde_json::to_string(&forged).unwrap(),
                    &request.model
                )
                .is_err(),
                "{reason:?} variant {variant}"
            );
        }
    }
}

#[test]
fn no_initial_columns_precancellation_and_backend_errors_never_fabricate_production() {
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
                panic!("no columns must not invoke a backend")
            },
        ));
        let mut source = crate::csp1d::decode_csp1d_problem(&request.model)
            .unwrap()
            .0;
        source.products[0].width[0].value = 300.0;
        let source = encode_csp1d_problem(source).unwrap();
        let text = execute(
            &source,
            request.csp1d_options.clone().unwrap(),
            solver,
            &SolveOptions {
                cancellation_handle: Some(&handle),
                ..Default::default()
            },
        )
        .unwrap();
        let result = decode_csp1d_execution_report(&text, &source).unwrap();
        assert_eq!(
            result.summary.business_status,
            Csp1dBusinessStatus::NoInitialPlans
        );
        assert_eq!(result.summary.stage_count, 0);
        assert_eq!(
            result.summary.stop,
            if cancel {
                Csp1dExecutionStop::Cancelled
            } else {
                Csp1dExecutionStop::Completed
            }
        );
        assert!(result.production.is_none());
    }
    let handle = SolveHandle::new();
    let text = execute(
        &request.model,
        request.csp1d_options.clone().unwrap(),
        Arc::new(Fake(|_: &LinearTriadModel, _: &SolveOptions<'_>| {
            Err(ospf_rust_core::SolverError::NotAvailable("test runtime unavailable".into()).into())
        })),
        &SolveOptions {
            cancellation_handle: Some(&handle),
            ..Default::default()
        },
    )
    .unwrap();
    let result = decode_csp1d_execution_report(&text, &request.model).unwrap();
    assert_eq!(result.summary.business_status, Csp1dBusinessStatus::Failed);
    assert!(result.production.is_none());
    assert!(
        result
            .artifact
            .trace_json
            .contains("test runtime unavailable")
    );
}

#[test]
fn worker_cancellation_race_retains_real_report_and_job_capacity() {
    for cancel in [false, true] {
        let request = request();
        let source = request.model.clone();
        let configuration = request.csp1d_options.clone().unwrap();
        let engine = NativeEngine::new(1);
        let (entered, ready) = sync_channel(1);
        let (finish, gate) = sync_channel(1);
        let gate = Mutex::new(gate);
        let fake = Arc::new(Fake(
            move |model: &LinearTriadModel, options: &SolveOptions<'_>| {
                entered.send(()).unwrap();
                gate.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
                report(
                    model,
                    if options.cancellation_handle.unwrap().is_cancelled() {
                        TerminationReason::Cancelled
                    } else {
                        TerminationReason::Completed
                    },
                )
            },
        ));
        let job = engine
            .start_encoded(request.clone(), move |options| {
                execute(&source, configuration, fake, options)
            })
            .unwrap();
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(engine.release(&job.id).unwrap_err().code, "Busy");
        assert_eq!(engine.submit(request.clone()).unwrap_err().code, "Busy");
        if cancel {
            engine.cancel(&job.id).unwrap();
        }
        finish.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let view = loop {
            let view = engine.get(&job.id).unwrap();
            if view.status != JobStatus::Running {
                break view;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(view.status, JobStatus::Completed, "{:?}", view.error);
        let decoded =
            decode_csp1d_execution_report(view.report_json.as_ref().unwrap(), &request.model)
                .unwrap();
        assert_eq!(
            decoded.summary.stop,
            if cancel {
                Csp1dExecutionStop::Cancelled
            } else {
                Csp1dExecutionStop::Completed
            }
        );
        assert_eq!(decoded.production.is_some(), !cancel);
        assert_eq!(
            engine.cancel(&job.id).unwrap().report_json,
            view.report_json
        );
        engine.release(&job.id).unwrap();
    }
}
