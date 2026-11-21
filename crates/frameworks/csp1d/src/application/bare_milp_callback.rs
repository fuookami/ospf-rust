//! 保留宿主求解回调的 MILP 结果判断。 / MILP result decisions for host solver callbacks.

/// 用户求解器和状态比较所需的宿主协议。 / Host protocols for a user solver and its status comparison.
pub trait Csp1dMilpCallbackRuntime {
    /// 原样保留的宿主值。 / Host value preserved without conversion.
    type Value;
    /// 宿主回调或协议错误。 / Error from a host callback or protocol.
    type Error;

    /// 调用用户提供的求解器。 / Call the user-provided solver.
    fn solve(&mut self) -> Result<Self::Value, Self::Error>;
    /// 读取返回对象的状态。 / Read the returned object's status.
    fn status(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取当前的不可行状态。 / Read the current infeasible status.
    fn infeasible_status(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主协议比较状态。 / Compare statuses using the host protocol.
    fn equal(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主协议释放比较对象。 / Release comparison operands in host order.
    fn release_compared_values(&mut self, left: Self::Value, right: Self::Value) {
        drop(right);
        drop(left);
    }
    /// 按宿主协议解释比较结果。 / Interpret the comparison through the host truth protocol.
    fn truth(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
}

/// 调用显式求解回调，并保留原始结果与不可行判断。 /
/// Invoke an explicit solver callback and retain its original result and infeasibility decision.
pub fn solve_csp1d_milp_with_callback<R: Csp1dMilpCallbackRuntime>(
    runtime: &mut R,
) -> Result<(R::Value, bool), R::Error> {
    let result = runtime.solve()?;
    let status = runtime.status(&result)?;
    let infeasible = runtime.infeasible_status()?;
    let comparison = runtime.equal(&status, &infeasible);
    runtime.release_compared_values(status, infeasible);
    let comparison = comparison?;
    let rejected = runtime.truth(&comparison)?;
    drop(comparison);
    Ok((result, rejected))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Runtime {
        events: Vec<&'static str>,
        fail_at: Option<&'static str>,
        rejected: bool,
    }

    impl Runtime {
        fn event(&mut self, name: &'static str) -> Result<&'static str, &'static str> {
            self.events.push(name);
            if self.fail_at == Some(name) {
                Err(name)
            } else {
                Ok(name)
            }
        }
    }

    impl Csp1dMilpCallbackRuntime for Runtime {
        type Value = &'static str;
        type Error = &'static str;

        fn solve(&mut self) -> Result<Self::Value, Self::Error> {
            self.event("solve")
        }
        fn status(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.event("status")
        }
        fn infeasible_status(&mut self) -> Result<Self::Value, Self::Error> {
            self.event("infeasible")
        }
        fn equal(&mut self, _: &Self::Value, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.event("equal")
        }
        fn truth(&mut self, _: &Self::Value) -> Result<bool, Self::Error> {
            self.event("truth")?;
            Ok(self.rejected)
        }
    }

    #[test]
    fn callback_result_and_decision_follow_host_order() {
        for rejected in [false, true] {
            let mut runtime = Runtime {
                rejected,
                ..Default::default()
            };
            assert_eq!(
                solve_csp1d_milp_with_callback(&mut runtime),
                Ok(("solve", rejected))
            );
            assert_eq!(
                runtime.events,
                ["solve", "status", "infeasible", "equal", "truth"]
            );
        }
    }

    #[test]
    fn callback_and_protocol_errors_stop_the_lifecycle() {
        let order = ["solve", "status", "infeasible", "equal", "truth"];
        for (index, stage) in order.iter().enumerate() {
            let mut runtime = Runtime {
                fail_at: Some(stage),
                ..Default::default()
            };
            assert_eq!(solve_csp1d_milp_with_callback(&mut runtime), Err(*stage));
            assert_eq!(runtime.events, order[..=index]);
        }
    }
}
