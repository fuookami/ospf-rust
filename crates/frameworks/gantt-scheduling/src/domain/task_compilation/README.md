# Task Compilation

:us: English | :cn: [简体中文](README_ch.md)

This directory contains task-compilation model components, context wrappers, and limits pipelines. It maps Kotlin `gantt-scheduling-domain-task-compilation-context`.

## Responsibilities

- Register task assignment variables and switch variables into `MetaModel`.
- Build time variables, makespan, and solution-summary structures.
- Analyze solver solutions back into task scheduling results.
- Provide constraint and objective pipelines for delays, advances, cost, makespan, and switch behavior.

## Modules

- `adapter.rs`: variable array helpers and expression builders.
- `context.rs`: task compilation contexts and aggregation wrappers.
- `constraint_programming.rs`: production CP assignment/NoOverlap model component.
- `iterative.rs`: iterative compilation state.
- `model.rs`: compilation, task time, makespan, switch, and solution models.
- `objective.rs`: shared task objective names and host-protocol validation.
- `service/limits.rs`: constraint and objective pipelines.
- `service/mod.rs`: service re-exports and analyzers.

## Public API

- `Compilation`
- `NoOverlapConstraintProgrammingComponent`
- `NoOverlapTask`
- `TaskTime`
- `Makespan`
- `Switch`
- `TaskSolution`
- `TaskSolutionSummary`
- `TaskTimeInfo`
- `TaskCompilationObjective`, `TaskObjectiveValidationRuntime`, `validate_task_objective`
- `SolutionAnalyzer`
- `IterativeTaskCompilation`
- `IterativeTaskCompilationContext`
- `BasicTaskCompilationContext`
- `TaskCompilationConstraint`
- `ExecutorCompilationConstraint`
- `TaskConflictConstraint`
- `TaskTimeConflictConstraint`
- `TaskDelayTimeConstraint`
- `TaskAdvanceTimeConstraint`
- `TaskOverMaxDelayTimeConstraint`
- `TaskOverMaxAdvanceTimeConstraint`
- `TaskDelayLastEndTimeConstraint`
- `TaskAdvanceEarliestEndTimeConstraint`
- `TaskExecutorCostMinimization`
- `TaskCostMinimization`
- `MakespanMinimization`
- `SwitchCostMinimization`
- `SwitchTimeMinimization`
- `TaskDelayTimeMinimization`
- `TaskAdvanceTimeMinimization`
- `ExecutorCostMinimization`
- `ExecutorLeisureMinimization`

## Extension Points

Add task-compilation behavior through compilation contexts, iterative compilation state, solution analyzers, and limit pipelines for assignment, conflict, time, cost, makespan, or switch behavior. Keep task vocabulary in `task` and bunch-level columns in `bunch_compilation`.

`TaskCompilationObjective` owns the names `rank` and `makespan_cost` used by task compilation and finite task models. `from_name` selects an objective by exact Rust string; `validate_task_objective` supplies the same names to a host runtime for membership and error handling, preserving host-defined comparison and formatting protocols before other model inputs are converted.

The CP component is a separate model-component boundary: `from_compilation` converts task and
executor identities plus explicit `i64` durations into an immutable core snapshot containing
assignment `ExactlyOne`, fixed-duration intervals, and `NoOverlap`. Solver selection and
`ExactLowering` remain outside this domain module; native optional/variable-duration interval
support is `Unsupported`, and Cumulative raw handlers are `Conditional`.

## Lifecycle and Data Flow

Compilation contexts register assignment, timing, switch, and makespan variables into `MetaModel`; iterative contexts maintain dynamic compilation state; limit pipelines add constraints and objectives; analyzers convert solver values into task solutions and summaries.

`IterativeTaskCompilation` binds the `MetaModel` lifecycle identity on first registration. Registering the same model again is idempotent, while reuse across models returns a structured error. Additions commit as model transactions. Removal rejects unknown or retired indices, then fixes old variables at zero, removes objective terms, updates accumulated expressions, and rebuilds intermediate symbols in one transaction. Retired identities are not reused; adding the same task-executor pair again allocates a fresh column and model variable.

The CP path follows the same ownership boundary: the task-compilation component builds the
snapshot, while application code supplies the CP solver and consumes the unified `SolveReport`.

## Verification

Use `cargo test -p ospf-rust-framework-gantt-scheduling --lib` when changing task variable registration, iterative state, limit pipelines, or solution analysis.

## Related Directories

- [`../task`](../task/README.md)
- [`../capacity_scheduling`](../capacity_scheduling/README.md)
- [`../../application/algorithm`](../../application/algorithm/README.md)
