//! 束调度公开入口的有序求解与快照发布。 / Ordered bunch schedule extraction and publication.

/// 发布期间由宿主持有的局部值。 / Host locals retained during extraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum BunchScheduleLocal {
    /// 求解器结果。 / Solver result.
    SolverResult,
    /// 求解器名称。 / Solver name.
    Solver,
    /// 编译模型结果。 / Compiled-model result.
    Triad,
    /// 求解结果。 / Solve result.
    Solved,
    /// 求解报告。 / Solve report.
    Report,
    /// 未使用的求解输出。 / Ignored solve output.
    Ignored,
    /// 求解变量值。 / Solved variable values.
    Values,
    /// 恢复结果。 / Recovery result.
    Recovered,
    /// 恢复快照。 / Recovered snapshot.
    Recovery,
}

/// 调度求解及发布的宿主协议。 / Host protocols for schedule extraction and publication.
pub trait BunchScheduleRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留局部值。 / Retain a local value.
    fn remember(
        &mut self,
        local: BunchScheduleLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 检查模型。 / Check the model.
    fn has_model(&mut self) -> Result<bool, Self::Error>;
    /// 检查问题。 / Check the problem.
    fn has_problem(&mut self) -> Result<bool, Self::Error>;
    /// 创建未注册错误。 / Create an unregistered failure.
    fn unregistered(&mut self) -> Result<Self::Value, Self::Error>;
    /// 是否使用调用方求解器。 / Whether the caller's solver is selected.
    fn external_mode(&mut self) -> Result<bool, Self::Error>;
    /// 是否传入外部求解不支持的停止控制。 / Whether external solving has unsupported stop controls.
    fn external_controls(&mut self) -> Result<bool, Self::Error>;
    /// 构造停止控制不受支持的结果。 / Construct the unsupported-controls result.
    fn external_controls_unsupported(&mut self) -> Result<Self::Value, Self::Error>;
    /// 用调用方求解器提取调度。 / Extract the schedule using the caller's solver.
    fn external(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取求解器结果。 / Get the solver result.
    fn solver(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射失败。 / Map a failure.
    fn mapped_failure(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 判断是否有活动列。 / Check whether active columns exist.
    fn has_active_columns(&mut self) -> Result<bool, Self::Error>;
    /// 恢复有限束列。 / Recover the finite bunch columns.
    fn finite(&mut self, solver: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取编译模型。 / Read the compiled model.
    fn triad(&mut self) -> Result<Self::Value, Self::Error>;
    /// 求解编译模型。 / Solve the compiled model.
    fn solve(
        &mut self,
        solver: &Self::Value,
        triad: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 解包求解输出。 / Unpack the solve output.
    fn unpack_solve(
        &mut self,
        value: Self::Value,
    ) -> Result<(Self::Value, Self::Value, Self::Value), Self::Error>;
    /// 从变量值恢复排程。 / Recover a schedule from values.
    fn recover(&mut self, values: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 查找成功结果构造器。 / Resolve the success constructor.
    fn success_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 查找方案构造器。 / Resolve the solution constructor.
    fn solution_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 构造方案名称。 / Build the solution name.
    fn name(&mut self) -> Result<Self::Value, Self::Error>;
    /// 构造排程条目。 / Build schedule entries.
    fn schedule(&mut self, recovery: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取完工时间。 / Read the makespan.
    fn makespan(&mut self, recovery: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取目标值。 / Read the objective.
    fn objective(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 构造资源利用率。 / Build resource utilizations.
    fn resources(&mut self, recovery: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 判断最优状态，保留宿主比较结果。 / Compare optimal status, preserving the host result.
    fn optimal(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取迭代次数。 / Read the iteration count.
    fn iteration(&mut self) -> Result<Self::Value, Self::Error>;
    /// 构造方案快照。 / Construct the solution snapshot.
    fn solution(
        &mut self,
        constructor: &Self::Value,
        fields: &[Self::Value; 7],
    ) -> Result<Self::Value, Self::Error>;
    /// 发布成功结果。 / Publish the success result.
    fn success(
        &mut self,
        constructor: &Self::Value,
        value: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按既有顺序求解并发布束调度方案。 / Extract a bunch schedule in the established order.
pub fn extract_bunch_schedule<R: BunchScheduleRuntime>(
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
    runtime.remember(BunchScheduleLocal::SolverResult, &solver_result)?;
    if runtime.failed(&solver_result)? {
        return Ok(solver_result);
    }
    let solver = runtime.unwrap(&solver_result)?;
    runtime.remember(BunchScheduleLocal::Solver, &solver)?;
    if runtime.has_active_columns()? {
        return runtime.finite(&solver);
    }
    let triad = runtime.triad()?;
    runtime.remember(BunchScheduleLocal::Triad, &triad)?;
    if runtime.failed(&triad)? {
        return runtime.mapped_failure(&triad);
    }
    let solved = runtime.solve(&solver, &triad)?;
    runtime.remember(BunchScheduleLocal::Solved, &solved)?;
    if runtime.failed(&solved)? {
        return Ok(solved);
    }
    let values = runtime.unwrap(&solved)?;
    let (report, ignored, values) = runtime.unpack_solve(values)?;
    runtime.remember(BunchScheduleLocal::Report, &report)?;
    runtime.remember(BunchScheduleLocal::Ignored, &ignored)?;
    runtime.remember(BunchScheduleLocal::Values, &values)?;
    let recovered = runtime.recover(&values)?;
    runtime.remember(BunchScheduleLocal::Recovered, &recovered)?;
    if runtime.failed(&recovered)? {
        return runtime.mapped_failure(&recovered);
    }
    let recovery = runtime.unwrap(&recovered)?;
    runtime.remember(BunchScheduleLocal::Recovery, &recovery)?;
    let ok = runtime.success_constructor()?;
    let constructor = runtime.solution_constructor()?;
    let fields = [
        runtime.name()?,
        runtime.schedule(&recovery)?,
        runtime.makespan(&recovery)?,
        runtime.objective(&report)?,
        runtime.resources(&recovery)?,
        runtime.optimal(&report)?,
        runtime.iteration()?,
    ];
    let solution = runtime.solution(&constructor, &fields)?;
    drop(fields);
    drop(constructor);
    runtime.success(&ok, &solution)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        model: bool,
        active: bool,
        events: Vec<&'static str>,
    }

    macro_rules! value {
        ($name:ident, $event:literal, $result:literal) => {
            fn $name(&mut self) -> Result<Self::Value, Self::Error> {
                self.events.push($event);
                Ok($result)
            }
        };
    }

    macro_rules! field {
        ($name:ident, $event:literal) => {
            fn $name(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
                self.events.push($event);
                Ok($event)
            }
        };
    }

    impl BunchScheduleRuntime for Host {
        type Error = ();
        type Value = &'static str;

        fn remember(&mut self, _: BunchScheduleLocal, _: &Self::Value) -> Result<(), ()> {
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
        value!(unregistered, "unregistered", "unregistered");
        fn external_mode(&mut self) -> Result<bool, ()> {
            Ok(false)
        }
        fn external_controls(&mut self) -> Result<bool, ()> {
            unreachable!()
        }
        value!(external_controls_unsupported, "unsupported", "unsupported");
        value!(external, "external", "external");
        value!(solver, "solver", "solver-result");
        fn failed(&mut self, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("check");
            Ok(false)
        }
        fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("unwrap");
            Ok(match *value {
                "solver-result" => "scip",
                "solved" => "solve-output",
                "recovered" => "recovery",
                _ => unreachable!(),
            })
        }
        field!(mapped_failure, "mapped-failure");
        fn has_active_columns(&mut self) -> Result<bool, ()> {
            self.events.push("active");
            Ok(self.active)
        }
        field!(finite, "finite");
        value!(triad, "triad", "triad");
        fn solve(&mut self, _: &Self::Value, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("solve");
            Ok("solved")
        }
        fn unpack_solve(
            &mut self,
            _: Self::Value,
        ) -> Result<(Self::Value, Self::Value, Self::Value), ()> {
            self.events.push("unpack");
            Ok(("report", "ignored", "values"))
        }
        fn recover(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("recover");
            Ok("recovered")
        }
        value!(success_constructor, "ok-constructor", "ok");
        value!(solution_constructor, "solution-constructor", "constructor");
        value!(name, "name", "name");
        field!(schedule, "schedule");
        field!(makespan, "makespan");
        field!(objective, "objective");
        field!(resources, "resources");
        field!(optimal, "optimal");
        value!(iteration, "iteration", "iteration");
        fn solution(
            &mut self,
            _: &Self::Value,
            fields: &[Self::Value; 7],
        ) -> Result<Self::Value, ()> {
            self.events.push("solution");
            assert_eq!(
                fields,
                &[
                    "name",
                    "schedule",
                    "makespan",
                    "objective",
                    "resources",
                    "optimal",
                    "iteration"
                ]
            );
            Ok("snapshot")
        }
        fn success(&mut self, _: &Self::Value, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("success");
            Ok("success")
        }
    }

    #[test]
    fn extraction_short_circuits_before_problem_and_solver() {
        let mut host = Host {
            model: false,
            active: false,
            events: Vec::new(),
        };
        assert_eq!(extract_bunch_schedule(&mut host), Ok("unregistered"));
        assert_eq!(host.events, ["model", "unregistered"]);
    }

    #[test]
    fn extraction_preserves_branch_and_snapshot_order() {
        let mut host = Host {
            model: true,
            active: true,
            events: Vec::new(),
        };
        assert_eq!(extract_bunch_schedule(&mut host), Ok("finite"));
        assert_eq!(
            host.events,
            [
                "model", "problem", "solver", "check", "unwrap", "active", "finite"
            ]
        );
        host.active = false;
        host.events.clear();
        assert_eq!(extract_bunch_schedule(&mut host), Ok("success"));
        assert_eq!(
            host.events,
            [
                "model",
                "problem",
                "solver",
                "check",
                "unwrap",
                "active",
                "triad",
                "check",
                "solve",
                "check",
                "unwrap",
                "unpack",
                "recover",
                "check",
                "unwrap",
                "ok-constructor",
                "solution-constructor",
                "name",
                "schedule",
                "makespan",
                "objective",
                "resources",
                "optimal",
                "iteration",
                "solution",
                "success"
            ]
        );
    }
}
