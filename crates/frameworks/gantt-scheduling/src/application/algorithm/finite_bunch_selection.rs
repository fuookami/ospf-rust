//! 有限束列求解与报告校验。 / Finite-bunch solve and report validation.

/// 求解期间需由宿主持有的局部值。 / Locals retained by the host during a solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum FiniteBunchLocal {
    /// 问题结果。 / Problem result.
    Problem,
    /// 已注册问题。 / Registered problem.
    Registered,
    /// 已解析的求解入口。 / Resolved solve entry.
    SolveEntry,
    /// 单位结果。 / Units result.
    Units,
    /// 资源单位。 / Resource units.
    ResourceUnits,
    /// 成本单位。 / Cost unit.
    CostUnit,
    /// 取消句柄结果。 / Cancellation-handle result.
    AttemptHandle,
    /// 求解结果。 / Solve result.
    Solved,
    /// 已解包的求解输出。 / Unwrapped solve output.
    Output,
    /// 求解报告。 / Solve report.
    Report,
    /// 报告校验结果。 / Report-validation result.
    ReportValidation,
}

/// 有限束列求解所需的宿主协议。 / Host protocols for finite-bunch solving.
pub trait FiniteBunchSelectionRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留局部值。 / Retain a local value.
    fn remember(&mut self, local: FiniteBunchLocal, value: &Self::Value)
    -> Result<(), Self::Error>;
    /// 获取已注册问题。 / Require the registered problem.
    fn require_problem(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射绑定错误。 / Map a binding failure.
    fn mapped_failure(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 解析求解入口。 / Resolve the solve entry.
    fn solve_entry(&mut self) -> Result<Self::Value, Self::Error>;
    /// 创建资源和成本单位。 / Create resource and cost units.
    fn units(&mut self, problem: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主序列协议解包单位。 / Unpack units using the host sequence protocol.
    fn unpack_units(
        &mut self,
        units: Self::Value,
    ) -> Result<(Self::Value, Self::Value), Self::Error>;
    /// 创建可选取消句柄。 / Create an optional cancellation handle.
    fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 求解有限束列。 / Solve the finite bunch columns.
    fn solve(
        &mut self,
        entry: &Self::Value,
        problem: &Self::Value,
        resource_units: &Self::Value,
        cost_unit: &Self::Value,
        handle: Option<&Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
    /// 检查取消状态。 / Check cancellation.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 构造取消结果。 / Construct the cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 读取报告。 / Read the report.
    fn report(&mut self, output: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 检查不可行状态。 / Check infeasibility.
    fn infeasible(&mut self, report: &Self::Value) -> Result<bool, Self::Error>;
    /// 构造不可行结果。 / Construct the infeasible result.
    fn infeasible_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 校验报告。 / Validate the report.
    fn validate_report(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取解结果。 / Read the solution result.
    fn solution(&mut self, output: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 解析成功结果构造器。 / Resolve the success constructor.
    fn success_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 构造成功结果。 / Construct the success result.
    fn success(
        &mut self,
        constructor: &Self::Value,
        selection: &Self::Value,
        report: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按既有顺序求解有限束列并保留部分失败结果。
/// Solve finite bunch columns in the established order, preserving partial failures.
pub fn select_finite_bunch<R: FiniteBunchSelectionRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    let problem = runtime.require_problem()?;
    runtime.remember(FiniteBunchLocal::Problem, &problem)?;
    if runtime.failed(&problem)? {
        return Ok(problem);
    }
    let registered = runtime.unwrap(&problem)?;
    runtime.remember(FiniteBunchLocal::Registered, &registered)?;
    let entry = runtime.solve_entry()?;
    runtime.remember(FiniteBunchLocal::SolveEntry, &entry)?;
    let units = runtime.units(&registered)?;
    runtime.remember(FiniteBunchLocal::Units, &units)?;
    if runtime.failed(&units)? {
        return runtime.mapped_failure(&units);
    }
    let unit_values = runtime.unwrap(&units)?;
    let (resource_units, cost_unit) = runtime.unpack_units(unit_values)?;
    runtime.remember(FiniteBunchLocal::ResourceUnits, &resource_units)?;
    runtime.remember(FiniteBunchLocal::CostUnit, &cost_unit)?;
    let handle = runtime.attempt_handle()?;
    if let Some(handle) = &handle {
        runtime.remember(FiniteBunchLocal::AttemptHandle, handle)?;
        if runtime.failed(handle)? {
            return runtime.mapped_failure(handle);
        }
    }
    let solved = runtime.solve(
        &entry,
        &registered,
        &resource_units,
        &cost_unit,
        handle.as_ref(),
    )?;
    runtime.remember(FiniteBunchLocal::Solved, &solved)?;
    if runtime.failed(&solved)? {
        if runtime.cancelled()? {
            return runtime.cancelled_result();
        }
        return runtime.mapped_failure(&solved);
    }
    let output = runtime.unwrap(&solved)?;
    runtime.remember(FiniteBunchLocal::Output, &output)?;
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let report = runtime.report(&output)?;
    runtime.remember(FiniteBunchLocal::Report, &report)?;
    if runtime.infeasible(&report)? {
        return runtime.infeasible_result();
    }
    let validation = runtime.validate_report(&report)?;
    runtime.remember(FiniteBunchLocal::ReportValidation, &validation)?;
    if runtime.failed(&validation)? {
        return Ok(validation);
    }
    let solution = runtime.solution(&output)?;
    let failed = runtime.failed(&solution)?;
    drop(solution);
    if failed {
        let solution = runtime.solution(&output)?;
        return runtime.mapped_failure(&solution);
    }
    let constructor = runtime.success_constructor()?;
    let solution = runtime.solution(&output)?;
    let selection = runtime.unwrap(&solution)?;
    drop(solution);
    runtime.success(&constructor, &selection, &report)
}

/// 有限束列报告失败原因。 / Finite-bunch report failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiniteBunchReportInvalid {
    /// 报告没有解。 / The report has no solution.
    MissingSolution,
    /// 求解未完成。 / The solve did not complete.
    Incomplete,
    /// 报告没有目标值。 / The report has no objective value.
    MissingObjective,
}

/// 有限束列报告的宿主比较与错误协议。 / Host comparison and failure protocols for finite-bunch reports.
pub trait FiniteBunchReportRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 是否没有解。 / Whether the report has no solution.
    fn missing_solution(&mut self) -> Result<bool, Self::Error>;
    /// 求解是否未完成。 / Whether the solve did not complete.
    fn incomplete(&mut self) -> Result<bool, Self::Error>;
    /// 是否缺少目标值。 / Whether the objective is missing.
    fn missing_objective(&mut self) -> Result<bool, Self::Error>;
    /// 构造指定错误结果。 / Construct the specified failure result.
    fn invalid(&mut self, reason: FiniteBunchReportInvalid) -> Result<Self::Value, Self::Error>;
    /// 构造成功结果。 / Construct the success result.
    fn success(&mut self) -> Result<Self::Value, Self::Error>;
}

/// 按既有优先级判断有限束列报告能否发布。
/// Determine whether a finite-bunch report is publishable in the established order.
pub fn validate_finite_bunch_report<R: FiniteBunchReportRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    if runtime.missing_solution()? {
        return runtime.invalid(FiniteBunchReportInvalid::MissingSolution);
    }
    if runtime.incomplete()? {
        return runtime.invalid(FiniteBunchReportInvalid::Incomplete);
    }
    if runtime.missing_objective()? {
        return runtime.invalid(FiniteBunchReportInvalid::MissingObjective);
    }
    runtime.success()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        scenario: &'static str,
        events: Vec<&'static str>,
    }

    impl FiniteBunchSelectionRuntime for Host {
        type Error = ();
        type Value = &'static str;

        fn remember(&mut self, _: FiniteBunchLocal, _: &Self::Value) -> Result<(), Self::Error> {
            Ok(())
        }
        fn require_problem(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("problem");
            Ok("problem")
        }
        fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error> {
            self.events.push("check");
            Ok(*result == self.scenario
                || (*result == "solved" && self.scenario == "cancelled-failure"))
        }
        fn unwrap(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("unwrap");
            Ok(match *result {
                "problem" => "registered",
                "units" => "unit-values",
                "solved" => "output",
                "solution" => "selection",
                _ => *result,
            })
        }
        fn mapped_failure(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("mapped");
            Ok("mapped")
        }
        fn solve_entry(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("entry");
            Ok("entry")
        }
        fn units(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("units");
            Ok("units")
        }
        fn unpack_units(
            &mut self,
            _: Self::Value,
        ) -> Result<(Self::Value, Self::Value), Self::Error> {
            self.events.push("unpack");
            Ok(("resource-units", "cost-unit"))
        }
        fn attempt_handle(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            self.events.push("handle");
            Ok(Some("handle"))
        }
        fn solve(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: Option<&Self::Value>,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("solve");
            Ok("solved")
        }
        fn cancelled(&mut self) -> Result<bool, Self::Error> {
            self.events.push("cancelled");
            Ok(self.scenario == "cancelled-failure" || self.scenario == "cancelled-success")
        }
        fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("cancelled")
        }
        fn report(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("report");
            Ok("report")
        }
        fn infeasible(&mut self, _: &Self::Value) -> Result<bool, Self::Error> {
            self.events.push("infeasible");
            Ok(self.scenario == "infeasible")
        }
        fn infeasible_result(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("infeasible")
        }
        fn validate_report(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("validate");
            Ok("validation")
        }
        fn solution(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("solution");
            Ok("solution")
        }
        fn success_constructor(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("constructor");
            Ok("constructor")
        }
        fn success(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("success");
            Ok("success")
        }
    }

    #[test]
    fn finite_selection_observes_failures_and_cancellation_in_order() {
        for (scenario, outcome) in [
            ("problem", "problem"),
            ("units", "mapped"),
            ("handle", "mapped"),
            ("solved", "mapped"),
            ("cancelled-failure", "cancelled"),
            ("cancelled-success", "cancelled"),
            ("infeasible", "infeasible"),
            ("validation", "validation"),
            ("solution", "mapped"),
            ("success", "success"),
        ] {
            let mut host = Host {
                scenario,
                events: Vec::new(),
            };
            assert_eq!(select_finite_bunch(&mut host), Ok(outcome));
            if scenario == "success" {
                assert_eq!(
                    host.events
                        .iter()
                        .filter(|event| **event == "solution")
                        .count(),
                    2
                );
                assert!(
                    host.events.iter().position(|event| *event == "entry")
                        < host.events.iter().position(|event| *event == "units")
                );
            }
            if scenario == "cancelled-success" {
                assert!(!host.events.contains(&"report"));
            }
        }
    }

    struct ReportHost {
        scenario: &'static str,
        events: Vec<&'static str>,
    }

    impl FiniteBunchReportRuntime for ReportHost {
        type Error = ();
        type Value = &'static str;

        fn missing_solution(&mut self) -> Result<bool, Self::Error> {
            self.events.push("solution");
            Ok(self.scenario == "solution")
        }
        fn incomplete(&mut self) -> Result<bool, Self::Error> {
            self.events.push("completion");
            Ok(self.scenario == "completion")
        }
        fn missing_objective(&mut self) -> Result<bool, Self::Error> {
            self.events.push("objective");
            Ok(self.scenario == "objective")
        }
        fn invalid(
            &mut self,
            reason: FiniteBunchReportInvalid,
        ) -> Result<Self::Value, Self::Error> {
            Ok(match reason {
                FiniteBunchReportInvalid::MissingSolution => "solution",
                FiniteBunchReportInvalid::Incomplete => "completion",
                FiniteBunchReportInvalid::MissingObjective => "objective",
            })
        }
        fn success(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("success")
        }
    }

    #[test]
    fn finite_report_stops_at_the_first_failure() {
        for (scenario, expected) in [
            ("solution", vec!["solution"]),
            ("completion", vec!["solution", "completion"]),
            ("objective", vec!["solution", "completion", "objective"]),
            ("success", vec!["solution", "completion", "objective"]),
        ] {
            let mut host = ReportHost {
                scenario,
                events: Vec::new(),
            };
            assert_eq!(validate_finite_bunch_report(&mut host), Ok(scenario));
            assert_eq!(host.events, expected);
        }
    }
}
