# Application Algorithms

:us: English | :cn: [简体中文](README_ch.md)

This directory contains application-level solving algorithms. The algorithms coordinate model lifecycle, pricing, branching, and policy decisions, while domain modules still own concrete model registration.

## Responsibilities

- Coordinate task and bunch model lifecycle without owning domain expressions.
- Run column-generation iterations, branch-and-price search, callbacks, and optional strong branching.
- Keep search policy, hooks, and iteration state close to the application boundary.

## Modules

- `policy.rs`: reusable column generation policy configuration.
- `task_column_generation.rs`: task-level column generation algorithm.
- `finite_task_pool.rs`: fixed-window finite task-pool lifecycle and runtime adapter.
- `finite_task_pricing.rs`: exact comparison of reported floating-point prices for task candidates.
- `finite_task_shadow_prices.rs`: ordered source-dual validation and task-price extraction for finite task pools.
- `task_shadow_consumer.rs`: ordered task-price consumption through host collection and error protocols.
- `task_service_state.rs`: task-service price, certificate, iteration and finite-pool state, plus ordered refresh publication.
- `triad_snapshot.rs`: ordered validation and materialization of linear model snapshots through host protocols.
- `bunch_column_generation.rs`: bunch-level column generation and branch-and-price adapter.
- `bunch_final_solve.rs`: ordered compiled bunch-model solve and report checks.
- `bunch_schedule_extraction.rs`: ordered bunch-schedule routing and snapshot publication.
- `bunch_shadow_refresh.rs`: ordered bunch LP-relaxation, source-price extraction, current-model validation and publication.
- `bunch_solution_publication.rs`: ordered bunch-solution selection and snapshot construction.
- `finite_bunch_recovery.rs`: ordered finite-bunch coverage and schedule recovery.
- `finite_bunch_selection.rs`: ordered finite-bunch solve orchestration and report publication checks.
- `branch_and_price.rs`: branch-and-price tree search, branching decisions, node callbacks, cut callbacks, and strong branching extension points.

## Public API

- `ColumnGenerationPolicy`
- `TaskColumnGenerationAlgorithm`
- `FiniteTaskCandidate`, `FiniteTaskPoolRuntime`, `FiniteTaskPoolStop`, `run_finite_task_pool`
- `FiniteTaskCertificatePricingRuntime`, `price_certified_finite_task_candidates`
- `FiniteTaskPricingError`, `classify_finite_task_columns`
- `FiniteTaskShadowSnapshot`, `FiniteTaskShadowError`, `PreparedFiniteTaskShadowPrices`, `prepare_finite_task_shadow_prices`, `TaskShadowRowError`, `extract_task_shadow_prices_flt64`
- `TaskShadowConsumerKind`, `TaskShadowConsumerLocal`, `TaskShadowConsumerRuntime`, `consume_task_shadow_prices`
- `TaskServiceState`, `TaskShadowRefreshRuntime`, `publish_task_shadow_refresh`
- `GanttTriadRuntime`, `GanttTriadSnapshot`, `GanttTriadLocal`, `GanttTriadLiteral`, `GanttTriadCollection`, `GanttTriadAllowed`, `GanttTriadInvalid`, `materialize_gantt_triad`, `gantt_triad_upper_bound`
- `BunchShadowExtractionRuntime`, `BunchShadowRefreshRuntime`, `extract_bunch_shadow_prices`, `refresh_bunch_shadow_prices`
- `BunchFinalSolveLocal`, `BunchFinalSolveInvalid`, `BunchFinalSolveRuntime`, `solve_bunch_final`
- `BunchScheduleLocal`, `BunchScheduleRuntime`, `extract_bunch_schedule`
- `TaskScheduleLocal`, `TaskScheduleExtractionRuntime`, `route_task_schedule`
- `BunchPublicationLocal`, `BunchPublicationRuntime`, `BunchSolutionItemRuntime`, `publish_bunch_solutions`, `build_bunch_solution`, `build_bunch_assignment`
- `FiniteBunchRecoveryLocal`, `FiniteBunchRecoveryRuntime`, `FiniteBunchCoverageRuntime`, `recover_finite_bunch`, `finite_bunch_task_uncovered`
- `FiniteBunchLocal`, `FiniteBunchSelectionRuntime`, `select_finite_bunch`, `FiniteBunchReportInvalid`, `FiniteBunchReportRuntime`, `validate_finite_bunch_report`
- `BunchBranchAndPriceAlgorithm`
- `BunchCGPolicy`
- `BranchAndPriceTreeSearch`
- `BranchSearchConfig`
- `BranchSearchHooks`
- `StrongBranchingStrategy`
- `BranchCutCallback`
- `BranchNodeCallback`

## Extension Points

Algorithms in this directory should orchestrate existing contexts and services. They may manage lifecycle snapshots, warm-start state, node search order, and callback dispatch, but domain-specific constraints and objectives should remain in `src/domain`.

`run_finite_task_pool` drives ordered batches through a `FiniteTaskPoolRuntime`, which supplies model construction, certified pricing, publication, cancellation, and the host clock. A runtime must discard unpublished models on request and commit a prepared batch atomically. Candidate values are generic host handles or snapshots; time passed to the solver adapter is in seconds. Finite-pool exhaustion only concerns the supplied candidates and does not certify global pricing or integer optimality.

`classify_finite_task_columns` compares candidate costs and reported floating-point duals as exact binary rationals, with a strict minimization threshold. It does not validate a certificate and must not replace model-bound certified pricing.

`prepare_finite_task_shadow_prices` reads current source identities through a caller-supplied certificate provider, preserving source order and the first provider failure, then validates the pre-solve export and solution length. The caller must validate the export structure before constructing `FiniteTaskShadowSnapshot` and ensure that the provider checks certificate provenance. The prepared result exposes the complete source prices and uses the existing task-compilation context for numerically ordered task prices. The caller may infer an omitted task count through its own string protocol before requesting task prices.

`extract_task_shadow_prices_flt64` is the solver-value boundary for task prices. When row names are supplied, it first rejects duplicate source indices, then mismatched counts, then duplicate or unknown row names; duals follow the supplied row order, including when source indices are sparse. Without row names it uses the supplied indices directly, preserving shared and out-of-range indices. This raw-value entry does not establish certificate provenance.

`consume_task_shadow_prices` gathers the current constraint names, rejects unknown duals, selects the task count, builds row indices, and returns task prices in host-sorted order. The public entry infers a count even when one was explicitly supplied; the triad entry infers only when it was omitted and maps designated extraction failures through the host. The runtime supplies collection, formatting, callback and error protocols; this consumer does not establish dual-certificate provenance.

`TaskServiceState` holds published prices, complete duals, a certificate, iteration and finite-pool flags using host-supplied value types. Its replacement and reset methods return displaced values so a host can release them outside its state lock. `publish_task_shadow_refresh` calls the runtime in publication order, including the host's numeric increment and limit comparison; an error leaves the preceding publications intact.

`materialize_gantt_triad` validates the objective, variables, rows and referenced variable names in order, then passes the ordered fields to `GanttTriadRuntime::success`. A missing lower bound becomes zero; `gantt_triad_upper_bound` gives a binary variable with no upper bound one and uses the host's infinity for other kinds. Relaxation changes the reported variable kind to continuous while preserving that original upper-bound rule. The runtime supplies host attribute, collection, numeric, result and error protocols; the algorithm does not register domain models or choose a solver.

`refresh_bunch_shadow_prices` exports and solves the originally requested model, reads its source-row duals in order, and then validates those prices against the current model's triad. Callbacks may replace that current model during the solve or price reads. The runtime preserves host object, numeric, collection, result and cancellation protocols, including partial state publication when a later callback fails. `extract_bunch_shadow_prices` separately validates the current constraint names and copies the supplied real duals.

`solve_bunch_final` controls model and cancellation checks, the compiled solve, report validation, value-count comparison and selected-column extraction. The runtime supplies host result, comparison, collection and error protocols. The caller provides the solver and model; this function does not establish a global optimality certificate.

`extract_bunch_schedule` checks model and problem registration and solver results, then routes to finite-column recovery or compiled-model solve and recovery. The host supplies field, constructor, result and error protocols; cancellation validation belongs to the caller's boundary.

`route_task_schedule` checks model and problem registration, solver results and cancellation, then selects finite task-column or compiled-model extraction. Solver failures keep their original result identity, triad failures are mapped only on the compiled path, and the host retains the former locals for exception and object-lifetime compatibility. Public time-limit, cancellation-type and progress-callable checks remain outside the routing function.

`publish_bunch_solutions` selects the finite-column or compiled-model route, checks results in order and constructs bunch and assignment snapshots through the host runtime. The host supplies iteration, constructors and errors. `recover_finite_bunch` validates the report and task coverage before publishing the recovered schedule; `finite_bunch_task_uncovered` uses host iteration, hashing and equality. Both operate on supplied finite columns without certifying complete pricing.

`select_finite_bunch` orders problem and unit checks, solver invocation, cancellation, infeasibility, report validation and selection extraction. `validate_finite_bunch_report` checks solution presence, termination and objective in that order. The runtimes provide host object, callback, result and error protocols; these functions do not certify optimality or choose a solver.

`price_certified_finite_task_candidates` prepares coefficients before reading pricing evidence, requires the host to match the evidence to the current model, and invokes certified pricing only after that check. Host callbacks retain their own value, error, and numeric protocols.

## Lifecycle and Data Flow

Column-generation algorithms build or refresh master models, ask pricing services for new columns, record iteration snapshots, and stop when policy thresholds are met. Branch-and-price wraps the bunch column-generation flow with node selection, branching decisions, cuts, and callback hooks.

## Verification

Use `cargo test -p ospf-rust-framework-gantt-scheduling --lib` and focus on task column generation, bunch column generation, and branch-and-price tests.

## Related Directories

- [`../service`](../service/README.md)
- [`../../domain/bunch_compilation`](../../domain/bunch_compilation/README.md)
- [`../../domain/bunch_generation`](../../domain/bunch_generation/README.md)
- [`../../domain/task_compilation`](../../domain/task_compilation/README.md)
