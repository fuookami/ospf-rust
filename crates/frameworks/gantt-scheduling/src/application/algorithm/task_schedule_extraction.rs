//! Task 调度提取的注册、求解器和路径决策。 / Task schedule routing across registration, solver and recovery paths.

/// 路由期间由宿主持有的局部值。 / Host locals retained while routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum TaskScheduleLocal {
    /// 求解器结果。 / Solver result.
    SolverResult,
    /// 求解器名称。 / Solver name.
    Solver,
    /// 编译模型结果。 / Compiled-model result.
    Triad,
}

/// Task 调度提取的宿主协议。 / Host protocols for task schedule extraction.
pub trait TaskScheduleExtractionRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留局部值。 / Retain a local value.
    fn remember(
        &mut self,
        local: TaskScheduleLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 检查模型。 / Check the model.
    fn has_model(&mut self) -> Result<bool, Self::Error>;
    /// 检查问题。 / Check the problem.
    fn has_problem(&mut self) -> Result<bool, Self::Error>;
    /// 构造未注册错误。 / Construct the unregistered failure.
    fn unregistered(&mut self) -> Result<Self::Value, Self::Error>;
    /// 是否使用调用方求解器。 / Whether to use the caller-supplied solver.
    fn external_mode(&mut self) -> Result<bool, Self::Error>;
    /// 外部求解是否携带不能转交的停止控制。 / Whether external solving has unsupported stop controls.
    fn external_controls(&mut self) -> Result<bool, Self::Error>;
    /// 创建停止控制不受支持的错误。 / Construct the unsupported-controls failure.
    fn external_controls_unsupported(&mut self) -> Result<Self::Value, Self::Error>;
    /// 用调用方求解器提取方案。 / Extract a solution with the caller-supplied solver.
    fn external(&mut self) -> Result<Self::Value, Self::Error>;
    /// 读取求解器结果。 / Read the solver result.
    fn solver(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射绑定失败。 / Map a binding failure.
    fn mapped_failure(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct the cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断是否有活动列。 / Check whether active columns exist.
    fn has_active_columns(&mut self) -> Result<bool, Self::Error>;
    /// 解包已验证时限。 / Unwrap the validated time limit.
    fn time_limit(&mut self) -> Result<Self::Value, Self::Error>;
    /// 提取有限列方案。 / Extract the finite-column solution.
    fn finite(
        &mut self,
        solver: &Self::Value,
        time_limit: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 读取编译模型。 / Read the compiled model.
    fn triad(&mut self) -> Result<Self::Value, Self::Error>;
    /// 提取编译模型方案。 / Extract the compiled-model solution.
    fn native(
        &mut self,
        solver: &Self::Value,
        triad: &Self::Value,
        time_limit: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按既有顺序选择有限列或编译模型提取路径。
/// Select the finite-column or compiled-model extraction path in the established order.
pub fn route_task_schedule<R: TaskScheduleExtractionRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    if !runtime.has_model()? || !runtime.has_problem()? {
        return runtime.unregistered();
    }
    if runtime.external_mode()? {
        if runtime.external_controls()? {
            return runtime.external_controls_unsupported();
        }
        return runtime.external();
    }
    let solver_result = runtime.solver()?;
    runtime.remember(TaskScheduleLocal::SolverResult, &solver_result)?;
    if runtime.failed(&solver_result)? {
        return Ok(solver_result);
    }
    let solver = runtime.unwrap(&solver_result)?;
    runtime.remember(TaskScheduleLocal::Solver, &solver)?;
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    if runtime.has_active_columns()? {
        let time_limit = runtime.time_limit()?;
        return runtime.finite(&solver, &time_limit);
    }
    let triad = runtime.triad()?;
    runtime.remember(TaskScheduleLocal::Triad, &triad)?;
    if runtime.failed(&triad)? {
        return runtime.mapped_failure(&triad);
    }
    let triad = runtime.unwrap(&triad)?;
    let time_limit = runtime.time_limit()?;
    runtime.native(&solver, &triad, &time_limit)
}

/// 编译任务最终求解期间由宿主持有的局部值。 / Host locals retained during the final compiled-task solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum TaskFinalSolveLocal {
    /// 模型结果。 / Model result.
    Model,
    /// 问题结果。 / Problem result.
    Problem,
    /// 取消句柄结果。 / Cancellation-handle result.
    AttemptHandle,
    /// 求解结果。 / Solve result.
    Attempt,
    /// 求解报告。 / Solve report.
    Report,
    /// 恢复结果。 / Recovery result.
    Recovered,
    /// 恢复快照。 / Recovery snapshot.
    Recovery,
}

/// 编译任务最终求解的失败原因。 / Failure reason for a final compiled-task solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskFinalSolveInvalid {
    /// 求解未完成。 / The solve did not complete.
    Incomplete,
    /// 模型不可行。 / The model is infeasible.
    Infeasible,
    /// 报告没有解。 / The report has no solution.
    MissingSolution,
    /// 有时限的求解没有解。 / A time-limited solve has no solution.
    Timeout,
    /// 报告缺少目标值。 / The report has no objective.
    MissingObjective,
    /// 解向量与变量数量不同。 / Solution and variable counts differ.
    ValueCount,
}

/// 编译任务最终求解的宿主协议。 / Host protocols for a final compiled-task solve.
pub trait TaskFinalSolveRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留局部值。 / Retain a local value.
    fn remember(
        &mut self,
        local: TaskFinalSolveLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 获取模型结果。 / Require the model result.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取问题结果。 / Require the problem result.
    fn require_problem(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射绑定失败。 / Map a binding failure.
    fn mapped_failure(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct the cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 创建可选取消句柄。 / Create an optional cancellation handle.
    fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 求解编译模型。 / Solve the compiled model.
    fn solve(
        &mut self,
        solver: &Self::Value,
        model: &Self::Value,
        triad: &Self::Value,
        time_limit: &Self::Value,
        handle: Option<&Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
    /// 读取求解报告。 / Read the solve report.
    fn report(&mut self, attempt: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查报告取消状态。 / Check whether the report is cancelled.
    fn report_cancelled(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查求解未完成状态。 / Check whether the solve is incomplete.
    fn incomplete(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查模型不可行状态。 / Check whether the model is infeasible.
    fn infeasible(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查是否缺少解。 / Check whether the solution is missing.
    fn missing_solution(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查终止原因是否为时限。 / Check whether termination was a time limit.
    fn report_time_limited(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查是否缺少目标值。 / Check whether the objective is missing.
    fn missing_objective(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查解值和变量数量是否一致。 / Check whether value and variable counts match.
    fn value_count_matches(
        &mut self,
        report: &Self::Value,
        triad: &Self::Value,
    ) -> Result<bool, Self::Error>;
    /// 从原生变量值恢复排程。 / Recover the schedule from native values.
    fn recover(
        &mut self,
        problem: &Self::Value,
        triad: &Self::Value,
        report: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 构造指定失败结果。 / Construct the specified failure result.
    fn invalid(
        &mut self,
        reason: TaskFinalSolveInvalid,
        report: Option<&Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
    /// 构造成功结果。 / Construct the success result.
    fn success(
        &mut self,
        problem: &Self::Value,
        report: &Self::Value,
        recovery: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按既有优先级求解编译模型并恢复任务排程。
/// Solve the compiled model and recover the task schedule in the established order.
pub fn solve_task_final<R: TaskFinalSolveRuntime>(
    runtime: &mut R,
    solver: &R::Value,
    triad: &R::Value,
    time_limit: &R::Value,
) -> Result<R::Value, R::Error> {
    let model = runtime.require_model()?;
    runtime.remember(TaskFinalSolveLocal::Model, &model)?;
    if runtime.failed(&model)? {
        return Ok(model);
    }
    let problem = runtime.require_problem()?;
    runtime.remember(TaskFinalSolveLocal::Problem, &problem)?;
    if runtime.failed(&problem)? {
        return Ok(problem);
    }
    let problem = runtime.unwrap(&problem)?;
    runtime.remember(TaskFinalSolveLocal::Problem, &problem)?;
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let handle = runtime.attempt_handle()?;
    if let Some(handle) = &handle {
        runtime.remember(TaskFinalSolveLocal::AttemptHandle, handle)?;
        if runtime.failed(handle)? {
            if runtime.cancelled()? {
                return runtime.cancelled_result();
            }
            return runtime.mapped_failure(handle);
        }
    }
    let attempt = runtime.solve(solver, &model, triad, time_limit, handle.as_ref())?;
    runtime.remember(TaskFinalSolveLocal::Attempt, &attempt)?;
    if runtime.failed(&attempt)? {
        if runtime.cancelled()? {
            return runtime.cancelled_result();
        }
        return runtime.mapped_failure(&attempt);
    }
    let report = runtime.report(&attempt)?;
    runtime.remember(TaskFinalSolveLocal::Report, &report)?;
    if runtime.report_cancelled(&report)? {
        return runtime.cancelled_result();
    }
    if runtime.incomplete(&report)? {
        return runtime.invalid(TaskFinalSolveInvalid::Incomplete, Some(&report));
    }
    if runtime.infeasible(&report)? {
        return runtime.invalid(TaskFinalSolveInvalid::Infeasible, Some(&report));
    }
    if runtime.missing_solution(&report)? {
        let reason = if runtime.report_time_limited(&report)? {
            TaskFinalSolveInvalid::Timeout
        } else {
            TaskFinalSolveInvalid::MissingSolution
        };
        return runtime.invalid(reason, Some(&report));
    }
    if runtime.missing_objective(&report)? {
        return runtime.invalid(TaskFinalSolveInvalid::MissingObjective, Some(&report));
    }
    if !runtime.value_count_matches(&report, triad)? {
        return runtime.invalid(TaskFinalSolveInvalid::ValueCount, Some(&report));
    }
    let recovered = runtime.recover(&problem, triad, &report)?;
    runtime.remember(TaskFinalSolveLocal::Recovered, &recovered)?;
    if runtime.failed(&recovered)? {
        return runtime.mapped_failure(&recovered);
    }
    let recovery = runtime.unwrap(&recovered)?;
    runtime.remember(TaskFinalSolveLocal::Recovery, &recovery)?;
    runtime.success(&problem, &report, &recovery)
}

/// 有限任务列恢复期间由宿主持有的局部值。 / Host locals retained during finite-task recovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum FiniteTaskRecoveryLocal {
    /// 问题结果。 / Problem result.
    Problem,
    /// 已注册问题。 / Registered problem.
    Registered,
    /// 单位结果。 / Units result.
    Units,
    /// 取消句柄结果。 / Cancellation-handle result.
    AttemptHandle,
    /// 求解结果。 / Solve result.
    Solved,
    /// 已解包的求解输出。 / Unwrapped solve output.
    Output,
    /// 求解报告。 / Solve report.
    Report,
    /// 解结果。 / Solution result.
    Solution,
    /// 选中列。 / Selected columns.
    Selection,
    /// 恢复结果。 / Recovery result.
    Recovered,
    /// 恢复快照。 / Recovery snapshot.
    Recovery,
}

/// 有限任务列恢复的失败原因。 / Failure reason for finite-task recovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiniteTaskRecoveryInvalid {
    /// 没有活动列。 / There are no active columns.
    NoColumns,
    /// 模型不可行。 / The model is infeasible.
    Infeasible,
    /// 有时限的求解没有解。 / A time-limited solve has no solution.
    Timeout,
    /// 报告没有解。 / The report has no solution.
    MissingSolution,
    /// 求解未完成。 / The solve did not complete.
    Incomplete,
    /// 报告缺少目标值。 / The report has no objective.
    MissingObjective,
}

/// 有限任务列求解与恢复的宿主协议。 / Host protocols for finite-task solving and recovery.
pub trait FiniteTaskRecoveryRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留局部值。 / Retain a local value.
    fn remember(
        &mut self,
        local: FiniteTaskRecoveryLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 获取问题结果。 / Require the problem result.
    fn require_problem(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射绑定失败。 / Map a binding failure.
    fn mapped_failure(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 判断是否有活动列。 / Check whether active columns exist.
    fn has_active_columns(&mut self) -> Result<bool, Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct the cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 创建任务资源单位结果。 / Create the task-resource units result.
    fn units(&mut self, problem: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建可选取消句柄。 / Create an optional cancellation handle.
    fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 求解当前有限任务列。 / Solve the current finite task columns.
    fn solve(
        &mut self,
        problem: &Self::Value,
        units: &Self::Value,
        solver: &Self::Value,
        time_limit: &Self::Value,
        handle: Option<&Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
    /// 读取求解报告。 / Read the solve report.
    fn report(&mut self, output: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查报告取消状态。 / Check whether the report is cancelled.
    fn report_cancelled(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查模型不可行状态。 / Check whether the model is infeasible.
    fn infeasible(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查是否缺少解。 / Check whether the solution is missing.
    fn missing_solution(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查终止原因是否为时限。 / Check whether termination was a time limit.
    fn report_time_limited(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查求解未完成状态。 / Check whether the solve is incomplete.
    fn incomplete(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 读取解结果。 / Read the solution result.
    fn solution(&mut self, output: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 从选中列恢复排程。 / Recover the schedule from selected columns.
    fn recover(
        &mut self,
        problem: &Self::Value,
        selection: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 检查是否缺少目标值。 / Check whether the objective is missing.
    fn missing_objective(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 构造指定失败结果。 / Construct the specified failure result.
    fn invalid(
        &mut self,
        reason: FiniteTaskRecoveryInvalid,
        report: Option<&Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
    /// 构造成功结果。 / Construct the success result.
    fn success(
        &mut self,
        problem: &Self::Value,
        report: &Self::Value,
        recovery: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 求解有限任务列并恢复排程，保持既有失败优先级。
/// Solve finite task columns and recover the schedule while preserving failure priority.
pub fn recover_finite_task<R: FiniteTaskRecoveryRuntime>(
    runtime: &mut R,
    solver: &R::Value,
    time_limit: &R::Value,
) -> Result<R::Value, R::Error> {
    let problem = runtime.require_problem()?;
    runtime.remember(FiniteTaskRecoveryLocal::Problem, &problem)?;
    if runtime.failed(&problem)? {
        return Ok(problem);
    }
    let registered = runtime.unwrap(&problem)?;
    runtime.remember(FiniteTaskRecoveryLocal::Registered, &registered)?;
    if !runtime.has_active_columns()? {
        return runtime.invalid(FiniteTaskRecoveryInvalid::NoColumns, None);
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let units = runtime.units(&registered)?;
    runtime.remember(FiniteTaskRecoveryLocal::Units, &units)?;
    if runtime.failed(&units)? {
        return runtime.mapped_failure(&units);
    }
    let units = runtime.unwrap(&units)?;
    runtime.remember(FiniteTaskRecoveryLocal::Units, &units)?;
    let handle = runtime.attempt_handle()?;
    if let Some(handle) = &handle {
        runtime.remember(FiniteTaskRecoveryLocal::AttemptHandle, handle)?;
        if runtime.failed(handle)? {
            if runtime.cancelled()? {
                return runtime.cancelled_result();
            }
            return runtime.mapped_failure(handle);
        }
    }
    let solved = runtime.solve(&registered, &units, solver, time_limit, handle.as_ref())?;
    runtime.remember(FiniteTaskRecoveryLocal::Solved, &solved)?;
    if runtime.failed(&solved)? {
        if runtime.cancelled()? {
            return runtime.cancelled_result();
        }
        return runtime.mapped_failure(&solved);
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let output = runtime.unwrap(&solved)?;
    runtime.remember(FiniteTaskRecoveryLocal::Output, &output)?;
    let report = runtime.report(&output)?;
    runtime.remember(FiniteTaskRecoveryLocal::Report, &report)?;
    if runtime.report_cancelled(&report)? {
        return runtime.cancelled_result();
    }
    if runtime.infeasible(&report)? {
        return runtime.invalid(FiniteTaskRecoveryInvalid::Infeasible, Some(&report));
    }
    if runtime.missing_solution(&report)? {
        let reason = if runtime.report_time_limited(&report)? {
            FiniteTaskRecoveryInvalid::Timeout
        } else {
            FiniteTaskRecoveryInvalid::MissingSolution
        };
        return runtime.invalid(reason, Some(&report));
    }
    if runtime.incomplete(&report)? {
        return runtime.invalid(FiniteTaskRecoveryInvalid::Incomplete, Some(&report));
    }
    let solution = runtime.solution(&output)?;
    runtime.remember(FiniteTaskRecoveryLocal::Solution, &solution)?;
    if runtime.failed(&solution)? {
        return runtime.mapped_failure(&solution);
    }
    let selection = runtime.unwrap(&solution)?;
    runtime.remember(FiniteTaskRecoveryLocal::Selection, &selection)?;
    let recovered = runtime.recover(&registered, &selection)?;
    runtime.remember(FiniteTaskRecoveryLocal::Recovered, &recovered)?;
    if runtime.failed(&recovered)? {
        return runtime.mapped_failure(&recovered);
    }
    let recovery = runtime.unwrap(&recovered)?;
    runtime.remember(FiniteTaskRecoveryLocal::Recovery, &recovery)?;
    if runtime.missing_objective(&report)? {
        return runtime.invalid(FiniteTaskRecoveryInvalid::MissingObjective, Some(&report));
    }
    runtime.success(&registered, &report, &recovery)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        model: bool,
        active: bool,
        events: Vec<&'static str>,
    }

    impl TaskScheduleExtractionRuntime for Host {
        type Error = ();
        type Value = &'static str;

        fn remember(&mut self, _: TaskScheduleLocal, _: &Self::Value) -> Result<(), ()> {
            Ok(())
        }
        fn has_model(&mut self) -> Result<bool, ()> {
            self.events.push("model");
            Ok(self.model)
        }
        fn has_problem(&mut self) -> Result<bool, ()> {
            self.events.push("problem");
            Ok(true)
        }
        fn unregistered(&mut self) -> Result<Self::Value, ()> {
            self.events.push("unregistered");
            Ok("unregistered")
        }
        fn external_mode(&mut self) -> Result<bool, ()> {
            Ok(false)
        }
        fn external_controls(&mut self) -> Result<bool, ()> {
            unreachable!()
        }
        fn external_controls_unsupported(&mut self) -> Result<Self::Value, ()> {
            unreachable!()
        }
        fn external(&mut self) -> Result<Self::Value, ()> {
            unreachable!()
        }
        fn solver(&mut self) -> Result<Self::Value, ()> {
            self.events.push("solver");
            Ok("solver-result")
        }
        fn failed(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("check");
            Ok(false)
        }
        fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("unwrap");
            Ok(match *value {
                "solver-result" => "scip",
                "triad" => "triad-value",
                _ => unreachable!(),
            })
        }
        fn mapped_failure(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("mapped");
            Ok("mapped")
        }
        fn cancelled(&mut self) -> Result<bool, ()> {
            self.events.push("cancelled");
            Ok(false)
        }
        fn cancelled_result(&mut self) -> Result<Self::Value, ()> {
            self.events.push("cancelled-result");
            Ok("cancelled")
        }
        fn has_active_columns(&mut self) -> Result<bool, ()> {
            self.events.push("active");
            Ok(self.active)
        }
        fn time_limit(&mut self) -> Result<Self::Value, ()> {
            self.events.push("time");
            Ok("time")
        }
        fn finite(&mut self, _: &Self::Value, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("finite");
            Ok("finite")
        }
        fn triad(&mut self) -> Result<Self::Value, ()> {
            self.events.push("triad");
            Ok("triad")
        }
        fn native(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            self.events.push("native");
            Ok("native")
        }
    }

    #[test]
    fn routing_short_circuits_unregistered_models() {
        let mut host = Host {
            model: false,
            active: false,
            events: Vec::new(),
        };
        assert_eq!(route_task_schedule(&mut host), Ok("unregistered"));
        assert_eq!(host.events, ["model", "unregistered"]);
    }

    #[test]
    fn routing_preserves_finite_and_native_order() {
        let mut host = Host {
            model: true,
            active: true,
            events: Vec::new(),
        };
        assert_eq!(route_task_schedule(&mut host), Ok("finite"));
        assert_eq!(
            host.events,
            [
                "model",
                "problem",
                "solver",
                "check",
                "unwrap",
                "cancelled",
                "active",
                "time",
                "finite"
            ]
        );
        host.active = false;
        host.events.clear();
        assert_eq!(route_task_schedule(&mut host), Ok("native"));
        assert_eq!(
            host.events,
            [
                "model",
                "problem",
                "solver",
                "check",
                "unwrap",
                "cancelled",
                "active",
                "triad",
                "check",
                "unwrap",
                "time",
                "native"
            ]
        );
    }
}

#[cfg(test)]
mod task_recovery_tests {
    use super::*;

    struct FinalHost {
        scenario: &'static str,
        events: Vec<&'static str>,
    }

    impl TaskFinalSolveRuntime for FinalHost {
        type Error = ();
        type Value = &'static str;

        fn remember(&mut self, _: TaskFinalSolveLocal, _: &Self::Value) -> Result<(), ()> {
            Ok(())
        }

        fn require_model(&mut self) -> Result<Self::Value, ()> {
            self.events.push("model");
            Ok("model-result")
        }

        fn require_problem(&mut self) -> Result<Self::Value, ()> {
            self.events.push("problem");
            Ok("problem-result")
        }

        fn failed(&mut self, value: &Self::Value) -> Result<bool, ()> {
            self.events.push("check");
            Ok(match self.scenario {
                "model-failure" => *value == "model-result",
                "problem-failure" => *value == "problem-result",
                "attempt-failure" | "cancelled-failure" => *value == "attempt-result",
                "recovery-failure" => *value == "recovered-result",
                _ => false,
            })
        }

        fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("unwrap");
            Ok(match *value {
                "problem-result" => "problem",
                "recovered-result" => "recovery",
                _ => *value,
            })
        }

        fn mapped_failure(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("mapped");
            Ok("mapped")
        }

        fn cancelled(&mut self) -> Result<bool, ()> {
            self.events.push("cancelled");
            Ok(self.scenario == "cancelled-failure")
        }

        fn cancelled_result(&mut self) -> Result<Self::Value, ()> {
            self.events.push("cancelled-result");
            Ok("cancelled")
        }

        fn attempt_handle(&mut self) -> Result<Option<Self::Value>, ()> {
            Ok(Some("handle-result"))
        }

        fn solve(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: Option<&Self::Value>,
        ) -> Result<Self::Value, ()> {
            self.events.push("solve");
            Ok("attempt-result")
        }

        fn report(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("report");
            Ok("report")
        }

        fn report_cancelled(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("report-cancelled");
            Ok(self.scenario == "report-cancelled")
        }

        fn incomplete(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("incomplete");
            Ok(self.scenario == "incomplete")
        }

        fn infeasible(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("infeasible");
            Ok(self.scenario == "infeasible")
        }

        fn missing_solution(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("missing-solution");
            Ok(matches!(self.scenario, "missing-time" | "missing-generic"))
        }

        fn report_time_limited(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("time-limited");
            Ok(self.scenario == "missing-time")
        }

        fn missing_objective(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("missing-objective");
            Ok(self.scenario == "missing-objective")
        }

        fn value_count_matches(&mut self, _: &Self::Value, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("count");
            Ok(self.scenario != "count")
        }

        fn recover(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            self.events.push("recover");
            Ok("recovered-result")
        }

        fn invalid(
            &mut self,
            reason: TaskFinalSolveInvalid,
            _: Option<&Self::Value>,
        ) -> Result<Self::Value, ()> {
            Ok(match reason {
                TaskFinalSolveInvalid::Incomplete => "incomplete",
                TaskFinalSolveInvalid::Infeasible => "infeasible",
                TaskFinalSolveInvalid::MissingSolution => "missing-solution",
                TaskFinalSolveInvalid::Timeout => "timeout",
                TaskFinalSolveInvalid::MissingObjective => "missing-objective",
                TaskFinalSolveInvalid::ValueCount => "count",
            })
        }

        fn success(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            self.events.push("success");
            Ok("success")
        }
    }

    #[test]
    fn final_task_solve_preserves_status_and_recovery_priority() {
        for (scenario, expected) in [
            ("model-failure", "model-result"),
            ("problem-failure", "problem-result"),
            ("attempt-failure", "mapped"),
            ("cancelled-failure", "cancelled"),
            ("report-cancelled", "cancelled"),
            ("incomplete", "incomplete"),
            ("infeasible", "infeasible"),
            ("missing-time", "timeout"),
            ("missing-generic", "missing-solution"),
            ("missing-objective", "missing-objective"),
            ("count", "count"),
            ("recovery-failure", "mapped"),
            ("success", "success"),
        ] {
            let mut host = FinalHost {
                scenario,
                events: Vec::new(),
            };
            assert_eq!(
                solve_task_final(&mut host, &"solver", &"triad", &"time"),
                Ok(expected)
            );
            if scenario == "incomplete" {
                assert!(!host.events.contains(&"infeasible"));
            }
            if scenario == "infeasible" {
                assert!(!host.events.contains(&"missing-solution"));
            }
            if scenario == "success" {
                assert_eq!(
                    &host.events[host.events.len() - 5..],
                    &["count", "recover", "check", "unwrap", "success"]
                );
            }
        }
    }

    struct FiniteHost {
        scenario: &'static str,
        events: Vec<&'static str>,
    }

    impl FiniteTaskRecoveryRuntime for FiniteHost {
        type Error = ();
        type Value = &'static str;

        fn remember(&mut self, _: FiniteTaskRecoveryLocal, _: &Self::Value) -> Result<(), ()> {
            Ok(())
        }

        fn require_problem(&mut self) -> Result<Self::Value, ()> {
            self.events.push("problem");
            Ok("problem-result")
        }

        fn failed(&mut self, value: &Self::Value) -> Result<bool, ()> {
            self.events.push("check");
            Ok(match self.scenario {
                "problem-failure" => *value == "problem-result",
                "units-failure" => *value == "units-result",
                "attempt-failure" | "cancelled-failure" => *value == "solved-result",
                "solution-failure" => *value == "solution-result",
                "recovery-failure" => *value == "recovered-result",
                _ => false,
            })
        }

        fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("unwrap");
            Ok(match *value {
                "problem-result" => "problem",
                "units-result" => "units",
                "solved-result" => "output",
                "solution-result" => "selection",
                "recovered-result" => "recovery",
                _ => *value,
            })
        }

        fn mapped_failure(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("mapped");
            Ok("mapped")
        }

        fn has_active_columns(&mut self) -> Result<bool, ()> {
            self.events.push("active");
            Ok(self.scenario != "no-columns")
        }

        fn cancelled(&mut self) -> Result<bool, ()> {
            self.events.push("cancelled");
            Ok(matches!(
                self.scenario,
                "cancelled" | "cancelled-failure" | "cancelled-after-solve"
            ))
        }

        fn cancelled_result(&mut self) -> Result<Self::Value, ()> {
            self.events.push("cancelled-result");
            Ok("cancelled")
        }

        fn units(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("units");
            Ok("units-result")
        }

        fn attempt_handle(&mut self) -> Result<Option<Self::Value>, ()> {
            Ok(Some("handle"))
        }

        fn solve(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: Option<&Self::Value>,
        ) -> Result<Self::Value, ()> {
            self.events.push("solve");
            Ok("solved-result")
        }

        fn report(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("report");
            Ok("report")
        }

        fn report_cancelled(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("report-cancelled");
            Ok(self.scenario == "report-cancelled")
        }

        fn infeasible(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("infeasible");
            Ok(self.scenario == "infeasible")
        }

        fn missing_solution(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("missing-solution");
            Ok(matches!(self.scenario, "missing-time" | "missing-generic"))
        }

        fn report_time_limited(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("time-limited");
            Ok(self.scenario == "missing-time")
        }

        fn incomplete(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("incomplete");
            Ok(self.scenario == "incomplete")
        }

        fn solution(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("solution");
            Ok("solution-result")
        }

        fn recover(&mut self, _: &Self::Value, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("recover");
            Ok("recovered-result")
        }

        fn missing_objective(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("missing-objective");
            Ok(self.scenario == "missing-objective")
        }

        fn invalid(
            &mut self,
            reason: FiniteTaskRecoveryInvalid,
            _: Option<&Self::Value>,
        ) -> Result<Self::Value, ()> {
            Ok(match reason {
                FiniteTaskRecoveryInvalid::NoColumns => "no-columns",
                FiniteTaskRecoveryInvalid::Infeasible => "infeasible",
                FiniteTaskRecoveryInvalid::Timeout => "timeout",
                FiniteTaskRecoveryInvalid::MissingSolution => "missing-solution",
                FiniteTaskRecoveryInvalid::Incomplete => "incomplete",
                FiniteTaskRecoveryInvalid::MissingObjective => "missing-objective",
            })
        }

        fn success(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            self.events.push("success");
            Ok("success")
        }
    }

    #[test]
    fn finite_task_recovery_preserves_status_and_recovery_priority() {
        for (scenario, expected) in [
            ("problem-failure", "problem-result"),
            ("no-columns", "no-columns"),
            ("cancelled", "cancelled"),
            ("units-failure", "mapped"),
            ("cancelled-failure", "cancelled"),
            ("cancelled-after-solve", "cancelled"),
            ("report-cancelled", "cancelled"),
            ("infeasible", "infeasible"),
            ("missing-time", "timeout"),
            ("missing-generic", "missing-solution"),
            ("incomplete", "incomplete"),
            ("solution-failure", "mapped"),
            ("recovery-failure", "mapped"),
            ("missing-objective", "missing-objective"),
            ("success", "success"),
        ] {
            let mut host = FiniteHost {
                scenario,
                events: Vec::new(),
            };
            assert_eq!(
                recover_finite_task(&mut host, &"solver", &"time"),
                Ok(expected)
            );
            if scenario == "no-columns" {
                assert!(!host.events.contains(&"cancelled"));
            }
            if scenario == "infeasible" {
                assert!(!host.events.contains(&"missing-solution"));
            }
            if scenario == "recovery-failure" {
                assert!(!host.events.contains(&"missing-objective"));
            }
            if scenario == "success" {
                assert_eq!(
                    &host.events[host.events.len() - 8..],
                    &[
                        "solution",
                        "check",
                        "unwrap",
                        "recover",
                        "check",
                        "unwrap",
                        "missing-objective",
                        "success"
                    ]
                );
            }
        }
    }
}
