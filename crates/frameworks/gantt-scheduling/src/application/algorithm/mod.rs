//! 列生成算法模块 / Column generation algorithm module
//!
//! 实现任务级和束级的列生成算法和分支定价算法。
//! Implements task-level and bunch-level column generation and branch-and-price algorithms.

pub mod branch_and_price;
pub mod bunch_column_generation;
pub mod bunch_final_solve;
pub mod bunch_schedule_extraction;
pub mod bunch_shadow_refresh;
pub mod bunch_solution_publication;
pub mod external_solve;
pub mod finite_bunch_recovery;
pub mod finite_bunch_selection;
pub mod finite_task_pool;
pub mod finite_task_pricing;
pub mod finite_task_shadow_prices;
pub mod model_replacement;
pub mod policy;
pub mod service_lifecycle;
pub mod task_column_generation;
pub mod task_pricing;
pub mod task_schedule_extraction;
pub mod task_service_state;
pub mod task_shadow_consumer;
pub mod task_shadow_input;
pub mod task_shadow_refresh;
pub mod task_stop_controls;
pub mod triad_snapshot;

pub use branch_and_price::{
    BranchAndPriceTreeSearch, BranchCutAction, BranchCutCallback, BranchDecision, BranchDirection,
    BranchNode, BranchNodeCallback, BranchNodeConclusion, BranchNodeSolveOutput, BranchNodeStatus,
    BranchSearchConfig, BranchSearchHooks, BranchSearchOrder, BranchSearchResult,
    NoopBranchCutCallback, NoopBranchNodeCallback, NoopStrongBranching, StrongBranchCandidate,
    StrongBranchingStrategy,
};
pub use bunch_column_generation::{
    BranchGroup, BranchGroupTracker, BunchBranchAndPriceAlgorithm, BunchCGPolicy,
    BunchPricingRequest,
};
pub use bunch_final_solve::{
    BunchFinalSolveInvalid, BunchFinalSolveLocal, BunchFinalSolveRuntime, solve_bunch_final,
};
pub use bunch_schedule_extraction::{
    BunchScheduleLocal, BunchScheduleRuntime, extract_bunch_schedule,
};
pub use bunch_shadow_refresh::{
    BunchShadowExtractionRuntime, BunchShadowLocal, BunchShadowRefreshRuntime,
    extract_bunch_shadow_prices, refresh_bunch_shadow_prices,
};
pub use bunch_solution_publication::{
    BunchPublicationLocal, BunchPublicationRuntime, BunchSolutionItemRuntime,
    build_bunch_assignment, build_bunch_solution, publish_bunch_solutions,
};
pub use external_solve::{
    ExternalShadowRefreshRuntime, ExternalSolveRuntime, ExternalSolveStatus,
    refresh_external_shadow_prices, solve_external,
};
pub use finite_bunch_recovery::{
    FiniteBunchCoverageRuntime, FiniteBunchRecoveryLocal, FiniteBunchRecoveryRuntime,
    finite_bunch_task_uncovered, recover_finite_bunch,
};
pub use finite_bunch_selection::{
    FiniteBunchLocal, FiniteBunchReportInvalid, FiniteBunchReportRuntime,
    FiniteBunchSelectionRuntime, select_finite_bunch, validate_finite_bunch_report,
};
pub use finite_task_pool::{
    FiniteTaskCandidate, FiniteTaskCertificatePricingRuntime, FiniteTaskPoolModelRuntime,
    FiniteTaskPoolRuntime, FiniteTaskPoolStop, commit_finite_task_add, discard_finite_task_models,
    prepare_finite_task_add, price_certified_finite_task_candidates, publish_finite_task_model,
    run_finite_task_pool,
};
pub use finite_task_pricing::{FiniteTaskPricingError, classify_finite_task_columns};
pub use finite_task_shadow_prices::{
    FiniteTaskShadowError, FiniteTaskShadowSnapshot, PreparedFiniteTaskShadowPrices,
    TaskShadowRowError, extract_task_shadow_prices_flt64, prepare_finite_task_shadow_prices,
};
pub use model_replacement::{
    GanttModelReplacementKind, GanttModelReplacementRuntime, replace_gantt_model,
};
pub use policy::ColumnGenerationPolicy;
pub use service_lifecycle::{
    GanttColumnChange, GanttServiceFinalizeRuntime, GanttServiceKind, GanttServiceLifecycleRuntime,
    GanttServiceObjective, add_gantt_columns, finalize_gantt_service, register_gantt_service,
    remove_gantt_columns,
};
pub use task_column_generation::TaskColumnGenerationAlgorithm;
pub use task_pricing::{
    BareTaskPricingAlgorithm, ExplicitTaskPricingAlgorithm, TaskPricingRunOutcome,
};
pub use task_schedule_extraction::{
    FiniteTaskRecoveryInvalid, FiniteTaskRecoveryLocal, FiniteTaskRecoveryRuntime,
    TaskFinalSolveInvalid, TaskFinalSolveLocal, TaskFinalSolveRuntime,
    TaskScheduleExtractionRuntime, TaskScheduleLocal, recover_finite_task, route_task_schedule,
    solve_task_final,
};
pub use task_service_state::{
    TaskServiceResetRuntime, TaskServiceState, TaskShadowRefreshRuntime, clear_task_service_prices,
    publish_task_shadow_refresh, reset_task_service_columns, reset_task_service_pool,
    reset_task_service_problem,
};
pub use task_shadow_consumer::{
    TaskShadowConsumerKind, TaskShadowConsumerLocal, TaskShadowConsumerRuntime,
    consume_task_shadow_prices,
};
pub use task_shadow_input::{
    TaskShadowInputError, TaskShadowInputRuntime, prepare_task_shadow_input,
    task_shadow_less_than_zero,
};
pub use task_shadow_refresh::{
    TaskShadowSolveLocal, TaskShadowSolveRuntime, refresh_task_shadow_prices,
};
pub use task_stop_controls::{
    BunchShadowEntryLocal, BunchShadowEntryRuntime, TaskColumnGenerationEntryLocal,
    TaskColumnGenerationEntryRuntime, TaskShadowEntryLocal, TaskShadowEntryRuntime,
    TaskTimeLimitInvalid, TaskTimeLimitRuntime, prepare_task_column_generation_entry,
    refresh_bunch_shadow_price_entry, refresh_task_shadow_price_entry, validate_task_time_limit,
};
pub use triad_snapshot::{
    GanttExternalTriad, GanttTriadAllowed, GanttTriadCollection, GanttTriadInvalid,
    GanttTriadLiteral, GanttTriadLocal, GanttTriadRuntime, GanttTriadSnapshot,
    gantt_triad_upper_bound, matches_gantt_external_triad, materialize_gantt_triad,
};
