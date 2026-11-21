//! 束服务影子价格刷新的有序编排。 / Ordered bunch-service shadow-price refresh.

/// 刷新期间需要由宿主保留的局部值。 / Locals retained by the host during a refresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum BunchShadowLocal {
    /// 模型结果。 / Model result.
    Model,
    /// 原始模型。 / Original model.
    NativeModel,
    /// 求解前导出结果。 / Pre-solve export result.
    Exported,
    /// 取消句柄结果。 / Cancellation-handle result.
    AttemptHandle,
    /// 求解结果。 / Solve result.
    Attempt,
    /// 已解包的求解结果。 / Unwrapped solve result.
    Compiled,
    /// 求解报告。 / Solve report.
    Report,
    /// 约束句柄结果。 / Constraint-handle result.
    Handles,
    /// 对偶证书。 / Dual certificate.
    Certificate,
    /// 源行对偶值。 / Source-row duals.
    DualValues,
    /// 当前源行句柄。 / Current source-row handle.
    ConstraintHandle,
    /// 当前源行价格结果。 / Current source-row price result.
    Price,
    /// 当前模型三元组结果。 / Current-model triad result.
    Triad,
    /// 已解包的三元组。 / Unwrapped triad.
    TriadModel,
    /// 提取后的价格结果。 / Extracted price result.
    Prices,
    /// 提取期间发生异常时的变量值参数。 / Variable-value argument retained when extraction raises.
    ValuesArgument,
}

/// 束价格提取所需的宿主集合和结果协议。 / Host collection and result protocols for bunch-price extraction.
pub trait BunchShadowExtractionRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 从三元组读取约束名集合。 / Read the constraint-name set from the triad.
    fn constraint_names(&mut self, triad: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 取得宿主排序函数。 / Obtain the host sorting function.
    fn sorter(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主集合协议读取对偶名称。 / Build the dual-name set using the host collection protocol.
    fn dual_names(&mut self, dual_values: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主减法协议计算名称差集。 / Subtract name sets using the host subtraction protocol.
    fn subtract_names(
        &mut self,
        dual_names: &Self::Value,
        constraint_names: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主排序协议排序名称。 / Sort names using the host sorting protocol.
    fn sort_names(
        &mut self,
        sorter: &Self::Value,
        names: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主真值协议检查未知名称。 / Check unknown names using the host truth protocol.
    fn has_unknown_names(&mut self, names: &Self::Value) -> Result<bool, Self::Error>;
    /// 构造未知约束错误。 / Construct an unknown-constraint failure.
    fn unknown_names_result(&mut self, names: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 构造对偶值副本的成功结果。 / Construct a success result containing a copy of the duals.
    fn dual_values_result(&mut self, dual_values: &Self::Value)
    -> Result<Self::Value, Self::Error>;
    /// 构造缺失对偶的错误。 / Construct a missing-duals failure.
    fn missing_duals_result(&mut self) -> Result<Self::Value, Self::Error>;
}

/// 校验当前约束名称并复制真实对偶。 / Validate current row names and copy the real duals.
pub fn extract_bunch_shadow_prices<R: BunchShadowExtractionRuntime>(
    runtime: &mut R,
    triad: &R::Value,
    dual_values: Option<&R::Value>,
) -> Result<R::Value, R::Error> {
    let constraint_names = runtime.constraint_names(triad)?;
    match dual_values {
        Some(dual_values) => {
            let sorter = runtime.sorter()?;
            let dual_names = runtime.dual_names(dual_values)?;
            let difference = runtime.subtract_names(&dual_names, &constraint_names)?;
            drop(dual_names);
            let unknown = runtime.sort_names(&sorter, &difference)?;
            drop(difference);
            drop(sorter);
            if runtime.has_unknown_names(&unknown)? {
                runtime.unknown_names_result(&unknown)
            } else {
                runtime.dual_values_result(dual_values)
            }
        }
        None => runtime.missing_duals_result(),
    }
}

/// 束服务、求解器和宿主对象的协议边界。 / Protocol boundary for the bunch service, solver and host objects.
pub trait BunchShadowRefreshRuntime: BunchShadowExtractionRuntime {
    /// 源行迭代器。 / Source-row iterator.
    type Iterator;

    /// 保留或替换原局部值。 / Retain or replace an original local.
    fn remember(&mut self, local: BunchShadowLocal, value: &Self::Value)
    -> Result<(), Self::Error>;
    /// 获取模型结果。 / Require the model result.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射绑定错误。 / Map a binding failure.
    fn mapped_failure(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 导出原模型。 / Export the original model.
    fn export(&mut self, model: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct a cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 为本次求解创建可选句柄。 / Create an optional handle for this solve.
    fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 求解原模型的松弛。 / Solve the original model's relaxation.
    fn solve(
        &mut self,
        model: &Self::Value,
        handle: Option<&Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
    /// 读取求解报告。 / Read the solve report.
    fn report(&mut self, compiled: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查报告取消状态。 / Check whether the report is cancelled.
    fn report_cancelled(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查报告不可行状态。 / Check whether the report is infeasible.
    fn report_infeasible(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查报告完成状态。 / Check whether the report is complete.
    fn report_completed(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 构造不可行结果。 / Construct an infeasible result.
    fn infeasible_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 构造未完成结果。 / Construct an incomplete result.
    fn incomplete_result(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取证书结果。 / Read the certificate result.
    fn certificate(&mut self, compiled: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取原模型的源行句柄。 / Read source-row handles from the original model.
    fn constraint_handles(&mut self, model: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建空的源行对偶映射。 / Create an empty source-row dual mapping.
    fn empty_dual_values(&mut self) -> Result<Self::Value, Self::Error>;
    /// 创建宿主迭代器。 / Create a host iterator.
    fn iterator(&mut self, value: &Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 获取下一个源行句柄。 / Get the next source-row handle.
    fn next_handle(
        &mut self,
        iterator: &mut Self::Iterator,
    ) -> Result<Option<Self::Value>, Self::Error>;
    /// 读取源行名称。 / Read a source-row name.
    fn handle_name(&mut self, handle: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查映射是否包含名称。 / Check whether the mapping contains a name.
    fn contains_name(
        &mut self,
        duals: &Self::Value,
        name: &Self::Value,
    ) -> Result<bool, Self::Error>;
    /// 构造重复名称错误。 / Construct a duplicate-name failure.
    fn duplicate_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 从原模型逐行读取价格。 / Read a source price from the original model.
    fn source_price(
        &mut self,
        model: &Self::Value,
        certificate: &Self::Value,
        handle: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主映射协议写入价格。 / Insert a price using the host mapping protocol.
    fn insert_price(
        &mut self,
        duals: &Self::Value,
        name: &Self::Value,
        price: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 重新读取当前模型三元组。 / Read the current model's triad again.
    fn current_triad(&mut self) -> Result<Self::Value, Self::Error>;
    /// 读取解向量长度。 / Read the solution-vector length.
    fn value_count(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取变量长度。 / Read the variable count.
    fn variable_count(&mut self, triad: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主比较协议检查长度差异。 / Compare counts using the host comparison protocol.
    fn counts_differ(
        &mut self,
        values: &Self::Value,
        variables: &Self::Value,
    ) -> Result<bool, Self::Error>;
    /// 构造解向量长度错误。 / Construct a solution-vector length failure.
    fn value_count_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主 zip 和映射协议构造变量值。 / Build values using host zip and mapping protocols.
    fn variable_values(
        &mut self,
        triad: &Self::Value,
        report: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 发布价格。 / Publish the prices.
    fn publish_prices(&mut self, prices: &Self::Value) -> Result<(), Self::Error>;
    /// 按宿主数值协议递增迭代。 / Increment iteration using the host numeric protocol.
    fn increment_iteration(&mut self) -> Result<(), Self::Error>;
    /// 按宿主比较协议检查上限。 / Check the limit using the host comparison protocol.
    fn iteration_at_limit(&mut self) -> Result<bool, Self::Error>;
    /// 标记收敛。 / Mark convergence.
    fn mark_converged(&mut self) -> Result<(), Self::Error>;
    /// 返回独立价格快照。 / Return an independent price snapshot.
    fn success(&mut self) -> Result<Self::Value, Self::Error>;
}

/// 在保持宿主回调及结果顺序的同时刷新束价格。
/// Refresh bunch prices while preserving host callback and result order.
pub fn refresh_bunch_shadow_prices<R: BunchShadowRefreshRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    use BunchShadowLocal as Local;

    let model = runtime.require_model()?;
    runtime.remember(Local::Model, &model)?;
    if runtime.failed(&model)? {
        return Ok(model);
    }
    let native_model = runtime.unwrap(&model)?;
    runtime.remember(Local::NativeModel, &native_model)?;
    let exported = runtime.export(&native_model)?;
    runtime.remember(Local::Exported, &exported)?;
    if runtime.failed(&exported)? {
        return runtime.mapped_failure(&exported);
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let attempt_handle = runtime.attempt_handle()?;
    if let Some(handle) = &attempt_handle {
        runtime.remember(Local::AttemptHandle, handle)?;
        if runtime.failed(handle)? {
            return runtime.mapped_failure(handle);
        }
    }
    let attempt = runtime.solve(&native_model, attempt_handle.as_ref())?;
    runtime.remember(Local::Attempt, &attempt)?;
    if runtime.failed(&attempt)? {
        if runtime.cancelled()? {
            return runtime.cancelled_result();
        }
        return runtime.mapped_failure(&attempt);
    }
    let compiled = runtime.unwrap(&attempt)?;
    runtime.remember(Local::Compiled, &compiled)?;
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let report = runtime.report(&compiled)?;
    runtime.remember(Local::Report, &report)?;
    if runtime.report_cancelled(&report)? {
        return runtime.cancelled_result();
    }
    if runtime.report_infeasible(&report)? {
        return runtime.infeasible_result();
    }
    if !runtime.report_completed(&report)? {
        return runtime.incomplete_result(&report);
    }
    let certificate_result = runtime.certificate(&compiled)?;
    let certificate_failed = runtime.failed(&certificate_result)?;
    drop(certificate_result);
    if certificate_failed {
        let certificate_result = runtime.certificate(&compiled)?;
        return runtime.mapped_failure(&certificate_result);
    }
    let handles = runtime.constraint_handles(&native_model)?;
    runtime.remember(Local::Handles, &handles)?;
    if runtime.failed(&handles)? {
        return runtime.mapped_failure(&handles);
    }
    let certificate_result = runtime.certificate(&compiled)?;
    let certificate = runtime.unwrap(&certificate_result)?;
    drop(certificate_result);
    runtime.remember(Local::Certificate, &certificate)?;
    let dual_values = runtime.empty_dual_values()?;
    runtime.remember(Local::DualValues, &dual_values)?;
    let iterable = runtime.unwrap(&handles)?;
    let mut iterator = runtime.iterator(&iterable)?;
    drop(iterable);
    while let Some(handle) = runtime.next_handle(&mut iterator)? {
        runtime.remember(Local::ConstraintHandle, &handle)?;
        let name = runtime.handle_name(&handle)?;
        let duplicate = runtime.contains_name(&dual_values, &name)?;
        drop(name);
        if duplicate {
            return runtime.duplicate_result();
        }
        let price = runtime.source_price(&native_model, &certificate, &handle)?;
        runtime.remember(Local::Price, &price)?;
        if runtime.failed(&price)? {
            return runtime.mapped_failure(&price);
        }
        let value = runtime.unwrap(&price)?;
        let name = runtime.handle_name(&handle)?;
        runtime.insert_price(&dual_values, &name, &value)?;
    }
    drop(iterator);
    let triad = runtime.current_triad()?;
    runtime.remember(Local::Triad, &triad)?;
    if runtime.failed(&triad)? {
        return runtime.mapped_failure(&triad);
    }
    let triad_model = runtime.unwrap(&triad)?;
    runtime.remember(Local::TriadModel, &triad_model)?;
    let value_count = runtime.value_count(&report)?;
    let variable_count = runtime.variable_count(&triad_model)?;
    let counts_differ = runtime.counts_differ(&value_count, &variable_count)?;
    drop(variable_count);
    drop(value_count);
    if counts_differ {
        return runtime.value_count_result();
    }
    let values = runtime.variable_values(&triad_model, &report)?;
    let prices = extract_bunch_shadow_prices(runtime, &triad_model, Some(&dual_values));
    if prices.is_err() {
        runtime.remember(Local::ValuesArgument, &values)?;
    }
    let prices = prices?;
    drop(values);
    runtime.remember(Local::Prices, &prices)?;
    if runtime.failed(&prices)? {
        return runtime.mapped_failure(&prices);
    }
    let published = runtime.unwrap(&prices)?;
    runtime.publish_prices(&published)?;
    runtime.increment_iteration()?;
    if runtime.iteration_at_limit()? {
        runtime.mark_converged()?;
    }
    runtime.success()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        events: Vec<&'static str>,
        failure: Option<&'static str>,
        cancel_at: Option<usize>,
        cancellation_checks: usize,
        infeasible: bool,
        unknown: bool,
        reentered: bool,
        fail_comparison: bool,
        published: bool,
        incremented: bool,
    }

    impl BunchShadowExtractionRuntime for Host {
        type Error = &'static str;
        type Value = &'static str;

        fn constraint_names(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("constraint-names");
            Ok("names")
        }
        fn sorter(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("sorter");
            Ok("sorter")
        }
        fn dual_names(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("dual-names");
            Ok("dual-names")
        }
        fn subtract_names(
            &mut self,
            _: &&'static str,
            _: &&'static str,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("subtract-names");
            Ok("difference")
        }
        fn sort_names(
            &mut self,
            _: &&'static str,
            _: &&'static str,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("sort-names");
            Ok("unknown")
        }
        fn has_unknown_names(&mut self, _: &&'static str) -> Result<bool, Self::Error> {
            Ok(self.unknown)
        }
        fn unknown_names_result(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("unknown-result");
            Ok("unknown-result")
        }
        fn dual_values_result(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("copy-duals");
            Ok("prices")
        }
        fn missing_duals_result(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("missing-duals");
            Ok("missing-duals")
        }
    }

    impl BunchShadowRefreshRuntime for Host {
        type Iterator = usize;

        fn remember(&mut self, _: BunchShadowLocal, _: &&'static str) -> Result<(), Self::Error> {
            Ok(())
        }
        fn require_model(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("model");
            Ok("model")
        }
        fn failed(&mut self, result: &&'static str) -> Result<bool, Self::Error> {
            Ok(self.failure == Some(*result))
        }
        fn unwrap(&mut self, result: &&'static str) -> Result<Self::Value, Self::Error> {
            Ok(result)
        }
        fn mapped_failure(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("mapped");
            Ok("mapped")
        }
        fn export(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("export");
            Ok("export")
        }
        fn cancelled(&mut self) -> Result<bool, Self::Error> {
            self.events.push("cancel-check");
            self.cancellation_checks += 1;
            Ok(self.cancel_at == Some(self.cancellation_checks))
        }
        fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("cancelled");
            Ok("cancelled")
        }
        fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            self.events.push("handle");
            Ok(Some("handle"))
        }
        fn solve(
            &mut self,
            _: &&'static str,
            _: Option<&&'static str>,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("solve");
            Ok("attempt")
        }
        fn report(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("report");
            Ok("report")
        }
        fn report_cancelled(&mut self, _: &&'static str) -> Result<bool, Self::Error> {
            self.events.push("status-cancelled");
            Ok(false)
        }
        fn report_infeasible(&mut self, _: &&'static str) -> Result<bool, Self::Error> {
            self.events.push("status-infeasible");
            Ok(self.infeasible)
        }
        fn report_completed(&mut self, _: &&'static str) -> Result<bool, Self::Error> {
            self.events.push("status-completed");
            Ok(true)
        }
        fn infeasible_result(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("infeasible");
            Ok("infeasible")
        }
        fn incomplete_result(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            Ok("incomplete")
        }
        fn certificate(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("certificate");
            Ok("certificate")
        }
        fn constraint_handles(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("handles");
            Ok("handles")
        }
        fn empty_dual_values(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("duals")
        }
        fn iterator(&mut self, _: &&'static str) -> Result<Self::Iterator, Self::Error> {
            Ok(0)
        }
        fn next_handle(
            &mut self,
            iterator: &mut usize,
        ) -> Result<Option<Self::Value>, Self::Error> {
            *iterator += 1;
            Ok(match *iterator {
                1 => Some("row-a"),
                2 => Some("row-b"),
                _ => None,
            })
        }
        fn handle_name(&mut self, handle: &&'static str) -> Result<Self::Value, Self::Error> {
            Ok(handle)
        }
        fn contains_name(
            &mut self,
            _: &&'static str,
            _: &&'static str,
        ) -> Result<bool, Self::Error> {
            Ok(false)
        }
        fn duplicate_result(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("duplicate")
        }
        fn source_price(
            &mut self,
            _: &&'static str,
            _: &&'static str,
            _: &&'static str,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("source-price");
            self.reentered = true;
            Ok("price")
        }
        fn insert_price(
            &mut self,
            _: &&'static str,
            _: &&'static str,
            _: &&'static str,
        ) -> Result<(), Self::Error> {
            Ok(())
        }
        fn current_triad(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push(if self.reentered {
                "replacement-triad"
            } else {
                "original-triad"
            });
            Ok("triad")
        }
        fn value_count(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("value-count");
            Ok("count")
        }
        fn variable_count(&mut self, _: &&'static str) -> Result<Self::Value, Self::Error> {
            self.events.push("variable-count");
            Ok("count")
        }
        fn counts_differ(
            &mut self,
            values: &&'static str,
            variables: &&'static str,
        ) -> Result<bool, Self::Error> {
            Ok(values != variables)
        }
        fn value_count_result(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("bad-count")
        }
        fn variable_values(
            &mut self,
            _: &&'static str,
            _: &&'static str,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("values");
            Ok("values")
        }
        fn publish_prices(&mut self, _: &&'static str) -> Result<(), Self::Error> {
            self.events.push("publish");
            self.published = true;
            Ok(())
        }
        fn increment_iteration(&mut self) -> Result<(), Self::Error> {
            self.events.push("increment");
            self.incremented = true;
            Ok(())
        }
        fn iteration_at_limit(&mut self) -> Result<bool, Self::Error> {
            self.events.push("compare");
            if self.fail_comparison {
                Err("comparison")
            } else {
                Ok(true)
            }
        }
        fn mark_converged(&mut self) -> Result<(), Self::Error> {
            self.events.push("converged");
            Ok(())
        }
        fn success(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("success");
            Ok("success")
        }
    }

    #[test]
    fn prices_use_the_post_callback_model_and_publish_in_order() {
        let mut host = Host::default();
        assert_eq!(refresh_bunch_shadow_prices(&mut host), Ok("success"));
        let source = host
            .events
            .iter()
            .position(|event| *event == "source-price")
            .unwrap();
        let triad = host
            .events
            .iter()
            .position(|event| *event == "replacement-triad")
            .unwrap();
        assert!(source < triad);
        assert!(host.events.ends_with(&[
            "publish",
            "increment",
            "compare",
            "converged",
            "success"
        ]));
    }

    #[test]
    fn failed_attempt_observes_cancellation_before_mapping() {
        let mut host = Host {
            failure: Some("attempt"),
            cancel_at: Some(2),
            ..Host::default()
        };
        assert_eq!(refresh_bunch_shadow_prices(&mut host), Ok("cancelled"));
        assert!(
            host.events
                .ends_with(&["solve", "cancel-check", "cancelled"])
        );
        assert!(!host.published);
    }

    #[test]
    fn infeasibility_precedes_certificate_and_comparison_keeps_publication() {
        let mut infeasible = Host {
            infeasible: true,
            ..Host::default()
        };
        assert_eq!(
            refresh_bunch_shadow_prices(&mut infeasible),
            Ok("infeasible")
        );
        assert!(!infeasible.events.contains(&"certificate"));
        let mut comparison = Host {
            fail_comparison: true,
            ..Host::default()
        };
        assert_eq!(
            refresh_bunch_shadow_prices(&mut comparison),
            Err("comparison")
        );
        assert!(comparison.published && comparison.incremented);
        assert!(
            comparison
                .events
                .ends_with(&["publish", "increment", "compare"])
        );
    }

    #[test]
    fn extraction_reads_constraints_even_when_duals_are_missing() {
        let mut host = Host::default();
        assert_eq!(
            extract_bunch_shadow_prices(&mut host, &"triad", None),
            Ok("missing-duals")
        );
        assert_eq!(host.events, ["constraint-names", "missing-duals"]);
    }
}
