//! 一维分切领域框架 / CSP1D domain framework
//!
//! 本 crate 承接 Kotlin `ospf-kotlin-framework-csp1d` 的 Rust 迁移。
//! This crate hosts the Rust migration of Kotlin `ospf-kotlin-framework-csp1d`.
//!
//! 目前提供核心领域模型、生成与裸值恢复语义、应用入口及状态合同，后续会继续
//! 对齐 Kotlin 的完整求解行为与扩展点。
//! The crate currently provides core domain models, generation semantics,
//! bare-value recovery, application entry points, and state contracts, and will
//! continue to align with the Kotlin solve behavior and extension points.

pub mod application;
pub mod domain;
pub mod infrastructure;

// 领域错误 re-export（避免与 crate 级 Csp1dError 冲突）
// Domain error re-exports (avoids conflict with crate-level Csp1dError)
pub use domain::error::{
    Csp1dCapabilityError as Csp1dDomainCapabilityError, Csp1dError as Csp1dDomainError,
    Csp1dLifecycleError as Csp1dDomainLifecycleError, Csp1dSolvingError as Csp1dDomainSolvingError,
    Csp1dTypeError as Csp1dDomainTypeError,
};

pub use application::bare_enrichment::{
    BareCsp1dEnrichmentSnapshot, BareCsp1dSolutionEnrichmentState,
};
pub use application::bare_generation::{
    BareCuttingPlan, BareCuttingPlanCollection, BareCuttingPlanGenerator, BareCuttingPlanStrategy,
    BareGenerationConstraints, BareGenerationKnifePruning, BareGenerationLengthPruning,
    BareGenerationProduct, BareProductConstraint, compatible_costar_plan_indices, fill_costars,
};
pub use application::bare_generation_cache::{
    BareConcurrentGenerationMaterialSliceTemplateCache, BareGenerationCanonicalTemplateEntry,
    BareGenerationContribution, BareGenerationMaterialSliceTemplateCache,
    BareGenerationMaterialSliceTemplateEntry, BareGenerationMaterialWidthIndexCache,
    BareGenerationMaterialWidthRangeKey, BareGenerationQuantityCache,
    BareGenerationSliceTemplateCache, BareGenerationTemplate, BareGenerationTemplateReuse,
    BareGenerationWidthEntry, BareGenerationWidthIndex,
};
pub use application::bare_milp::{
    Csp1dBareMilpOutput, Csp1dMilpExecutionError, Csp1dMilpPublication,
    Csp1dMilpPublicationRuntime, csp1d_milp_publication, csp1d_milp_solve_options,
    solve_bare_csp1d_milp,
};
pub use application::bare_milp_callback::{
    Csp1dMilpCallbackRuntime, solve_csp1d_milp_with_callback,
};
pub use application::bare_optimization::{
    CompensatedFloatSum, Csp1dLengthConstraintPolicy, Csp1dLengthObjectivePolicy,
    Csp1dRenderMetrics, Csp1dRenderProduct, Csp1dWasteAggregationPolicy, Csp1dWasteEvaluation,
    Csp1dWasteMetrics, Csp1dWasteObjectivePolicy, Csp1dYieldConstraintPolicy, Csp1dYieldMetrics,
    Csp1dYieldObjectivePolicy, compensated_float_sum, costar_effective_width,
    costar_width_is_positive, csp1d_render_total_cuts, first_shadow_price,
    incompatible_costar_indices, incompatible_costar_pairs, nonnegative_or_zero,
    stable_shadow_prices, utilization_ratio_from_lengths,
};
pub use application::bare_parallelism::{
    BareGenerationParallelism, BareGenerationParallelismConfig,
};
pub use application::bare_produce::{
    BareCsp1dBatchMinimizationPolicy, BareCsp1dDemandConstraintPolicy,
    BareCsp1dMachineConstraintPolicy, BareCsp1dMaterialConstraintPolicy,
    BareCsp1dModelContextShadowPrices, BareCsp1dProduceAggregationMetrics,
    BareCsp1dProduceContextState, BareCsp1dProduceRecord, ProduceAggregationHost,
    ProduceValidityHost, aggregate_production_records, next_production_quantity_with_host,
    produce_is_valid_with_host, produce_values_are_valid_with, production_product_count_with_host,
    production_total_length_with, production_total_quantity_with_host,
};
pub use application::bare_recovery::{
    BareCsp1dRecoveredAssignment, BareCsp1dRecoveredSolution, BareCsp1dRecoveryError,
    recover_bare_cutting_solution,
};
pub use application::bare_render::{
    BareRenderCuttingPlan, BareRenderCuttingPlanMap, BareRenderMaterial, BareRenderMaterialMap,
    BareRenderPlanProduct, BareRenderPlanProductMap, BareRenderProduct, BareRenderProductMap,
    bare_render_label, bare_render_label_position, map_bare_render_cutting_plan,
    map_bare_render_material, map_bare_render_product,
};
pub use application::bare_schedule::{BareCsp1dScheduleBatch, schedule_bare_csp1d_batches};
pub use application::bare_shadow_price::{BareCsp1dShadowPrice, BareCsp1dShadowPriceLifecycle};
pub use application::bare_top_k::{
    BareCsp1dTopKError, BareCsp1dTopKPlan, python_top_k_count, rank_csp1d_cutting_plans,
    select_csp1d_top_k_plans,
};
pub use application::column_object_lifecycle::{Csp1dColumnObjectHost, Csp1dColumnObjectLifecycle};
pub use application::lifecycle::{
    Csp1dColumnGenerationLifecycle, Csp1dColumnLifecycleRecord, Csp1dMilpCompatibilityStatus,
    Csp1dMilpConstraintSpec, Csp1dMilpModelState, Csp1dMilpVariableSpec,
};
pub use application::model::{
    Csp1dAssignment, Csp1dConfiguration, Csp1dKpi, Csp1dKpiKeys, Csp1dProblem, Csp1dProblemBuilder,
    Csp1dSolution, Csp1dSolutionAnalyzer, Csp1dSolutionStatus, Csp1dSolveConfig,
    Csp1dSolveConfigBuilder, DefaultCsp1dSolutionAnalyzer, csp1d_problem, csp1d_solve_config,
};
pub use application::report_solver::{
    Csp1dExecutionOptions, Csp1dMilpBackend, Csp1dNativeBackend, Csp1dSolveStage, Csp1dStageReport,
    validate_csp1d_report,
};
pub use application::service::{
    Csp1dColumnGeneration, Csp1dColumnGenerationRecovery, Csp1dColumnGenerationResult,
    Csp1dColumnGenerationTrace, Csp1dFinalMilpStatus, Csp1dIterationRecord, Csp1dLpSolveResult,
    Csp1dMilp, Csp1dMilpSolveResult, Csp1dMilpSolver, Csp1dRecovery,
    Csp1dRecoveryFallbackDisabledException, Csp1dRecoveryInput, Csp1dRecoveryOptions,
    Csp1dRecoveryResult, Csp1dRecoverySolveException, Csp1dRecoveryStatus, Csp1dRecoveryTrace,
    Csp1dSchedule, Csp1dTerminationReason, Csp1dUnsupportedWarmStartAdapter, Csp1dWarmStart,
    Csp1dWarmStartAdapter, Csp1dWarmStartAdapterInput, Csp1dWarmStartAdapterResult,
    Csp1dWarmStartPlanPoolAdapter, Csp1dWarmStartStatus,
};
pub use application::top_k_object::{Csp1dTopKObjectHost, select_csp1d_top_k_objects};
pub use domain::cutting_plan_generation::{
    CostarFiller, Csp1dCandidateFilter, Csp1dCanonicalKeyOverride, Csp1dDominanceAcceptOverride,
    Csp1dInitialCuttingPlanGenerator, Csp1dIsImprovingJudge, Csp1dPricingBenefitModifier,
    Csp1dPricingCostModifier, Csp1dPricingGenerator, Csp1dPricingInput,
    Csp1dPricingObjectiveConfig, Csp1dWidthFeasibilityCheck, CuttingPlanConstraint,
    CuttingPlanConstraintContext, CuttingPlanGenerationBenchmarkSnapshot,
    CuttingPlanGenerationInput, CuttingPlanGenerationReport, CuttingPlanGenerationStatistics,
    CuttingPlanGenerationStopReason, DFSGenerator, DominanceStrategy, FullSumGenerator,
    GenerationConstraints, GenerationReportMergeOptions, MaxKnifeCountConstraint,
    MaxOverProduceLengthConstraint, MinKnifeCountConstraint, NSameGenerator, NSumGenerator,
    ReducedCostPricingGenerator, SimpleInitialCuttingPlanGenerator, SimplePricingGenerator,
    WidthUpperBoundConstraint, merge_generation_reports, width_feasibility_check_from_policies,
};
pub use domain::length_assignment::{
    DefaultLengthDerivation, LengthAssignment, LengthAssignmentConstraint, LengthAssignmentContext,
    LengthAssignmentInput, LengthAssignmentModelingConfig, LengthAssignmentResult,
    LengthDerivation, LengthSlackAggregation, OverLengthRecord,
};
pub use domain::material::{
    BareCsp1dDomainPolicy, BareCsp1dErrors, BareDomainValueConversion, BareQuantityArithmeticError,
    BareQuantityArithmeticOperation, Costar, Csp1dQuantity, Csp1dShadowPriceKey, CuttingPlan,
    CuttingPlanDemandContribution, CuttingPlanProduction, CuttingPlanSlice,
    DefaultQuantityArithmetic, DemandMode, Machine, MachineBatchShadowPriceKey,
    MachineCapacityShadowPriceKey, Material, MaterialUsageShadowPriceKey, Product, ProductDemand,
    ProductDemandShadowPriceKey, ProductLegacyInput, Production, QuantityArithmetic, QuantityRange,
    RollCountUnit, ShadowPriceMap, SheetCountUnit, WidthRange,
    YieldOverProductionBoundShadowPriceKey, apply_bare_quantity_arithmetic, convert_solver_value,
    cutting_plan_demand_add, cutting_plan_demand_has_contributions, from_f64,
    material_name_position, material_order_by_width, material_registry_is_empty,
    material_width_position, roll_count_unit, shadow_price_key_from_string,
    shadow_price_key_to_string, shadow_price_unit_symbol, sheet_count_unit, to_f64,
    total_product_demand,
};
pub use domain::produce::{
    ContributionKey, Csp1dCGPipeline, Csp1dDefaultShadowPriceMap, Csp1dDomainCalculationContext,
    Csp1dDomainPolicy, Csp1dExtensionMode, Csp1dExtensionSet, Csp1dExtractionPolicy,
    Csp1dFlowContext, Csp1dFlowPolicy, Csp1dGenerationStrategy, Csp1dIncrementalPipeline,
    Csp1dIterativeContext, Csp1dModelContext, Csp1dModelingContext, Csp1dModelingExtension,
    Csp1dModelingMode, Csp1dObjectivePolicy, Csp1dPlanJudgmentContext, Csp1dPricingPolicy,
    Csp1dProduceContext, Csp1dProduceContextBuilder, Csp1dShadowPriceExtractor,
    Csp1dShadowPriceLifecycle, CuttingPlanUsage, DemandConstraintPipeline,
    LengthConstraintPipeline, LengthObjectivePipeline, MachineCapacityUsage,
    MachineConstraintPipeline, MaterialConstraintPipeline, MaterialUsage, Produce,
    ProduceAggregation, ProduceInput, SimpleDomainCalculationContext, WasteObjectivePipeline,
    YieldConstraintPipeline, YieldObjectivePipeline, accept_partial_by_policies,
    allow_recovery_fallback_by_policies, filter_initial_plans_by_policies,
    filter_initial_plans_by_policies_with_context, is_equivalent_by_policies,
    select_termination_by_policies, select_termination_by_policies_with_default,
    should_stop_by_policies,
};
pub use domain::wasting_minimization::{
    ModeledMaterialCost, OverProductionAreaMeasure, RestMaterialMeasure, WasteAggregation,
    WasteAnalysis, WasteMinimizationConfig, WasteMinimizationResult,
};
pub use domain::r#yield::{
    DemandAggregationKey, ModeledOverProduction, ModeledUnderProduction, ProductOutput,
    YieldAggregation, YieldAnalysis, YieldContext, YieldModelingConfig, YieldModelingResult,
    YieldSlackAggregation,
};
pub use infrastructure::dto::{
    RenderCuttingPlanDTO, RenderCuttingPlanProductionDTO, RenderProductionType, RenderSchemaDTO,
};

/// 一维分切错误类型 / CSP1D error type
#[derive(Debug, thiserror::Error)]
pub enum Csp1dError {
    /// 计算错误 / Calculation error
    #[error("calculation error: {message}")]
    Calculation { message: String },

    /// 无效输入 / Invalid input
    #[error("invalid input: {message}")]
    InvalidInput { message: String },

    /// 任意精度整数无法转换为浮点长度因子 / Arbitrary-precision integer cannot become a floating length factor
    #[error("integer cannot be converted to float: {message}")]
    IntegerFloatOverflow { message: String },

    /// 不支持的操作 / Unsupported operation
    #[error("unsupported operation: {message}")]
    Unsupported { message: String },

    /// 恢复 fallback 被禁用 / Recovery fallback disabled
    #[error("{message}")]
    RecoveryFallbackDisabled {
        message: String,
        trace: crate::application::service::Csp1dRecoveryTrace,
    },
}

/// CSP1D 结果类型 / CSP1D result type
pub type Csp1dResult<T> = Result<T, Csp1dError>;
