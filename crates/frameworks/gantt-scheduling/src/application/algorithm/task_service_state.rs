//! 任务服务的价格、迭代与有限池状态。 / Task-service prices, iteration and finite-pool state.

/// 由宿主保存值和证书协议的任务服务状态。 / Task-service state with host-owned value and certificate protocols.
#[derive(Debug)]
pub struct TaskServiceState<P, C, I> {
    prices: P,
    duals: P,
    certificate: Option<C>,
    iteration: I,
    converged: bool,
    exhausted: bool,
}

impl<P: Default, C, I> TaskServiceState<P, C, I> {
    /// 创建空状态。 / Create an empty state.
    pub fn new(iteration: I) -> Self {
        Self {
            prices: P::default(),
            duals: P::default(),
            certificate: None,
            iteration,
            converged: false,
            exhausted: false,
        }
    }

    /// 返回已发布价格。 / Return the published prices.
    pub fn prices(&self) -> &P {
        &self.prices
    }

    /// 返回完整源行对偶。 / Return the complete source-row duals.
    pub fn duals(&self) -> &P {
        &self.duals
    }

    /// 返回当前定价证据。 / Return the current pricing evidence.
    pub fn certificate(&self) -> Option<&C> {
        self.certificate.as_ref()
    }

    /// 返回当前迭代值。 / Return the current iteration value.
    pub fn iteration(&self) -> &I {
        &self.iteration
    }

    /// 返回收敛状态。 / Return the convergence state.
    pub fn converged(&self) -> bool {
        self.converged
    }

    /// 返回有限池耗尽状态。 / Return the finite-pool exhaustion state.
    pub fn exhausted(&self) -> bool {
        self.exhausted
    }

    /// 替换价格并返回旧值，供宿主在锁外释放。 / Replace prices and return the old value for release outside the host lock.
    pub fn replace_prices(&mut self, prices: P) -> P {
        std::mem::replace(&mut self.prices, prices)
    }

    /// 替换对偶并返回旧值。 / Replace duals and return the old value.
    pub fn replace_duals(&mut self, duals: P) -> P {
        std::mem::replace(&mut self.duals, duals)
    }

    /// 替换证据并返回旧值。 / Replace evidence and return the old value.
    pub fn replace_certificate(&mut self, certificate: Option<C>) -> Option<C> {
        std::mem::replace(&mut self.certificate, certificate)
    }

    /// 当证据不属于当前模型时清除它。 / Clear evidence when it does not belong to the current model.
    pub fn invalidate_certificate(&mut self, matches_model: bool) -> Option<C> {
        if matches_model {
            None
        } else {
            self.certificate.take()
        }
    }

    /// 替换迭代值并返回旧值。 / Replace the iteration value and return the old value.
    pub fn replace_iteration(&mut self, iteration: I) -> I {
        std::mem::replace(&mut self.iteration, iteration)
    }

    /// 设置收敛状态。 / Set the convergence state.
    pub fn set_converged(&mut self, converged: bool) {
        self.converged = converged;
    }

    /// 设置有限池耗尽状态。 / Set the finite-pool exhaustion state.
    pub fn set_exhausted(&mut self, exhausted: bool) {
        self.exhausted = exhausted;
    }

    /// 清空已发布价格与对偶。 / Clear published prices and duals.
    pub fn clear_prices(&mut self) -> (P, P) {
        (
            std::mem::take(&mut self.prices),
            std::mem::take(&mut self.duals),
        )
    }

    /// 为新问题重置状态；证据由模型替换时单独校验。 / Reset for a new problem; model replacement checks evidence separately.
    pub fn reset_problem(&mut self, zero: I) -> (P, P, I) {
        let (prices, duals) = self.clear_prices();
        let iteration = self.replace_iteration(zero);
        self.converged = false;
        self.exhausted = false;
        (prices, duals, iteration)
    }

    /// 列变化后清空价格并重置收敛和耗尽状态。 / Clear prices and reset convergence and exhaustion after a column change.
    pub fn reset_columns(&mut self) -> (P, P) {
        let old = self.clear_prices();
        self.converged = false;
        self.exhausted = false;
        old
    }

    /// 开始有限池运行时重置迭代、标志与价格。 / Reset iteration, flags and prices at the start of a finite-pool run.
    pub fn reset_pool(&mut self, zero: I) -> (P, P, I) {
        let iteration = self.replace_iteration(zero);
        self.converged = false;
        self.exhausted = false;
        let (prices, duals) = self.clear_prices();
        (prices, duals, iteration)
    }

    /// 完成有限池运行；只有已耗尽时设置耗尽标志。 / Finish a finite-pool run; set exhaustion only when exhausted.
    pub fn finish_pool(&mut self, exhausted: bool) {
        self.converged = true;
        if exhausted {
            self.exhausted = true;
        }
    }
}

/// 保留宿主可变价格对象和重入行为的状态重置边界。 /
/// State-reset boundary preserving host-owned mutable price objects and reentrancy.
pub trait TaskServiceResetRuntime {
    /// 宿主错误。 / Host error.
    type Error;

    /// 原地清空当前任务价格。 / Clear the current task prices in place.
    fn clear_prices(&mut self) -> Result<(), Self::Error>;
    /// 原地清空当前对偶值。 / Clear the current dual values in place.
    fn clear_duals(&mut self) -> Result<(), Self::Error>;
    /// 重置迭代值。 / Reset the iteration value.
    fn reset_iteration(&mut self) -> Result<(), Self::Error>;
    /// 清除收敛标志。 / Clear the convergence flag.
    fn reset_converged(&mut self) -> Result<(), Self::Error>;
    /// 清除有限池耗尽标志。 / Clear the finite-pool exhaustion flag.
    fn reset_exhausted(&mut self) -> Result<(), Self::Error>;
}

/// 按原顺序清空价格和对偶，允许清空价格时替换对偶对象。 /
/// Clear prices and duals in order, allowing price cleanup to replace the dual object.
pub fn clear_task_service_prices<R: TaskServiceResetRuntime>(
    runtime: &mut R,
) -> Result<(), R::Error> {
    runtime.clear_prices()?;
    runtime.clear_duals()
}

/// 按注册路径的原顺序重置任务服务状态。 / Reset task-service state in registration order.
pub fn reset_task_service_problem<R: TaskServiceResetRuntime>(
    runtime: &mut R,
) -> Result<(), R::Error> {
    clear_task_service_prices(runtime)?;
    runtime.reset_iteration()?;
    runtime.reset_converged()?;
    runtime.reset_exhausted()
}

/// 按列变更路径的原顺序重置任务服务状态。 / Reset task-service state in column-change order.
pub fn reset_task_service_columns<R: TaskServiceResetRuntime>(
    runtime: &mut R,
) -> Result<(), R::Error> {
    clear_task_service_prices(runtime)?;
    runtime.reset_converged()?;
    runtime.reset_exhausted()
}

/// 按有限池路径的原顺序重置任务服务状态。 / Reset task-service state in finite-pool order.
pub fn reset_task_service_pool<R: TaskServiceResetRuntime>(
    runtime: &mut R,
) -> Result<(), R::Error> {
    runtime.reset_iteration()?;
    runtime.reset_converged()?;
    runtime.reset_exhausted()?;
    clear_task_service_prices(runtime)
}

/// 价格发布期间保留宿主数值协议的边界。 / Host numeric-protocol boundary during price publication.
pub trait TaskShadowRefreshRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 已发布价格快照。 / Published price snapshot.
    type Output;

    /// 发布任务价格。 / Publish task prices.
    fn publish_prices(&mut self) -> Result<(), Self::Error>;
    /// 发布完整对偶。 / Publish complete duals.
    fn publish_duals(&mut self) -> Result<(), Self::Error>;
    /// 发布证据。 / Publish evidence.
    fn publish_certificate(&mut self) -> Result<(), Self::Error>;
    /// 按宿主数值协议递增迭代。 / Increment iteration with the host numeric protocol.
    fn increment_iteration(&mut self) -> Result<(), Self::Error>;
    /// 按宿主比较协议检查迭代上限。 / Check the iteration limit with the host comparison protocol.
    fn iteration_at_limit(&mut self) -> Result<bool, Self::Error>;
    /// 标记收敛。 / Mark convergence.
    fn mark_converged(&mut self) -> Result<(), Self::Error>;
    /// 返回独立价格快照。 / Return an independent price snapshot.
    fn snapshot_prices(&mut self) -> Result<Self::Output, Self::Error>;
}

/// 按原有顺序发布刷新结果。 / Publish a refresh result in its established order.
pub fn publish_task_shadow_refresh<R: TaskShadowRefreshRuntime>(
    runtime: &mut R,
) -> Result<R::Output, R::Error> {
    runtime.publish_prices()?;
    runtime.publish_duals()?;
    runtime.publish_certificate()?;
    runtime.increment_iteration()?;
    if runtime.iteration_at_limit()? {
        runtime.mark_converged()?;
    }
    runtime.snapshot_prices()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct ResetHost {
        events: Vec<&'static str>,
        fail_at: Option<&'static str>,
    }

    impl ResetHost {
        fn record(&mut self, name: &'static str) -> Result<(), &'static str> {
            self.events.push(name);
            if self.fail_at == Some(name) {
                Err(name)
            } else {
                Ok(())
            }
        }
    }

    impl TaskServiceResetRuntime for ResetHost {
        type Error = &'static str;

        fn clear_prices(&mut self) -> Result<(), Self::Error> {
            self.record("prices")
        }
        fn clear_duals(&mut self) -> Result<(), Self::Error> {
            self.record("duals")
        }
        fn reset_iteration(&mut self) -> Result<(), Self::Error> {
            self.record("iteration")
        }
        fn reset_converged(&mut self) -> Result<(), Self::Error> {
            self.record("converged")
        }
        fn reset_exhausted(&mut self) -> Result<(), Self::Error> {
            self.record("exhausted")
        }
    }

    #[test]
    fn reset_paths_preserve_order_and_stop_on_failure() {
        let mut host = ResetHost::default();
        assert_eq!(reset_task_service_problem(&mut host), Ok(()));
        assert_eq!(
            host.events,
            ["prices", "duals", "iteration", "converged", "exhausted"]
        );
        host.events.clear();
        assert_eq!(reset_task_service_columns(&mut host), Ok(()));
        assert_eq!(host.events, ["prices", "duals", "converged", "exhausted"]);
        host.events.clear();
        assert_eq!(reset_task_service_pool(&mut host), Ok(()));
        assert_eq!(
            host.events,
            ["iteration", "converged", "exhausted", "prices", "duals"]
        );
        host.events.clear();
        host.fail_at = Some("duals");
        assert_eq!(reset_task_service_problem(&mut host), Err("duals"));
        assert_eq!(host.events, ["prices", "duals"]);
    }

    #[test]
    fn lifecycle_resets_only_the_intended_fields() {
        let mut state = TaskServiceState::<Vec<i32>, &str, usize>::new(0);
        state.replace_prices(vec![1]);
        state.replace_duals(vec![2]);
        state.replace_certificate(Some("model-a"));
        state.replace_iteration(3);
        state.set_converged(true);
        state.set_exhausted(true);
        assert_eq!(state.reset_columns(), (vec![1], vec![2]));
        assert_eq!(*state.iteration(), 3);
        assert_eq!(state.certificate(), Some(&"model-a"));
        assert!(!state.converged() && !state.exhausted());
        assert_eq!(state.invalidate_certificate(true), None);
        assert_eq!(state.invalidate_certificate(false), Some("model-a"));
        state.finish_pool(true);
        assert!(state.converged() && state.exhausted());
        state.finish_pool(false);
        assert!(state.exhausted());
        state.replace_certificate(Some("model-b"));
        state.reset_pool(0);
        assert_eq!(state.certificate(), Some(&"model-b"));
        assert_eq!(*state.iteration(), 0);
        assert!(!state.converged() && !state.exhausted());
        state.replace_iteration(4);
        state.reset_problem(0);
        assert_eq!(*state.iteration(), 0);
        assert_eq!(state.certificate(), Some(&"model-b"));
    }

    #[derive(Default)]
    struct Host {
        events: Vec<&'static str>,
        fail_comparison: bool,
    }

    impl TaskShadowRefreshRuntime for Host {
        type Error = &'static str;
        type Output = usize;

        fn publish_prices(&mut self) -> Result<(), Self::Error> {
            self.events.push("prices");
            Ok(())
        }
        fn publish_duals(&mut self) -> Result<(), Self::Error> {
            self.events.push("duals");
            Ok(())
        }
        fn publish_certificate(&mut self) -> Result<(), Self::Error> {
            self.events.push("certificate");
            Ok(())
        }
        fn increment_iteration(&mut self) -> Result<(), Self::Error> {
            self.events.push("iteration");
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
        fn snapshot_prices(&mut self) -> Result<Self::Output, Self::Error> {
            self.events.push("snapshot");
            Ok(1)
        }
    }

    #[test]
    fn publication_order_and_comparison_failure_are_preserved() {
        let mut host = Host::default();
        assert_eq!(publish_task_shadow_refresh(&mut host), Ok(1));
        assert_eq!(
            host.events,
            [
                "prices",
                "duals",
                "certificate",
                "iteration",
                "compare",
                "converged",
                "snapshot"
            ]
        );
        host.events.clear();
        host.fail_comparison = true;
        assert_eq!(publish_task_shadow_refresh(&mut host), Err("comparison"));
        assert_eq!(
            host.events,
            ["prices", "duals", "certificate", "iteration", "compare"]
        );
    }
}
