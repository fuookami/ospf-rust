//! 任务影子价格刷新的有序编排。 / Ordered task shadow-price refresh.

/// 刷新期间由宿主保留的局部值。 / Locals retained by the host during a refresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum TaskShadowSolveLocal {
    /// 模型结果。 / Model result.
    Required,
    /// 原始模型。 / Original model.
    Model,
    /// 求解器结果。 / Solver result.
    Solver,
    /// 求解器名称。 / Solver name.
    SolverName,
    /// 求解前快照结果。 / Pre-solve snapshot result.
    Snapshot,
    /// 取消句柄结果。 / Cancellation-handle result.
    AttemptHandle,
    /// 求解结果。 / Solve result.
    Attempt,
    /// 已解包的求解结果。 / Unwrapped solve result.
    Compiled,
    /// 模型证书。 / Model certificate.
    Certificate,
    /// 源行收集结果。 / Source-row collection result.
    Collected,
    /// 已准备的价格。 / Prepared prices.
    Prepared,
    /// 任务数量。 / Task count.
    TaskCount,
    /// 源行验证结果。 / Row-validation result.
    ValidatedRows,
    /// 原生传输结果。 / Native transport result.
    Output,
    /// 价格结果。 / Price result.
    Prices,
    /// 任务价格。 / Task prices.
    TaskPrices,
    /// 完整源行对偶。 / Complete source-row duals.
    DualValues,
}

/// 任务服务、求解器及宿主协议的边界。 / Boundary for task service, solver and host protocols.
pub trait TaskShadowSolveRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留原局部值。 / Retain an original local.
    fn remember(
        &mut self,
        local: TaskShadowSolveLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct a cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取当前模型结果。 / Require the current model result.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取求解器结果。 / Require the solver result.
    fn solver(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射绑定错误。 / Map a binding failure.
    fn mapped_failure(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 获取求解前快照。 / Capture the pre-solve snapshot.
    fn snapshot(&mut self, model: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建可选取消句柄。 / Create an optional cancellation handle.
    fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 求解模型松弛。 / Solve the model relaxation.
    fn solve(
        &mut self,
        model: &Self::Value,
        solver: &Self::Value,
        handle: Option<&Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
    /// 检查报告是否不可行。 / Check whether the report is infeasible.
    fn infeasible(&mut self, compiled: &Self::Value) -> Result<bool, Self::Error>;
    /// 构造不可行结果。 / Construct an infeasible result.
    fn infeasible_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查报告是否未完成。 / Check whether the report is incomplete.
    fn incomplete(&mut self, compiled: &Self::Value) -> Result<bool, Self::Error>;
    /// 按原报告终止原因构造结果。 / Construct the result from the report termination reason.
    fn incomplete_result(&mut self, compiled: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取证书结果。 / Read the certificate result.
    fn certificate(&mut self, compiled: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 收集快照源行价格。 / Collect snapshot source-row prices.
    fn collect(
        &mut self,
        model: &Self::Value,
        snapshot: &Self::Value,
        compiled: &Self::Value,
        certificate: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 读取已注册任务数；未注册时返回空。 / Read the registered task count, if present.
    fn task_count(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 验证源行名称。 / Validate source-row names.
    fn validate_rows(&mut self, prepared: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 从源行推断任务数。 / Infer task count from source rows.
    fn infer_task_count(&mut self, prepared: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 以任务数量完成提取。 / Finish extraction with the task count.
    fn finish(
        &mut self,
        prepared: &Self::Value,
        task_count: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 把传输值转换为结果。 / Convert the transport value into a result.
    fn invoke_output(&mut self, output: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主解包协议读取价格及对偶。 / Unpack prices and duals using the host protocol.
    fn unpack_prices(
        &mut self,
        prices: &Self::Value,
    ) -> Result<(Self::Value, Self::Value), Self::Error>;
    /// 发布模型证书及价格并构造成功结果。 / Publish model evidence and prices, then construct success.
    fn publish(
        &mut self,
        model: &Self::Value,
        certificate: &Self::Value,
        prices: &Self::Value,
        duals: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 保持宿主回调、错误和发布顺序地刷新任务价格。
/// Refresh task prices while preserving host callback, failure and publication order.
pub fn refresh_task_shadow_prices<R: TaskShadowSolveRuntime>(
    runtime: &mut R,
    explicit_model: Option<&R::Value>,
) -> Result<R::Value, R::Error> {
    use TaskShadowSolveLocal as Local;

    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let model = match explicit_model {
        Some(model) => model,
        None => {
            let required = runtime.require_model()?;
            runtime.remember(Local::Required, &required)?;
            if runtime.failed(&required)? {
                return Ok(required);
            }
            let model = runtime.unwrap(&required)?;
            runtime.remember(Local::Model, &model)?;
            // 模型引用由宿主持有，避免要求宿主值实现 Clone。 / The host retains the model without requiring Clone.
            return refresh_with_model(runtime, model);
        }
    };
    refresh_with_model_ref(runtime, model)
}

fn refresh_with_model<R: TaskShadowSolveRuntime>(
    runtime: &mut R,
    model: R::Value,
) -> Result<R::Value, R::Error> {
    refresh_with_model_ref(runtime, &model)
}

fn refresh_with_model_ref<R: TaskShadowSolveRuntime>(
    runtime: &mut R,
    model: &R::Value,
) -> Result<R::Value, R::Error> {
    use TaskShadowSolveLocal as Local;

    let solver = runtime.solver()?;
    runtime.remember(Local::Solver, &solver)?;
    if runtime.failed(&solver)? {
        return Ok(solver);
    }
    let solver_name = runtime.unwrap(&solver)?;
    runtime.remember(Local::SolverName, &solver_name)?;
    let snapshot = runtime.snapshot(model)?;
    runtime.remember(Local::Snapshot, &snapshot)?;
    if runtime.failed(&snapshot)? {
        return runtime.mapped_failure(&snapshot);
    }
    let attempt_handle = runtime.attempt_handle()?;
    if let Some(handle) = &attempt_handle {
        runtime.remember(Local::AttemptHandle, handle)?;
        if runtime.failed(handle)? {
            return runtime.mapped_failure(handle);
        }
    }
    let attempt = runtime.solve(model, &solver_name, attempt_handle.as_ref())?;
    runtime.remember(Local::Attempt, &attempt)?;
    if runtime.failed(&attempt)? {
        if runtime.cancelled()? {
            return runtime.cancelled_result();
        }
        return runtime.mapped_failure(&attempt);
    }
    let compiled = runtime.unwrap(&attempt)?;
    runtime.remember(Local::Compiled, &compiled)?;
    if runtime.infeasible(&compiled)? {
        return runtime.infeasible_result();
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    if runtime.incomplete(&compiled)? {
        return runtime.incomplete_result(&compiled);
    }
    let certificate_result = runtime.certificate(&compiled)?;
    let certificate_failed = runtime.failed(&certificate_result)?;
    drop(certificate_result);
    if certificate_failed {
        let certificate_result = runtime.certificate(&compiled)?;
        return runtime.mapped_failure(&certificate_result);
    }
    let certificate_result = runtime.certificate(&compiled)?;
    let certificate = runtime.unwrap(&certificate_result)?;
    drop(certificate_result);
    runtime.remember(Local::Certificate, &certificate)?;
    let collected = runtime.collect(model, &snapshot, &compiled, &certificate)?;
    runtime.remember(Local::Collected, &collected)?;
    if runtime.failed(&collected)? {
        return runtime.mapped_failure(&collected);
    }
    let prepared = runtime.unwrap(&collected)?;
    runtime.remember(Local::Prepared, &prepared)?;
    let count = match runtime.task_count()? {
        Some(count) => count,
        None => {
            let validated = runtime.validate_rows(&prepared)?;
            runtime.remember(Local::ValidatedRows, &validated)?;
            if runtime.failed(&validated)? {
                return runtime.mapped_failure(&validated);
            }
            runtime.infer_task_count(&prepared)?
        }
    };
    runtime.remember(Local::TaskCount, &count)?;
    let output = runtime.finish(&prepared, &count)?;
    runtime.remember(Local::Output, &output)?;
    let prices = runtime.invoke_output(&output)?;
    runtime.remember(Local::Prices, &prices)?;
    if runtime.failed(&prices)? {
        return runtime.mapped_failure(&prices);
    }
    let (task_prices, dual_values) = runtime.unpack_prices(&prices)?;
    runtime.remember(Local::TaskPrices, &task_prices)?;
    runtime.remember(Local::DualValues, &dual_values)?;
    runtime.publish(model, &certificate, &task_prices, &dual_values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        events: Vec<&'static str>,
        failure: Option<&'static str>,
        cancel_at: usize,
        cancellation_checks: usize,
        infeasible: bool,
        no_problem: bool,
    }

    impl TaskShadowSolveRuntime for Host {
        type Error = &'static str;
        type Value = &'static str;

        fn remember(
            &mut self,
            _: TaskShadowSolveLocal,
            _: &&'static str,
        ) -> Result<(), Self::Error> {
            Ok(())
        }
        fn cancelled(&mut self) -> Result<bool, Self::Error> {
            self.events.push("cancel-check");
            self.cancellation_checks += 1;
            Ok(self.cancel_at == self.cancellation_checks)
        }
        fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("cancelled");
            Ok("cancelled")
        }
        fn require_model(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("require-model");
            Ok("model-result")
        }
        fn solver(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("solver");
            Ok("solver-result")
        }
        fn failed(&mut self, result: &&'static str) -> Result<bool, Self::Error> {
            Ok(self.failure == Some(*result))
        }
        fn unwrap(&mut self, result: &&'static str) -> Result<Self::Value, Self::Error> {
            Ok(match *result {
                "model-result" => "model",
                "solver-result" => "solver-name",
                "attempt" => "compiled",
                "certificate-result" => "certificate",
                "collected" => "prepared",
                other => other,
            })
        }
        fn mapped_failure(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("mapped");
            Ok("mapped")
        }
        fn snapshot(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("snapshot");
            Ok("snapshot")
        }
        fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            self.events.push("handle");
            Ok(Some("handle"))
        }
        fn solve(
            &mut self,
            _: &&'static str,
            _: &&'static str,
            _: Option<&&'static str>,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("solve");
            Ok("attempt")
        }
        fn infeasible(&mut self, _: &&'static str) -> Result<bool, Self::Error> {
            self.events.push("infeasible-check");
            Ok(self.infeasible)
        }
        fn infeasible_result(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("infeasible");
            Ok("infeasible")
        }
        fn incomplete(&mut self, _: &&'static str) -> Result<bool, Self::Error> {
            self.events.push("incomplete-check");
            Ok(false)
        }
        fn incomplete_result(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            Ok("incomplete")
        }
        fn certificate(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("certificate");
            Ok("certificate-result")
        }
        fn collect(
            &mut self,
            _: &&'static str,
            _: &&'static str,
            _: &&'static str,
            _: &&'static str,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("collect");
            Ok("collected")
        }
        fn task_count(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            self.events.push("task-count");
            Ok((!self.no_problem).then_some("registered-count"))
        }
        fn validate_rows(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("validate-rows");
            Ok("rows")
        }
        fn infer_task_count(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("infer-count");
            Ok("inferred-count")
        }
        fn finish(
            &mut self,
            _: &&'static str,
            _: &&'static str,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("finish");
            Ok("output")
        }
        fn invoke_output(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("invoke");
            Ok("prices")
        }
        fn unpack_prices(
            &mut self,
            _: &&'static str,
        ) -> Result<(Self::Value, Self::Value), Self::Error> {
            self.events.push("unpack");
            Ok(("task-prices", "duals"))
        }
        fn publish(
            &mut self,
            model: &&'static str,
            certificate: &&'static str,
            prices: &&'static str,
            duals: &&'static str,
        ) -> Result<Self::Value, Self::Error> {
            assert_eq!(
                (*model, *certificate, *prices, *duals),
                ("model", "certificate", "task-prices", "duals")
            );
            self.events.push("publish");
            Ok("success")
        }
    }

    #[test]
    fn infeasibility_precedes_a_later_cancellation_check() {
        let mut host = Host {
            infeasible: true,
            cancel_at: 2,
            ..Host::default()
        };
        assert_eq!(
            refresh_task_shadow_prices(&mut host, Some(&"model")),
            Ok("infeasible")
        );
        assert!(
            host.events
                .ends_with(&["solve", "infeasible-check", "infeasible"])
        );
        assert_eq!(host.cancellation_checks, 1);
    }

    #[test]
    fn failed_attempt_observes_cancellation_before_mapping() {
        let mut host = Host {
            failure: Some("attempt"),
            cancel_at: 2,
            ..Host::default()
        };
        assert_eq!(
            refresh_task_shadow_prices(&mut host, Some(&"model")),
            Ok("cancelled")
        );
        assert!(
            host.events
                .ends_with(&["solve", "cancel-check", "cancelled"])
        );
    }

    #[test]
    fn unregistered_problem_validates_rows_before_inference_and_publication() {
        let mut host = Host {
            no_problem: true,
            ..Host::default()
        };
        assert_eq!(refresh_task_shadow_prices(&mut host, None), Ok("success"));
        assert!(host.events.ends_with(&[
            "collect",
            "task-count",
            "validate-rows",
            "infer-count",
            "finish",
            "invoke",
            "unpack",
            "publish"
        ]));
        let mut invalid = Host {
            no_problem: true,
            failure: Some("rows"),
            ..Host::default()
        };
        assert_eq!(refresh_task_shadow_prices(&mut invalid, None), Ok("mapped"));
        assert!(
            invalid
                .events
                .ends_with(&["task-count", "validate-rows", "mapped"])
        );
    }
}
