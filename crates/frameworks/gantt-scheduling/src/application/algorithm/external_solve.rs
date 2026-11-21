//! 调用方求解器的甘特模型求解顺序。 / Gantt-model solve ordering for a caller-supplied solver.

/// 调用方求解器的状态分类。 / Status classification for a caller-supplied solver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalSolveStatus {
    /// 求解器报告错误。 / The solver reported an error.
    Error,
    /// 求解器报告不可行。 / The solver reported infeasibility.
    Infeasible,
    /// 其他状态按历史合同继续恢复。 / Other statuses continue recovery under the historical contract.
    Other,
}

/// 宿主回调、模型快照和结果发布边界。 / Host callbacks, model snapshots and result publication.
pub trait ExternalSolveRuntime {
    /// 宿主异常。 / Host exception.
    type Error;
    /// 公开结果。 / Public result.
    type Value;

    /// 原子捕获模型并生成输入；失败时返回公开错误。 / Capture the model and materialize input; return public failures.
    fn prepare(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 检查模型、问题、求解器和输入的一致性。 / Check model, problem, solver and input consistency.
    fn verify(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 调用实际传入的求解器。 / Call the supplied solver instance.
    fn solve(&mut self) -> Result<ExternalSolveStatus, Self::Error>;
    /// 检查入口是否将状态视为失败。 / Check whether the entry treats a status as failure.
    fn is_failure_status(&mut self, status: ExternalSolveStatus) -> Result<bool, Self::Error>;
    /// 构造求解器错误或不可行结果。 / Construct a solver-error or infeasible result.
    fn solver_failure(&mut self, status: ExternalSolveStatus) -> Result<Self::Value, Self::Error>;
    /// 按保存的变量顺序读取解和目标。 / Read the solution and objective in captured variable order.
    fn capture_solution(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 委托领域模型恢复排程。 / Delegate schedule recovery to the domain model.
    fn recover(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 构造既有公开方案。 / Construct the existing public solution.
    fn result(&mut self) -> Result<Self::Value, Self::Error>;
}

/// 核对求解输入，并在发布调用方结果前重新核对快照。
/// Check the solver input and recheck the snapshot before publishing the caller's result.
pub fn solve_external<R: ExternalSolveRuntime>(runtime: &mut R) -> Result<R::Value, R::Error> {
    if let Some(failure) = runtime.prepare()? {
        return Ok(failure);
    }
    if let Some(failure) = runtime.verify()? {
        return Ok(failure);
    }
    let status = runtime.solve()?;
    if let Some(failure) = runtime.verify()? {
        return Ok(failure);
    }
    if runtime.is_failure_status(status)? {
        return runtime.solver_failure(status);
    }
    if let Some(failure) = runtime.capture_solution()? {
        return Ok(failure);
    }
    if let Some(failure) = runtime.recover()? {
        return Ok(failure);
    }
    let result = runtime.result()?;
    if let Some(failure) = runtime.verify()? {
        return Ok(failure);
    }
    Ok(result)
}

/// 外部 LP 求解、价格提取和状态发布边界。 / Boundary for external LP solving, price extraction and publication.
pub trait ExternalShadowRefreshRuntime {
    /// 宿主异常。 / Host exception.
    type Error;
    /// 公开结果。 / Public result.
    type Value;

    /// 捕获模型及求解输入。 / Capture the model and solver input.
    fn prepare(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 校验已捕获的输入和服务状态。 / Validate captured input and service state.
    fn verify(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 调用外部求解器。 / Call the external solver.
    fn solve(&mut self) -> Result<ExternalSolveStatus, Self::Error>;
    /// 映射求解器失败。 / Map a solver failure.
    fn solver_failure(&mut self, status: ExternalSolveStatus) -> Result<Self::Value, Self::Error>;
    /// 提取真实对偶和价格。 / Extract real duals and prices.
    fn extract(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 在发布前构造结果快照。 / Stage the result snapshot before publication.
    fn stage_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 发布价格。 / Publish prices.
    fn publish_prices(&mut self) -> Result<(), Self::Error>;
    /// 发布完整对偶。 / Publish complete duals.
    fn publish_duals(&mut self) -> Result<(), Self::Error>;
    /// 清除不属于外部对偶的原生证书。 / Clear native evidence unrelated to the external duals.
    fn clear_certificate(&mut self) -> Result<(), Self::Error>;
    /// 递增迭代。 / Increment the iteration.
    fn increment_iteration(&mut self) -> Result<(), Self::Error>;
    /// 检查迭代上限。 / Check the iteration limit.
    fn iteration_at_limit(&mut self) -> Result<bool, Self::Error>;
    /// 标记收敛。 / Mark convergence.
    fn mark_converged(&mut self) -> Result<(), Self::Error>;
}

/// 使用外部求解器刷新影子价格，并在发布前核对模型快照。 /
/// Refresh shadow prices with an external solver, checking the model snapshot before publication.
pub fn refresh_external_shadow_prices<R: ExternalShadowRefreshRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    if let Some(failure) = runtime.prepare()? {
        return Ok(failure);
    }
    if let Some(failure) = runtime.verify()? {
        return Ok(failure);
    }
    let status = runtime.solve()?;
    if let Some(failure) = runtime.verify()? {
        return Ok(failure);
    }
    if status != ExternalSolveStatus::Other {
        return runtime.solver_failure(status);
    }
    if let Some(failure) = runtime.extract()? {
        return Ok(failure);
    }
    let result = runtime.stage_result()?;
    if let Some(failure) = runtime.verify()? {
        return Ok(failure);
    }
    runtime.publish_prices()?;
    runtime.publish_duals()?;
    runtime.clear_certificate()?;
    runtime.increment_iteration()?;
    if runtime.iteration_at_limit()? {
        runtime.mark_converged()?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{
        ExternalShadowRefreshRuntime, ExternalSolveRuntime, ExternalSolveStatus,
        refresh_external_shadow_prices, solve_external,
    };
    use std::convert::Infallible;

    struct Runtime {
        events: Vec<&'static str>,
        fail_at: Option<usize>,
        status: ExternalSolveStatus,
        accept_infeasible: bool,
    }

    impl Runtime {
        fn record(&mut self, event: &'static str) -> Option<&'static str> {
            self.events.push(event);
            (self.fail_at == Some(self.events.len())).then_some("failed")
        }
    }

    impl ExternalSolveRuntime for Runtime {
        type Error = Infallible;
        type Value = &'static str;

        fn prepare(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            Ok(self.record("prepare"))
        }

        fn verify(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            Ok(self.record("verify"))
        }

        fn solve(&mut self) -> Result<ExternalSolveStatus, Self::Error> {
            self.record("solve");
            Ok(self.status)
        }

        fn is_failure_status(&mut self, status: ExternalSolveStatus) -> Result<bool, Self::Error> {
            Ok(status == ExternalSolveStatus::Error
                || (status == ExternalSolveStatus::Infeasible && !self.accept_infeasible))
        }

        fn solver_failure(
            &mut self,
            _status: ExternalSolveStatus,
        ) -> Result<Self::Value, Self::Error> {
            self.record("solver_failure");
            Ok("solver_failure")
        }

        fn capture_solution(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            Ok(self.record("capture"))
        }

        fn recover(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            Ok(self.record("recover"))
        }

        fn result(&mut self) -> Result<Self::Value, Self::Error> {
            self.record("result");
            Ok("solution")
        }
    }

    impl ExternalShadowRefreshRuntime for Runtime {
        type Error = Infallible;
        type Value = &'static str;

        fn prepare(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            Ok(self.record("prepare"))
        }
        fn verify(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            Ok(self.record("verify"))
        }
        fn solve(&mut self) -> Result<ExternalSolveStatus, Self::Error> {
            self.record("solve");
            Ok(self.status)
        }
        fn solver_failure(&mut self, _: ExternalSolveStatus) -> Result<Self::Value, Self::Error> {
            self.record("solver_failure");
            Ok("solver_failure")
        }
        fn extract(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            Ok(self.record("extract"))
        }
        fn stage_result(&mut self) -> Result<Self::Value, Self::Error> {
            self.record("stage");
            Ok("prices")
        }
        fn publish_prices(&mut self) -> Result<(), Self::Error> {
            self.record("publish-prices");
            Ok(())
        }
        fn publish_duals(&mut self) -> Result<(), Self::Error> {
            self.record("publish-duals");
            Ok(())
        }
        fn clear_certificate(&mut self) -> Result<(), Self::Error> {
            self.record("clear-certificate");
            Ok(())
        }
        fn increment_iteration(&mut self) -> Result<(), Self::Error> {
            self.record("increment");
            Ok(())
        }
        fn iteration_at_limit(&mut self) -> Result<bool, Self::Error> {
            self.record("limit");
            Ok(true)
        }
        fn mark_converged(&mut self) -> Result<(), Self::Error> {
            self.record("converged");
            Ok(())
        }
    }

    #[test]
    fn external_shadow_checks_snapshot_before_publication() {
        let mut runtime = Runtime {
            events: Vec::new(),
            fail_at: None,
            status: ExternalSolveStatus::Other,
            accept_infeasible: false,
        };
        assert_eq!(refresh_external_shadow_prices(&mut runtime), Ok("prices"));
        assert_eq!(
            runtime.events,
            [
                "prepare",
                "verify",
                "solve",
                "verify",
                "extract",
                "stage",
                "verify",
                "publish-prices",
                "publish-duals",
                "clear-certificate",
                "increment",
                "limit",
                "converged",
            ]
        );
        for fail_at in [1, 2, 4, 5, 7] {
            let mut stale = Runtime {
                events: Vec::new(),
                fail_at: Some(fail_at),
                status: ExternalSolveStatus::Other,
                accept_infeasible: false,
            };
            assert_eq!(refresh_external_shadow_prices(&mut stale), Ok("failed"));
            assert!(!stale.events.contains(&"publish-prices"));
        }
        for status in [ExternalSolveStatus::Error, ExternalSolveStatus::Infeasible] {
            let mut failed = Runtime {
                events: Vec::new(),
                fail_at: None,
                status,
                accept_infeasible: false,
            };
            assert_eq!(
                refresh_external_shadow_prices(&mut failed),
                Ok("solver_failure")
            );
            assert!(!failed.events.contains(&"extract"));
        }
    }

    #[test]
    fn successful_solve_checks_the_snapshot_before_and_after_callbacks() {
        let mut runtime = Runtime {
            events: Vec::new(),
            fail_at: None,
            status: ExternalSolveStatus::Other,
            accept_infeasible: false,
        };

        assert_eq!(solve_external(&mut runtime), Ok("solution"));
        assert_eq!(
            runtime.events,
            [
                "prepare", "verify", "solve", "verify", "capture", "recover", "result", "verify"
            ]
        );
    }

    #[test]
    fn failure_stops_before_later_callbacks_or_publication() {
        let events = [
            "prepare", "verify", "solve", "verify", "capture", "recover", "result", "verify",
        ];
        for index in [1, 2, 4, 5, 6, 8] {
            let mut runtime = Runtime {
                events: Vec::new(),
                fail_at: Some(index),
                status: ExternalSolveStatus::Other,
                accept_infeasible: false,
            };
            assert_eq!(solve_external(&mut runtime), Ok("failed"));
            assert_eq!(runtime.events, events[..index]);
        }
    }

    #[test]
    fn solver_errors_do_not_attempt_recovery() {
        for status in [ExternalSolveStatus::Error, ExternalSolveStatus::Infeasible] {
            let mut runtime = Runtime {
                events: Vec::new(),
                fail_at: None,
                status,
                accept_infeasible: false,
            };
            assert_eq!(solve_external(&mut runtime), Ok("solver_failure"));
            assert_eq!(
                runtime.events,
                ["prepare", "verify", "solve", "verify", "solver_failure"]
            );
        }
    }

    #[test]
    fn publication_can_preserve_the_historical_infeasible_behavior() {
        let mut runtime = Runtime {
            events: Vec::new(),
            fail_at: None,
            status: ExternalSolveStatus::Infeasible,
            accept_infeasible: true,
        };
        assert_eq!(solve_external(&mut runtime), Ok("solution"));
        assert!(runtime.events.contains(&"recover"));
    }
}
