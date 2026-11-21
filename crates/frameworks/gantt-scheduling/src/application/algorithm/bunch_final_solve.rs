//! 束编组最终模型求解的有序流程。 / Ordered final-model solve for bunch scheduling.

/// 求解期间由宿主保留的局部值。 / Locals retained by the host during the solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum BunchFinalSolveLocal {
    /// 模型结果。 / Model result.
    Model,
    /// 取消句柄结果。 / Cancellation-handle result.
    AttemptHandle,
    /// 求解结果。 / Solve result.
    Attempt,
    /// 求解报告。 / Solve report.
    Report,
    /// 按变量名排列的解值。 / Solution values by variable name.
    Values,
    /// 所选束列。 / Selected bunch columns.
    Selected,
}

/// 最终求解的失败原因。 / Final-solve failure reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BunchFinalSolveInvalid {
    /// 模型不可行。 / The model is infeasible.
    Infeasible,
    /// 求解未完成。 / The solve did not complete.
    Incomplete,
    /// 没有解。 / There is no solution.
    MissingSolution,
    /// 缺少目标值。 / The objective is missing.
    MissingObjective,
    /// 解向量长度与变量数量不同。 / The solution and variable counts differ.
    ValueCount,
}

/// 最终求解所需的宿主对象与结果协议。 / Host object and result protocols for final solving.
pub trait BunchFinalSolveRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留局部值。 / Retain a local value.
    fn remember(
        &mut self,
        local: BunchFinalSolveLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 获取模型结果。 / Require the model result.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 映射绑定错误。 / Map a binding failure.
    fn mapped_failure(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建可选取消句柄。 / Create an optional cancellation handle.
    fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 求解已编译模型。 / Solve the compiled model.
    fn solve(
        &mut self,
        model: &Self::Value,
        handle: Option<&Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct the cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 从求解结果读取报告。 / Read the report from the solve result.
    fn report(&mut self, attempt: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查报告取消状态。 / Check whether the report is cancelled.
    fn report_cancelled(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查模型不可行状态。 / Check whether the model is infeasible.
    fn infeasible(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查求解未完成状态。 / Check whether the solve is incomplete.
    fn incomplete(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查缺少解。 / Check whether the solution is missing.
    fn missing_solution(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 检查缺少目标值。 / Check whether the objective is missing.
    fn missing_objective(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 按宿主协议读取解值数量。 / Read the value count through the host protocol.
    fn value_count(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主协议读取变量数量。 / Read the variable count through the host protocol.
    fn variable_count(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主协议比较数量。 / Compare counts through the host protocol.
    fn compare_counts(
        &mut self,
        values: &Self::Value,
        variables: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主协议转换比较结果。 / Convert the comparison result through the host protocol.
    fn truthy(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 构造指定失败结果。 / Construct the specified failure result.
    fn invalid(
        &mut self,
        reason: BunchFinalSolveInvalid,
        report: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主集合协议构造变量值。 / Construct variable values using host collection protocols.
    fn values(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 从解值筛选束列。 / Select bunch columns from the solution values.
    fn select(&mut self, values: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 构造成功结果。 / Construct the success result.
    fn success(
        &mut self,
        report: &Self::Value,
        selected: &Self::Value,
        values: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按既有优先级求解并检查束编组最终模型。 / Solve and check the final bunch model in the established order.
pub fn solve_bunch_final<R: BunchFinalSolveRuntime>(runtime: &mut R) -> Result<R::Value, R::Error> {
    let model = runtime.require_model()?;
    runtime.remember(BunchFinalSolveLocal::Model, &model)?;
    if runtime.failed(&model)? {
        return Ok(model);
    }
    let handle = runtime.attempt_handle()?;
    if let Some(handle) = &handle {
        runtime.remember(BunchFinalSolveLocal::AttemptHandle, handle)?;
        if runtime.failed(handle)? {
            return runtime.mapped_failure(handle);
        }
    }
    let attempt = runtime.solve(&model, handle.as_ref())?;
    runtime.remember(BunchFinalSolveLocal::Attempt, &attempt)?;
    if runtime.failed(&attempt)? {
        if runtime.cancelled()? {
            return runtime.cancelled_result();
        }
        return runtime.mapped_failure(&attempt);
    }
    let report = runtime.report(&attempt)?;
    runtime.remember(BunchFinalSolveLocal::Report, &report)?;
    if runtime.cancelled()? || runtime.report_cancelled(&report)? {
        return runtime.cancelled_result();
    }
    if runtime.infeasible(&report)? {
        return runtime.invalid(BunchFinalSolveInvalid::Infeasible, &report);
    }
    if runtime.incomplete(&report)? {
        return runtime.invalid(BunchFinalSolveInvalid::Incomplete, &report);
    }
    if runtime.missing_solution(&report)? {
        return runtime.invalid(BunchFinalSolveInvalid::MissingSolution, &report);
    }
    if runtime.missing_objective(&report)? {
        return runtime.invalid(BunchFinalSolveInvalid::MissingObjective, &report);
    }
    let value_count = runtime.value_count(&report)?;
    let variable_count = runtime.variable_count()?;
    let comparison = runtime.compare_counts(&value_count, &variable_count)?;
    drop(variable_count);
    drop(value_count);
    let mismatch = runtime.truthy(&comparison)?;
    drop(comparison);
    if mismatch {
        return runtime.invalid(BunchFinalSolveInvalid::ValueCount, &report);
    }
    let values = runtime.values(&report)?;
    runtime.remember(BunchFinalSolveLocal::Values, &values)?;
    let selected = runtime.select(&values)?;
    runtime.remember(BunchFinalSolveLocal::Selected, &selected)?;
    runtime.success(&report, &selected, &values)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        scenario: &'static str,
        events: Vec<&'static str>,
    }

    impl BunchFinalSolveRuntime for Host {
        type Error = ();
        type Value = &'static str;

        fn remember(&mut self, _: BunchFinalSolveLocal, _: &Self::Value) -> Result<(), ()> {
            Ok(())
        }
        fn require_model(&mut self) -> Result<Self::Value, ()> {
            self.events.push("model");
            Ok("model")
        }
        fn failed(&mut self, result: &Self::Value) -> Result<bool, ()> {
            Ok(*result == self.scenario)
        }
        fn mapped_failure(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            Ok("mapped")
        }
        fn attempt_handle(&mut self) -> Result<Option<Self::Value>, ()> {
            self.events.push("handle");
            Ok(Some("handle"))
        }
        fn solve(&mut self, _: &Self::Value, _: Option<&Self::Value>) -> Result<Self::Value, ()> {
            self.events.push("solve");
            Ok("attempt")
        }
        fn cancelled(&mut self) -> Result<bool, ()> {
            self.events.push("cancelled");
            Ok(self.scenario == "cancelled")
        }
        fn cancelled_result(&mut self) -> Result<Self::Value, ()> {
            Ok("cancelled")
        }
        fn report(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("report");
            Ok("report")
        }
        fn report_cancelled(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("report_cancelled");
            Ok(self.scenario == "report_cancelled")
        }
        fn infeasible(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("infeasible");
            Ok(self.scenario == "infeasible")
        }
        fn incomplete(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("incomplete");
            Ok(self.scenario == "incomplete")
        }
        fn missing_solution(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("solution");
            Ok(self.scenario == "solution")
        }
        fn missing_objective(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("objective");
            Ok(self.scenario == "objective")
        }
        fn value_count(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("value_count");
            Ok("count")
        }
        fn variable_count(&mut self) -> Result<Self::Value, ()> {
            self.events.push("variable_count");
            Ok("count")
        }
        fn compare_counts(&mut self, _: &Self::Value, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("compare");
            Ok(if self.scenario == "count" {
                "true"
            } else {
                "false"
            })
        }
        fn truthy(&mut self, value: &Self::Value) -> Result<bool, ()> {
            Ok(*value == "true")
        }
        fn invalid(
            &mut self,
            reason: BunchFinalSolveInvalid,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            Ok(match reason {
                BunchFinalSolveInvalid::Infeasible => "infeasible",
                BunchFinalSolveInvalid::Incomplete => "incomplete",
                BunchFinalSolveInvalid::MissingSolution => "solution",
                BunchFinalSolveInvalid::MissingObjective => "objective",
                BunchFinalSolveInvalid::ValueCount => "count",
            })
        }
        fn values(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("values");
            Ok("values")
        }
        fn select(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("select");
            Ok("selected")
        }
        fn success(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            Ok("success")
        }
    }

    #[test]
    fn final_solve_preserves_failure_priority() {
        for (scenario, expected) in [
            ("model", "model"),
            ("handle", "mapped"),
            ("attempt", "mapped"),
            ("cancelled", "cancelled"),
            ("report_cancelled", "cancelled"),
            ("infeasible", "infeasible"),
            ("incomplete", "incomplete"),
            ("solution", "solution"),
            ("objective", "objective"),
            ("count", "count"),
            ("success", "success"),
        ] {
            let mut host = Host {
                scenario,
                events: Vec::new(),
            };
            assert_eq!(solve_bunch_final(&mut host), Ok(expected));
            if scenario == "success" {
                assert_eq!(
                    &host.events[host.events.len() - 5..],
                    &[
                        "value_count",
                        "variable_count",
                        "compare",
                        "values",
                        "select"
                    ]
                );
            }
            if scenario == "cancelled" {
                assert!(!host.events.contains(&"report_cancelled"));
            }
        }
    }
}
