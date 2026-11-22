//! 常用建模入口预导入模块
//! Prelude module for common modeling entry points

pub use crate::analysis::{
    ACTIVITY_REPORT_SCHEMA_VERSION, ActivityConfig, ActivityEvidence, ActivityGroupSummary,
    ActivityStatus, ActivitySummary, AdaptivePerturbationConfig, AdaptivePerturbationOutcome,
    AlternativeImprovementPlan, AnalysisCacheKind, AnalysisCapability, AnalysisCapabilitySupport,
    AnalysisStatus, BoundSide, CONFLICT_REPORT_SCHEMA_VERSION, CapabilityMatrix, CapabilitySupport,
    ConflictAnalysisOptions, ConflictAnalyzer, ConflictCache, ConflictExplanation,
    ConflictGroupSummary, ConflictMinimality, ConflictValidity, ConflictVerification,
    ConstraintActivity, ConstraintActivityAdapter, ConstraintActivityAnalyzer,
    ConstraintActivityReport, ConstraintId, ConstraintPerturbationAdapter,
    ConstraintPerturbationAnalysisAdapter, ConstraintPerturbationAnalysisRequest,
    ConstraintPerturbationAnalyzer, ConstraintPerturbationCache, ConstraintPerturbationObservation,
    ConstraintPerturbationPolicy, ConstraintPerturbationReport, ConstraintProgrammingFeature,
    ConstraintProgrammingFixedIntegerLpAdapter, ConstraintProgrammingSupport, CorrectionCandidate,
    CorrectionSet, CriticalConstraintAnalysisOptions, CriticalConstraintAnalysisPipeline,
    CriticalConstraintAnalysisSession, CriticalityKind, CriticalityObservation, CriticalityProfile,
    DiagnosticSource, FixedIntegerIncumbentScope, FixedIntegerLpAdapter,
    FixedIntegerLpAnalysisAdapter, FixedIntegerLpAnalysisRequest, FixedIntegerLpModel,
    FixedIntegerLpScope, FixedIntegerLpSensitivityAnalyzer, FixedIntegerLpSensitivityCache,
    FixedIntegerLpSensitivityConfig, LocalConstraintSensitivity, LocalConstraintSensitivityReport,
    MULTI_TARGET_ANALYSIS_REPORT_SCHEMA_VERSION, MinimalBlockingSet, MinimalConflictAnalyzer,
    MultiTargetAnalysisOptions, MultiTargetAnalysisReport, MultiTargetAnalysisResult,
    MultiTargetAnalyzer, ObjectiveId, ObjectiveTarget, ObjectiveTargetRelation,
    PerturbationObservation, PerturbationPolicy, RelaxabilityPolicy, RelaxationCost,
    RemovalTestObservation, SensitivityScope, SolverModelType, VariableBoundActivity,
    VariableBoundRef, VariableDomainRef, alternative_improvement_plans_from_conflict,
    analyze_criticality_targets, analyze_targets, build_criticality_profile,
    correction_sets_from_conflict, linear_constraint_ids, minimal_correction_set,
    relaxation_plans_for_result, relaxation_recommendations_from_conflict, weighted_correction_set,
    weighted_correction_sets_from_conflict,
};
pub use crate::error::{
    CoreError, ModelError, Result, SolverError, SolverErrorClass, VariableError,
};
pub use crate::model::basic::{ConstraintPriority, ConstraintPriorityStats};
pub use crate::model::intermediate::{
    BasicLinearTriadModel, BasicQuadraticTetradModel, DumpOptions, LPExportableModel,
    LinearElasticBuilder, LinearTriadMaterializationError, LinearTriadMaterializationInput,
    LinearTriadMaterializationPlan, LinearTriadMaterializedConstraint,
    LinearTriadMaterializedConstraintSense, LinearTriadMaterializedTerm,
    LinearTriadMaterializedVariable, LinearTriadMaterializedVariableType, LinearTriadModel,
    LinearTriadModelView, ModelFileFormat, QuadraticElasticBuilder, QuadraticTetradModel,
    QuadraticTetradModelView, SparseMatrix, SparseVector, dump_batch, dump_lp_batch,
    dump_opm_batch, plan_linear_triad_materialization,
};
pub use crate::model::{
    ConstraintGroup, ConstraintRelation, LinearConstraint, LinearConstraintInput,
    LinearExpressionBuilder, LinearInequality, MetaModel, ModelBuildingStage, ModelBuildingStatus,
    ModelBuildingStatusCallback, Objective, ObjectiveCategory, QuadraticConstraint,
    QuadraticInequality, SubObjective, SymbolicLinearInequality, SymbolicQuadraticInequality,
};
pub use crate::solver::iis::{IISConfig, LinearIISModel};
#[cfg(feature = "async")]
pub use crate::solver::{
    AsyncSolveOptions, AsyncSolver, SolveJoinHandle, SolveReportJoinHandle,
    solve_async_report_with_callback, solve_async_report_with_options, solve_async_with_callback,
    solve_async_with_options, spawn_solve, spawn_solve_report, spawn_solve_report_with_options,
    spawn_solve_with_callback, spawn_solve_with_options,
};
pub use crate::solver::{
    ConfigurableSolver, FeasibleSolverOutput, Flt64MultiSolutionOutput, LinearSolver,
    MultiSolutionOutput, ProblemStatus, QuadraticSolver, SolveOptions, SolveOptionsBuilder,
    SolveProof, SolveReport, SolveReportWithIIS, SolveSolution, SolveStatistics, SolveTrace,
    SolveValue, SolveValueConversionPolicy, Solver, SolverConfig, SolverExt, SolverInfo,
    SolverOutput, SolverOutputWithIIS, SolverStatus, SolvingStatus, SolvingStatusCallback,
    TerminationReason,
};
pub use crate::symbol::flatten::{Linear, LinearMonomial, Quadratic, QuadraticMonomial};
pub use crate::symbol::function::*;
pub use crate::token::{
    AnyVariable, ConcurrentTokenList, ConcurrentTokenTable, Token, TokenList, TokenTable,
};
pub use crate::variable::*;
