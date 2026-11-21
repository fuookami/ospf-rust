//! 任务服务停止参数和影子价格入口。 / Task-service stop controls and shadow-price entry.

/// 时间限制校验失败原因。 / Time-limit validation failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskTimeLimitInvalid {
    /// 输入不是受支持的数值。 / The input is not a supported number.
    NonNumeric,
    /// 整数超出浮点精确范围。 / The integer exceeds the exact floating-point range.
    InexactInteger,
    /// 时间不是有限正数。 / The time is not finite and positive.
    NonPositiveOrNonFinite,
}

/// 时间值转换和比较的宿主协议。 / Host protocols for time-value conversion and comparison.
pub trait TaskTimeLimitRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 检查输入是否为空。 / Check whether the input is absent.
    fn is_none(&mut self) -> bool;
    /// 通过宿主协议检查布尔值。 / Check for a boolean using the host protocol.
    fn is_boolean(&mut self) -> Result<bool, Self::Error>;
    /// 通过宿主协议检查支持的数值类型。 / Check supported numeric types using the host protocol.
    fn is_numeric(&mut self) -> Result<bool, Self::Error>;
    /// 通过宿主协议检查整数。 / Check for an integer using the host protocol.
    fn is_integer(&mut self) -> Result<bool, Self::Error>;
    /// 按宿主数值协议求绝对值。 / Obtain an absolute value with the host numeric protocol.
    fn absolute(&mut self) -> Result<Self::Value, Self::Error>;
    /// 比较并释放绝对值临时对象。 / Compare and release the temporary magnitude.
    fn compare_magnitude(
        &mut self,
        value: Self::Value,
        maximum: u64,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主协议判断比较结果。 / Test the comparison result using the host protocol.
    fn truth(&mut self, value: Self::Value) -> Result<bool, Self::Error>;
    /// 按宿主协议转换为浮点秒数。 / Convert to floating-point seconds using the host protocol.
    fn seconds(&mut self) -> Result<Self::Value, Self::Error>;
    /// 保留秒数供回溯使用。 / Retain seconds for traceback lifetime.
    fn remember_seconds(&mut self, seconds: &Self::Value) -> Result<(), Self::Error>;
    /// 按宿主协议检查有限性。 / Check finiteness with the host protocol.
    fn finite(&mut self, seconds: &Self::Value) -> Result<bool, Self::Error>;
    /// 按宿主协议检查下界。 / Compare seconds to a lower bound with the host protocol.
    fn at_most(&mut self, seconds: &Self::Value, lower: f64) -> Result<bool, Self::Error>;
    /// 构造指定原因的错误结果。 / Construct a failure for the given reason.
    fn invalid(&mut self, reason: TaskTimeLimitInvalid) -> Result<Self::Value, Self::Error>;
    /// 构造空时间的成功结果。 / Construct success with no time limit.
    fn success_none(&mut self) -> Result<Self::Value, Self::Error>;
    /// 构造秒数的成功结果。 / Construct success containing the seconds.
    fn success(&mut self, seconds: &Self::Value) -> Result<Self::Value, Self::Error>;
}

/// 按原数值合同校验并转换任务服务时间限制。
/// Validate and convert a task-service time limit using its established numeric contract.
pub fn validate_task_time_limit<R: TaskTimeLimitRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    if runtime.is_none() {
        return runtime.success_none();
    }
    if runtime.is_boolean()? || !runtime.is_numeric()? {
        return runtime.invalid(TaskTimeLimitInvalid::NonNumeric);
    }
    if runtime.is_integer()? {
        let absolute = runtime.absolute()?;
        let comparison = runtime.compare_magnitude(absolute, (1_u64 << 53) - 1)?;
        if runtime.truth(comparison)? {
            return runtime.invalid(TaskTimeLimitInvalid::InexactInteger);
        }
    }
    let seconds = runtime.seconds()?;
    runtime.remember_seconds(&seconds)?;
    if !runtime.finite(&seconds)? || runtime.at_most(&seconds, 0.0)? {
        return runtime.invalid(TaskTimeLimitInvalid::NonPositiveOrNonFinite);
    }
    runtime.success(&seconds)
}

/// 公共刷新入口保留的局部值。 / Locals retained by the public refresh entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum TaskShadowEntryLocal {
    /// 时间限制结果。 / Time-limit result.
    TimeLimit,
    /// 模型结果。 / Model result.
    Model,
    /// 求解器结果。 / Solver result.
    Solver,
}

/// 公共任务影子价格刷新的宿主协议。 / Host protocols for the public task shadow-price refresh.
pub trait TaskShadowEntryRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留原局部值。 / Retain an original local.
    fn remember(
        &mut self,
        local: TaskShadowEntryLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 校验时间限制。 / Validate the time limit.
    fn validate_time_limit(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 包装时间校验错误。 / Wrap a time-validation error.
    fn time_failure(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 校验可选取消作用域。 / Validate the optional cancellation scope.
    fn valid_scope(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消作用域错误。 / Construct the cancellation-scope error.
    fn invalid_scope(&mut self) -> Result<Self::Value, Self::Error>;
    /// 校验可选进度回调。 / Validate the optional progress callback.
    fn valid_progress(&mut self) -> Result<bool, Self::Error>;
    /// 构造进度回调错误。 / Construct the progress-callback error.
    fn invalid_progress(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取模型结果。 / Require the model result.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查是否使用调用方求解器。 / Check whether to use the caller's solver.
    fn external_solver(&mut self) -> Result<bool, Self::Error>;
    /// 检查外部求解器不支持的停止参数。 / Check stop controls unsupported by external solvers.
    fn external_controls(&mut self) -> Result<bool, Self::Error>;
    /// 构造不支持的停止参数结果。 / Construct the unsupported stop-controls result.
    fn unsupported_external_controls(&mut self) -> Result<Self::Value, Self::Error>;
    /// 使用调用方求解器刷新价格。 / Refresh prices using the caller's solver.
    fn refresh_external(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取求解器结果。 / Require the solver result.
    fn solver(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct the cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 调用服务的刷新入口。 / Invoke the service's refresh entry.
    fn refresh(&mut self, time_limit: &Self::Value) -> Result<Self::Value, Self::Error>;
}

/// 按原有优先级校验停止控制并调用任务价格刷新。
/// Validate stop controls in the established order and invoke task-price refresh.
pub fn refresh_task_shadow_price_entry<R: TaskShadowEntryRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    let time_limit = runtime.validate_time_limit()?;
    runtime.remember(TaskShadowEntryLocal::TimeLimit, &time_limit)?;
    if runtime.failed(&time_limit)? {
        return runtime.time_failure(&time_limit);
    }
    if !runtime.valid_scope()? {
        return runtime.invalid_scope();
    }
    if !runtime.valid_progress()? {
        return runtime.invalid_progress();
    }
    let model = runtime.require_model()?;
    runtime.remember(TaskShadowEntryLocal::Model, &model)?;
    if runtime.failed(&model)? {
        return Ok(model);
    }
    if runtime.external_solver()? {
        if runtime.external_controls()? {
            return runtime.unsupported_external_controls();
        }
        return runtime.refresh_external();
    }
    let solver = runtime.solver()?;
    runtime.remember(TaskShadowEntryLocal::Solver, &solver)?;
    if runtime.failed(&solver)? {
        return Ok(solver);
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    runtime.refresh(&time_limit)
}

/// 公共束价格刷新入口保留的局部值。 / Locals retained by the public bunch refresh entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum BunchShadowEntryLocal {
    /// 模型结果。 / Model result.
    Model,
    /// 求解器结果。 / Solver result.
    Solver,
}

/// 公共束影子价格刷新的宿主协议。 / Host protocols for the public bunch shadow-price refresh.
pub trait BunchShadowEntryRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留原局部值。 / Retain an original local.
    fn remember(
        &mut self,
        local: BunchShadowEntryLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 校验可选取消作用域。 / Validate the optional cancellation scope.
    fn valid_scope(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消作用域错误。 / Construct the cancellation-scope error.
    fn invalid_scope(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct the cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取模型结果。 / Require the model result.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查宿主结果是否失败。 / Check whether a host result failed.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查是否使用调用方求解器。 / Check whether to use the caller's solver.
    fn external_solver(&mut self) -> Result<bool, Self::Error>;
    /// 检查调用方求解器不支持的停止参数。 / Check stop controls unsupported by the caller's solver.
    fn external_controls(&mut self) -> Result<bool, Self::Error>;
    /// 构造不支持的停止参数结果。 / Construct the unsupported stop-controls result.
    fn unsupported_external_controls(&mut self) -> Result<Self::Value, Self::Error>;
    /// 使用调用方求解器刷新价格。 / Refresh prices using the caller's solver.
    fn refresh_external(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取求解器结果。 / Require the solver result.
    fn solver(&mut self) -> Result<Self::Value, Self::Error>;
    /// 使用显式原生求解器刷新价格。 / Refresh prices using the explicit native solver.
    fn refresh_native(&mut self, solver: &Self::Value) -> Result<Self::Value, Self::Error>;
}

/// 按原有优先级校验束价格停止参数并选择求解器路径。
/// Validate bunch-price stop controls in the established order and select the solver path.
pub fn refresh_bunch_shadow_price_entry<R: BunchShadowEntryRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    if !runtime.valid_scope()? {
        return runtime.invalid_scope();
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let model = runtime.require_model()?;
    runtime.remember(BunchShadowEntryLocal::Model, &model)?;
    if runtime.failed(&model)? {
        return Ok(model);
    }
    if runtime.external_solver()? {
        if runtime.external_controls()? {
            return runtime.unsupported_external_controls();
        }
        return runtime.refresh_external();
    }
    let solver = runtime.solver()?;
    runtime.remember(BunchShadowEntryLocal::Solver, &solver)?;
    if runtime.failed(&solver)? {
        return Ok(solver);
    }
    runtime.refresh_native(&solver)
}

/// 任务有限池列生成入口保留的局部值。 / Locals retained by the finite-pool task entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum TaskColumnGenerationEntryLocal {
    /// 时间限制结果。 / Time-limit result.
    TimeLimit,
    /// 模型结果。 / Model result.
    Model,
    /// 问题结果。 / Problem result.
    Problem,
}

/// 有限池任务列生成入口的宿主协议。 / Host protocols for the finite-pool task-column entry.
pub trait TaskColumnGenerationEntryRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;
    /// 活跃列快照。 / Active-column snapshot.
    type ActiveColumns;

    /// 保留原局部值。 / Retain an original local.
    fn remember(
        &mut self,
        local: TaskColumnGenerationEntryLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 检查是否缺少显式原生后端。 / Check whether the explicit native backend is absent.
    fn missing_native_solver(&mut self) -> Result<bool, Self::Error>;
    /// 构造缺少原生后端的结果。 / Construct the missing-native-backend result.
    fn missing_native_solver_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 校验缩减成本容差。 / Validate the reduced-cost tolerance.
    fn valid_tolerance(&mut self) -> Result<bool, Self::Error>;
    /// 构造无效容差结果。 / Construct the invalid-tolerance result.
    fn invalid_tolerance(&mut self) -> Result<Self::Value, Self::Error>;
    /// 校验整轮时间限制。 / Validate the whole-run time limit.
    fn validate_time_limit(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查宿主结果是否失败。 / Check whether a host result failed.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 包装时间限制失败。 / Wrap a time-limit failure.
    fn time_failure(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 校验可选取消作用域。 / Validate the optional cancellation scope.
    fn valid_scope(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消作用域错误。 / Construct the cancellation-scope error.
    fn invalid_scope(&mut self) -> Result<Self::Value, Self::Error>;
    /// 校验可选进度回调。 / Validate the optional progress callback.
    fn valid_progress(&mut self) -> Result<bool, Self::Error>;
    /// 构造进度回调错误。 / Construct the progress-callback error.
    fn invalid_progress(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查最大迭代次数是否为正。 / Check whether the maximum iteration count is positive.
    fn positive_iterations(&mut self) -> Result<bool, Self::Error>;
    /// 构造无效迭代次数结果。 / Construct the invalid-iteration result.
    fn invalid_iterations(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取模型结果。 / Require the model result.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取问题结果。 / Require the problem result.
    fn require_problem(&mut self) -> Result<Self::Value, Self::Error>;
    /// 读取活跃列快照。 / Read the active-column snapshot.
    fn active_columns(&mut self) -> Result<Self::ActiveColumns, Self::Error>;
    /// 判断活跃列是否为空。 / Check whether active columns are empty.
    fn active_columns_empty(&mut self, columns: &Self::ActiveColumns) -> Result<bool, Self::Error>;
    /// 构造缺少种子列的结果。 / Construct the missing-seed-column result.
    fn missing_seed(&mut self) -> Result<Self::Value, Self::Error>;
    /// 构造校验成功的入口快照。 / Construct the successful entry snapshot.
    fn prepared(
        &mut self,
        time_limit: &Self::Value,
        model: &Self::Value,
        problem: &Self::Value,
        active_columns: &Self::ActiveColumns,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按原公开入口顺序完成有限池列生成的输入和状态前置判断。
/// Perform finite-pool task-column input and state preconditions in the public-entry order.
pub fn prepare_task_column_generation_entry<R: TaskColumnGenerationEntryRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    if runtime.missing_native_solver()? {
        return runtime.missing_native_solver_result();
    }
    if !runtime.valid_tolerance()? {
        return runtime.invalid_tolerance();
    }
    let time_limit = runtime.validate_time_limit()?;
    runtime.remember(TaskColumnGenerationEntryLocal::TimeLimit, &time_limit)?;
    if runtime.failed(&time_limit)? {
        return runtime.time_failure(&time_limit);
    }
    if !runtime.valid_scope()? {
        return runtime.invalid_scope();
    }
    if !runtime.valid_progress()? {
        return runtime.invalid_progress();
    }
    if !runtime.positive_iterations()? {
        return runtime.invalid_iterations();
    }
    let model = runtime.require_model()?;
    runtime.remember(TaskColumnGenerationEntryLocal::Model, &model)?;
    if runtime.failed(&model)? {
        return Ok(model);
    }
    let problem = runtime.require_problem()?;
    runtime.remember(TaskColumnGenerationEntryLocal::Problem, &problem)?;
    if runtime.failed(&problem)? {
        return Ok(problem);
    }
    let active_columns = runtime.active_columns()?;
    if runtime.active_columns_empty(&active_columns)? {
        return runtime.missing_seed();
    }
    runtime.prepared(&time_limit, &model, &problem, &active_columns)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct LimitRuntime {
        scenario: &'static str,
        events: Vec<&'static str>,
    }

    impl TaskTimeLimitRuntime for LimitRuntime {
        type Error = &'static str;
        type Value = &'static str;

        fn is_none(&mut self) -> bool {
            self.events.push("none");
            self.scenario == "none"
        }
        fn is_boolean(&mut self) -> Result<bool, Self::Error> {
            self.events.push("boolean");
            Ok(self.scenario == "boolean")
        }
        fn is_numeric(&mut self) -> Result<bool, Self::Error> {
            self.events.push("numeric");
            Ok(self.scenario != "nonnumeric")
        }
        fn is_integer(&mut self) -> Result<bool, Self::Error> {
            self.events.push("integer");
            Ok(self.scenario != "float")
        }
        fn absolute(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("absolute");
            Ok("absolute")
        }
        fn compare_magnitude(
            &mut self,
            value: Self::Value,
            maximum: u64,
        ) -> Result<Self::Value, Self::Error> {
            assert_eq!(value, "absolute");
            assert_eq!(maximum, 9_007_199_254_740_991);
            self.events.push("compare");
            Ok("comparison")
        }
        fn truth(&mut self, value: Self::Value) -> Result<bool, Self::Error> {
            assert_eq!(value, "comparison");
            self.events.push("truth");
            Ok(self.scenario == "large")
        }
        fn seconds(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("seconds");
            Ok("seconds")
        }
        fn remember_seconds(&mut self, seconds: &Self::Value) -> Result<(), Self::Error> {
            assert_eq!(*seconds, "seconds");
            self.events.push("remember");
            Ok(())
        }
        fn finite(&mut self, _: &Self::Value) -> Result<bool, Self::Error> {
            self.events.push("finite");
            Ok(self.scenario != "nonfinite")
        }
        fn at_most(&mut self, _: &Self::Value, lower: f64) -> Result<bool, Self::Error> {
            assert_eq!(lower, 0.0);
            self.events.push("lower");
            Ok(self.scenario == "nonpositive")
        }
        fn invalid(&mut self, reason: TaskTimeLimitInvalid) -> Result<Self::Value, Self::Error> {
            self.events.push("invalid");
            Ok(match reason {
                TaskTimeLimitInvalid::NonNumeric => "nonnumeric",
                TaskTimeLimitInvalid::InexactInteger => "large",
                TaskTimeLimitInvalid::NonPositiveOrNonFinite => "nonpositive",
            })
        }
        fn success_none(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("success-none");
            Ok("none")
        }
        fn success(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("success");
            Ok("success")
        }
    }

    #[test]
    fn time_limit_validation_preserves_order_and_short_circuits() {
        for (scenario, expected, last) in [
            ("none", "none", "success-none"),
            ("boolean", "nonnumeric", "invalid"),
            ("nonnumeric", "nonnumeric", "invalid"),
            ("large", "large", "invalid"),
            ("nonfinite", "nonpositive", "invalid"),
            ("nonpositive", "nonpositive", "invalid"),
            ("float", "success", "success"),
            ("integer", "success", "success"),
        ] {
            let mut runtime = LimitRuntime {
                scenario,
                events: Vec::new(),
            };
            assert_eq!(validate_task_time_limit(&mut runtime), Ok(expected));
            assert_eq!(runtime.events.last(), Some(&last));
            if scenario == "boolean" {
                assert!(!runtime.events.contains(&"numeric"));
            }
            if scenario == "large" {
                assert!(!runtime.events.contains(&"seconds"));
                assert_eq!(&runtime.events[4..7], &["absolute", "compare", "truth"]);
            }
            if scenario == "nonfinite" {
                assert!(!runtime.events.contains(&"lower"));
            }
            if scenario == "float" {
                assert!(!runtime.events.contains(&"absolute"));
            }
        }
    }

    struct EntryRuntime {
        stop: &'static str,
        events: Vec<&'static str>,
    }

    impl TaskShadowEntryRuntime for EntryRuntime {
        type Error = &'static str;
        type Value = &'static str;

        fn remember(
            &mut self,
            local: TaskShadowEntryLocal,
            _: &Self::Value,
        ) -> Result<(), Self::Error> {
            self.events.push(match local {
                TaskShadowEntryLocal::TimeLimit => "remember-limit",
                TaskShadowEntryLocal::Model => "remember-model",
                TaskShadowEntryLocal::Solver => "remember-solver",
            });
            Ok(())
        }
        fn validate_time_limit(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("limit");
            Ok("limit")
        }
        fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error> {
            self.events.push("failed");
            Ok(*result == self.stop)
        }
        fn time_failure(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            Ok("limit-failure")
        }
        fn valid_scope(&mut self) -> Result<bool, Self::Error> {
            self.events.push("scope");
            Ok(self.stop != "scope")
        }
        fn invalid_scope(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("scope")
        }
        fn valid_progress(&mut self) -> Result<bool, Self::Error> {
            self.events.push("progress");
            Ok(self.stop != "progress")
        }
        fn invalid_progress(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("progress")
        }
        fn require_model(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("model");
            Ok("model")
        }
        fn external_solver(&mut self) -> Result<bool, Self::Error> {
            Ok(self.stop == "external" || self.stop == "external-controls")
        }
        fn external_controls(&mut self) -> Result<bool, Self::Error> {
            Ok(self.stop == "external-controls")
        }
        fn unsupported_external_controls(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("unsupported")
        }
        fn refresh_external(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("external-refresh");
            Ok("external")
        }
        fn solver(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("solver");
            Ok("solver")
        }
        fn cancelled(&mut self) -> Result<bool, Self::Error> {
            self.events.push("cancelled");
            Ok(self.stop == "cancelled")
        }
        fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("cancelled")
        }
        fn refresh(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("refresh");
            Ok("refreshed")
        }
    }

    #[test]
    fn refresh_entry_observes_each_stop_in_order() {
        for (stop, expected, last) in [
            ("limit", "limit-failure", "failed"),
            ("scope", "scope", "scope"),
            ("progress", "progress", "progress"),
            ("model", "model", "failed"),
            ("solver", "solver", "failed"),
            ("cancelled", "cancelled", "cancelled"),
            ("none", "refreshed", "refresh"),
        ] {
            let mut runtime = EntryRuntime {
                stop,
                events: Vec::new(),
            };
            assert_eq!(refresh_task_shadow_price_entry(&mut runtime), Ok(expected));
            assert_eq!(runtime.events.last(), Some(&last));
            if stop != "none" {
                assert!(!runtime.events.contains(&"refresh"));
            } else {
                assert_eq!(
                    runtime.events,
                    [
                        "limit",
                        "remember-limit",
                        "failed",
                        "scope",
                        "progress",
                        "model",
                        "remember-model",
                        "failed",
                        "solver",
                        "remember-solver",
                        "failed",
                        "cancelled",
                        "refresh",
                    ]
                );
            }
        }
    }

    #[test]
    fn external_refresh_rejects_controls_before_calling_the_solver() {
        for (stop, result) in [
            ("external", "external"),
            ("external-controls", "unsupported"),
        ] {
            let mut runtime = EntryRuntime {
                stop,
                events: Vec::new(),
            };
            assert_eq!(refresh_task_shadow_price_entry(&mut runtime), Ok(result));
            assert!(!runtime.events.contains(&"solver"));
            assert_eq!(
                runtime.events.contains(&"external-refresh"),
                stop == "external"
            );
        }
    }

    struct BunchEntryRuntime {
        stop: &'static str,
        events: Vec<&'static str>,
    }

    impl BunchShadowEntryRuntime for BunchEntryRuntime {
        type Error = &'static str;
        type Value = &'static str;

        fn remember(
            &mut self,
            local: BunchShadowEntryLocal,
            _: &Self::Value,
        ) -> Result<(), Self::Error> {
            self.events.push(match local {
                BunchShadowEntryLocal::Model => "remember-model",
                BunchShadowEntryLocal::Solver => "remember-solver",
            });
            Ok(())
        }
        fn valid_scope(&mut self) -> Result<bool, Self::Error> {
            self.events.push("scope");
            Ok(self.stop != "scope")
        }
        fn invalid_scope(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("scope")
        }
        fn cancelled(&mut self) -> Result<bool, Self::Error> {
            self.events.push("cancelled");
            Ok(self.stop == "cancelled")
        }
        fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("cancelled")
        }
        fn require_model(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("model");
            Ok("model")
        }
        fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error> {
            self.events.push("failed");
            Ok(*result == self.stop)
        }
        fn external_solver(&mut self) -> Result<bool, Self::Error> {
            Ok(self.stop == "external" || self.stop == "external-controls")
        }
        fn external_controls(&mut self) -> Result<bool, Self::Error> {
            Ok(self.stop == "external-controls")
        }
        fn unsupported_external_controls(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("unsupported")
        }
        fn refresh_external(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("external-refresh");
            Ok("external")
        }
        fn solver(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("solver");
            Ok("solver")
        }
        fn refresh_native(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("native-refresh");
            Ok("native")
        }
    }

    #[test]
    fn bunch_refresh_entry_preserves_scope_cancellation_and_solver_routing() {
        for (stop, expected, last) in [
            ("scope", "scope", "scope"),
            ("cancelled", "cancelled", "cancelled"),
            ("model", "model", "failed"),
            ("external", "external", "external-refresh"),
            ("external-controls", "unsupported", "failed"),
            ("solver", "solver", "failed"),
            ("none", "native", "native-refresh"),
        ] {
            let mut runtime = BunchEntryRuntime {
                stop,
                events: Vec::new(),
            };
            assert_eq!(refresh_bunch_shadow_price_entry(&mut runtime), Ok(expected));
            assert_eq!(runtime.events.last(), Some(&last));
        }
    }

    struct ColumnEntryRuntime {
        stop: &'static str,
        events: Vec<&'static str>,
    }

    impl TaskColumnGenerationEntryRuntime for ColumnEntryRuntime {
        type Error = &'static str;
        type Value = &'static str;
        type ActiveColumns = bool;

        fn remember(
            &mut self,
            local: TaskColumnGenerationEntryLocal,
            _: &Self::Value,
        ) -> Result<(), Self::Error> {
            self.events.push(match local {
                TaskColumnGenerationEntryLocal::TimeLimit => "remember-limit",
                TaskColumnGenerationEntryLocal::Model => "remember-model",
                TaskColumnGenerationEntryLocal::Problem => "remember-problem",
            });
            Ok(())
        }
        fn missing_native_solver(&mut self) -> Result<bool, Self::Error> {
            self.events.push("solver-presence");
            Ok(self.stop == "solver-missing")
        }
        fn missing_native_solver_result(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("solver-missing")
        }
        fn valid_tolerance(&mut self) -> Result<bool, Self::Error> {
            self.events.push("tolerance");
            Ok(self.stop != "tolerance")
        }
        fn invalid_tolerance(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("tolerance")
        }
        fn validate_time_limit(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("limit");
            Ok("limit")
        }
        fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error> {
            self.events.push("failed");
            Ok(*result == self.stop)
        }
        fn time_failure(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            Ok("limit-failure")
        }
        fn valid_scope(&mut self) -> Result<bool, Self::Error> {
            self.events.push("scope");
            Ok(self.stop != "scope")
        }
        fn invalid_scope(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("scope")
        }
        fn valid_progress(&mut self) -> Result<bool, Self::Error> {
            self.events.push("progress");
            Ok(self.stop != "progress")
        }
        fn invalid_progress(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("progress")
        }
        fn positive_iterations(&mut self) -> Result<bool, Self::Error> {
            self.events.push("iterations");
            Ok(self.stop != "iterations")
        }
        fn invalid_iterations(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("iterations")
        }
        fn require_model(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("model");
            Ok("model")
        }
        fn require_problem(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("problem");
            Ok("problem")
        }
        fn active_columns(&mut self) -> Result<Self::ActiveColumns, Self::Error> {
            self.events.push("columns");
            Ok(self.stop != "seed")
        }
        fn active_columns_empty(
            &mut self,
            columns: &Self::ActiveColumns,
        ) -> Result<bool, Self::Error> {
            Ok(!columns)
        }
        fn missing_seed(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("seed")
        }
        fn prepared(
            &mut self,
            time_limit: &Self::Value,
            model: &Self::Value,
            problem: &Self::Value,
            active_columns: &Self::ActiveColumns,
        ) -> Result<Self::Value, Self::Error> {
            assert_eq!(*time_limit, "limit");
            assert_eq!(*model, "model");
            assert_eq!(*problem, "problem");
            assert!(*active_columns);
            self.events.push("prepared");
            Ok("prepared")
        }
    }

    #[test]
    fn finite_pool_entry_preserves_precondition_order() {
        for (stop, expected, last) in [
            ("solver-missing", "solver-missing", "solver-presence"),
            ("tolerance", "tolerance", "tolerance"),
            ("limit", "limit-failure", "failed"),
            ("scope", "scope", "scope"),
            ("progress", "progress", "progress"),
            ("iterations", "iterations", "iterations"),
            ("model", "model", "failed"),
            ("problem", "problem", "failed"),
            ("seed", "seed", "columns"),
            ("none", "prepared", "prepared"),
        ] {
            let mut runtime = ColumnEntryRuntime {
                stop,
                events: Vec::new(),
            };
            assert_eq!(
                prepare_task_column_generation_entry(&mut runtime),
                Ok(expected)
            );
            assert_eq!(runtime.events.last(), Some(&last));
        }
    }
}
