//! 任务束编译上下文 / Bunch compilation context
//!
//! 映射 Kotlin `gantt-scheduling-domain-bunch-compilation-context` 子模块。
//! 实现列生成主问题的编译模型、聚合、约束和目标。
//!
//! Maps the Kotlin `gantt-scheduling-domain-bunch-compilation-context` submodule.
//! Implements compilation model, aggregation, constraints, and objectives for the column generation master problem.

pub mod bare_constraints;
pub mod bare_context;
pub mod bare_model;
pub mod context;
pub mod finite_candidate;
pub mod finite_work;
pub mod iterative;
pub mod master;
pub mod model;
pub mod service;
pub mod slot_based;
pub mod solution_analysis_protocol;
pub mod validation;

pub use bare_constraints::RemainingCapacityBackend as BunchRemainingCapacityBackend;
pub use bare_constraints::{
    BareBunchAmountTerm, BareBunchAssignment, BareBunchCapacity, BareBunchCapacityConstraint,
    BareBunchDemandSatisfaction, BareBunchKey, BareBunchQualityTerm,
    aggregation_remaining_capacity, amount_objective_terms, assignment_index,
    assignment_indices_for_item, bunch_keys, capacity_constraints, capacity_key_index,
    demand_constraints, over_capacity_indices, quality_objective_terms, remaining_capacity,
    total_demand_for_bunch,
};
pub use bare_context::{BareBunchColumnRegistry, BareBunchCompilationContext};
pub use bare_model::{
    BunchCompilationColumn, BunchCompilationSelection, BunchCompilationSolve,
    BunchCompilationStructure, BunchReportValidationError,
    compile_structure as compile_bunch_compilation,
    recover_model_values as recover_bunch_compilation_model_values,
    recover_solve as recover_bunch_compilation_solve,
    register_model as register_bunch_compilation_model,
    select_model_columns as select_bunch_compilation_model_columns, validate_column_batch,
    validate_column_batch_with_cancellation,
    validate_columns as validate_bunch_compilation_columns,
    validate_report_values as validate_bunch_report_values,
};
pub use context::{
    BasicBunchCompilationContext, BunchShadowPricePipeline, IterativeBunchCompilationContext,
    TaskShadowPriceKey,
};
pub use finite_work::{FiniteBunchWorkError, FiniteBunchWorkShape};
pub use iterative::IterativeBunchCompilation;
pub use master::{BunchExecutorSelection, BunchMasterConfiguration};
pub use model::{
    BunchAggregation, BunchCompilation, BunchEntry, BunchSolution, BunchSolutionSummary,
};
pub use service::limits::ExecutorSlotCompilationConstraint;
pub use slot_based::{
    BasicSlotBasedBunchCompilationContext, SlotBasedBunchCompilationContext,
    SlotBasedCapacityPreSolver, StaticSlotBasedCapacityPreSolver,
};
pub use solution_analysis_protocol::{
    SolutionAnalysisBackend, analyze_quality as analyze_bunch_solution_quality,
    check_feasibility as check_bunch_solution_feasibility,
    compute_utilization as compute_bunch_solution_utilization,
};
