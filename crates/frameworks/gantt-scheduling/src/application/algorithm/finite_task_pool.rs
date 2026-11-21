//! 有限任务候选池的列生成生命周期。 / Finite task-pool column-generation lifecycle.

use std::collections::HashSet;

/// 一项有序的有限池候选。 / An ordered finite-pool candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiniteTaskCandidate<T> {
    /// 列唯一键。 / Unique column key.
    pub key: String,
    /// 调用方的列句柄或快照。 / Caller's column handle or snapshot.
    pub value: T,
}

/// 有限池运行时停止原因。 / Stop reason for a finite-pool run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiniteTaskPoolStop {
    /// 取消优先于同一检查点上的超时。 / Cancellation takes precedence over a simultaneous timeout.
    Cancelled,
    /// 整轮时间已用完。 / The whole-run time limit expired.
    Timeout,
}

/// 有限池定价所需的模型与宿主协议。 / Model and host protocols required for finite-pool pricing.
pub trait FiniteTaskCertificatePricingRuntime {
    /// 保持宿主原有错误。 / Preserve the host's original error.
    type Error;
    /// 候选系数或待解包的宿主结果。 / Candidate coefficients or their deferred host result.
    type Coefficients;
    /// 宿主保留的证书及其模型身份。 / Host-held certificate and model identity.
    type Certificate;
    /// 已认证的定价判断。 / Certified pricing decisions.
    type Decisions;

    /// 生成当前剩余候选的系数。 / Prepare coefficients for the current remaining candidates.
    fn coefficients(&mut self) -> Result<Self::Coefficients, Self::Error>;
    /// 读取当前定价证据。 / Read the current pricing evidence.
    fn certificate(&mut self) -> Result<Option<Self::Certificate>, Self::Error>;
    /// 按宿主身份协议核对证书所属模型。 / Check certificate provenance using host identity.
    fn certificate_matches(&mut self, certificate: &Self::Certificate)
    -> Result<bool, Self::Error>;
    /// 构造证据缺失错误。 / Construct the missing-evidence error.
    fn missing_certificate(&mut self) -> Self::Error;
    /// 使用同模型证据进行定价。 / Price using evidence from the current model.
    fn price_certified(
        &mut self,
        certificate: Self::Certificate,
        coefficients: Self::Coefficients,
    ) -> Result<Self::Decisions, Self::Error>;
}

/// 按原有错误顺序生成系数、校验证据并执行认证定价。
/// Prepare coefficients, check evidence and perform certified pricing in the established error order.
pub fn price_certified_finite_task_candidates<R: FiniteTaskCertificatePricingRuntime>(
    runtime: &mut R,
) -> Result<R::Decisions, R::Error> {
    let coefficients = runtime.coefficients()?;
    let Some(certificate) = runtime.certificate()? else {
        return Err(runtime.missing_certificate());
    };
    if !runtime.certificate_matches(&certificate)? {
        return Err(runtime.missing_certificate());
    }
    runtime.price_certified(certificate, coefficients)
}

/// 有限池模型发布和加列的宿主边界。 / Host boundary for finite-pool model publication and column addition.
pub trait FiniteTaskPoolModelRuntime {
    /// 保留宿主的错误和异常。 / Preserve host errors and exceptions.
    type Error;
    /// 保留宿主的延迟结果。 / Preserve deferred host results.
    type HostResult;
    /// 候选活跃列。 / Candidate active columns.
    type ActiveColumns;
    /// 宿主成功结果。 / Host success result.
    type Output;

    /// 按宿主身份比较当前模型和已发布模型。 / Compare current and published model identities.
    fn current_is_published(&mut self) -> Result<bool, Self::Error>;
    /// 用当前模型替换已发布模型。 / Replace the published model with the current model.
    fn replace_with_current(&mut self) -> Result<(), Self::Error>;
    /// 发布固定窗口。 / Publish the fixed windows.
    fn publish_windows(&mut self) -> Result<(), Self::Error>;
    /// 预览加列而不修改活跃状态。 / Preview an addition without mutating active columns.
    fn preview_columns(&mut self) -> Result<Self::HostResult, Self::Error>;
    /// 判断宿主操作是否失败。 / Check whether a host operation failed.
    fn result_failed(&mut self, result: &Self::HostResult) -> Result<bool, Self::Error>;
    /// 映射宿主失败，保持错误读取顺序。 / Map a host failure in its original read order.
    fn failure(&mut self, result: &Self::HostResult) -> Self::Error;
    /// 解包预览结果中的活跃列。 / Unpack active columns from the preview.
    fn preview_active(
        &mut self,
        result: &Self::HostResult,
    ) -> Result<Self::ActiveColumns, Self::Error>;
    /// 使用固定窗口构建候选模型。 / Build a candidate model using the fixed windows.
    fn build_candidate(
        &mut self,
        active: &Self::ActiveColumns,
    ) -> Result<Self::HostResult, Self::Error>;
    /// 解包并保存候选模型。 / Unpack and retain the candidate model.
    fn save_candidate(&mut self, result: &Self::HostResult) -> Result<(), Self::Error>;
    /// 提交加列状态。 / Commit the column addition.
    fn commit_columns(&mut self) -> Result<Self::HostResult, Self::Error>;
    /// 用候选模型替换已发布模型。 / Replace the published model with the candidate.
    fn replace_with_candidate(&mut self) -> Result<(), Self::Error>;
    /// 将此时的候选设为当前模型。 / Promote the then-current candidate to current model.
    fn promote_candidate(&mut self) -> Result<(), Self::Error>;
    /// 清空模型相关价格。 / Clear model-dependent prices.
    fn clear_prices(&mut self) -> Result<(), Self::Error>;
    /// 构造宿主成功结果。 / Construct the host success result.
    fn success(&mut self) -> Result<Self::Output, Self::Error>;
    /// 是否存在候选模型。 / Whether a candidate model exists.
    fn has_candidate(&mut self) -> Result<bool, Self::Error>;
    /// 关闭此时的候选模型。 / Close the then-current candidate model.
    fn close_candidate(&mut self) -> Result<(), Self::Error>;
    /// 清除候选模型引用。 / Clear the candidate-model reference.
    fn clear_candidate(&mut self) -> Result<(), Self::Error>;
    /// 是否存在当前模型。 / Whether a current model exists.
    fn has_current(&mut self) -> Result<bool, Self::Error>;
    /// 关闭此时的当前模型。 / Close the then-current model.
    fn close_current(&mut self) -> Result<(), Self::Error>;
}

/// 发布已刷新模型，再发布固定窗口。 / Publish the refreshed model before its fixed windows.
pub fn publish_finite_task_model<R: FiniteTaskPoolModelRuntime>(
    runtime: &mut R,
) -> Result<(), R::Error> {
    if !runtime.current_is_published()? {
        runtime.replace_with_current()?;
    }
    runtime.publish_windows()
}

/// 在不修改活跃列的前提下准备新模型。 / Prepare a new model without changing the active columns.
pub fn prepare_finite_task_add<R: FiniteTaskPoolModelRuntime>(
    runtime: &mut R,
) -> Result<R::Output, R::Error> {
    let preview = runtime.preview_columns()?;
    if runtime.result_failed(&preview)? {
        return Err(runtime.failure(&preview));
    }
    let active = runtime.preview_active(&preview)?;
    let built = runtime.build_candidate(&active)?;
    if runtime.result_failed(&built)? {
        return Err(runtime.failure(&built));
    }
    runtime.save_candidate(&built)?;
    runtime.success()
}

/// 提交列与模型，失败时先关闭候选再读取错误。
/// Commit columns and model, closing the candidate before reading a failure.
pub fn commit_finite_task_add<R: FiniteTaskPoolModelRuntime>(
    runtime: &mut R,
) -> Result<R::Output, R::Error> {
    let committed = runtime.commit_columns()?;
    if runtime.result_failed(&committed)? {
        runtime.close_candidate()?;
        runtime.clear_candidate()?;
        return Err(runtime.failure(&committed));
    }
    runtime.replace_with_candidate()?;
    runtime.promote_candidate()?;
    runtime.clear_candidate()?;
    runtime.clear_prices()?;
    runtime.success()
}

/// 释放尚未发布的候选及当前模型。 / Release unpublished candidate and current models.
pub fn discard_finite_task_models<R: FiniteTaskPoolModelRuntime>(
    runtime: &mut R,
) -> Result<(), R::Error> {
    if runtime.has_candidate()? {
        runtime.close_candidate()?;
        runtime.clear_candidate()?;
    }
    if runtime.has_current()? && !runtime.current_is_published()? {
        runtime.close_current()?;
    }
    Ok(())
}

/// 模型所有者、求解器及宿主控制的边界。 / Boundary to the model owner, solver and host controls.
pub trait FiniteTaskPoolRuntime<T> {
    /// 保持宿主原有错误。 / Preserve the host's original error.
    type Error;
    /// 宿主定价结果。 / Host pricing result.
    type Decisions;

    /// 查询取消状态。 / Read cancellation state.
    fn is_cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 查询整轮剩余时间。 / Read the whole-run remaining time.
    fn remaining_time(&mut self) -> Result<Option<f64>, Self::Error>;
    /// 映射停止原因。 / Map a stop reason.
    fn stopped(&mut self, reason: FiniteTaskPoolStop) -> Self::Error;
    /// 构建尚未发布的固定窗口主模型。 / Build the unpublished fixed-window master model.
    fn build_initial(&mut self) -> Result<(), Self::Error>;
    /// 判断当前迭代状态是否还有预算。 / Check the current iteration budget.
    fn has_iteration_budget(&mut self) -> Result<bool, Self::Error>;
    /// 对当前模型刷新认证 LP 价格。 / Refresh certified LP prices for the current model.
    fn refresh(&mut self, remaining_time: Option<f64>) -> Result<(), Self::Error>;
    /// 发布已成功刷新的模型和窗口。 / Publish the successfully refreshed model and windows.
    fn publish_current(&mut self) -> Result<(), Self::Error>;
    /// 对剩余候选定价。 / Price the remaining candidates.
    fn price(
        &mut self,
        remaining: &[FiniteTaskCandidate<T>],
    ) -> Result<Self::Decisions, Self::Error>;
    /// 读取某列的定价判断。 / Read one column's pricing decision.
    fn improves(&mut self, decisions: &Self::Decisions, key: &str) -> Result<bool, Self::Error>;
    /// 为一批改善列构建尚未发布的模型。 / Build an unpublished model for an improving batch.
    fn prepare_add(&mut self, batch: &[FiniteTaskCandidate<T>]) -> Result<(), Self::Error>;
    /// 原子提交已构建批次。 / Atomically commit the prepared batch.
    fn commit_add(&mut self, batch: &[FiniteTaskCandidate<T>]) -> Result<(), Self::Error>;
    /// 释放尚未发布的模型。 / Release any unpublished model.
    fn discard_unpublished(&mut self) -> Result<(), Self::Error>;
    /// 发布收敛状态及有限池耗尽状态。 / Publish convergence and finite-pool exhaustion.
    fn finish(&mut self, exhausted: bool) -> Result<(), Self::Error>;
}

fn checkpoint<T, R: FiniteTaskPoolRuntime<T>>(
    runtime: &mut R,
    discard_on_stop: bool,
) -> Result<Option<f64>, R::Error> {
    let (reason, remaining) = if runtime.is_cancelled()? {
        (Some(FiniteTaskPoolStop::Cancelled), None)
    } else {
        let remaining = runtime.remaining_time()?;
        (
            (remaining == Some(0.0)).then_some(FiniteTaskPoolStop::Timeout),
            remaining,
        )
    };
    if let Some(reason) = reason {
        if discard_on_stop {
            runtime.discard_unpublished()?;
        }
        return Err(runtime.stopped(reason));
    }
    Ok(remaining)
}

/// 在固定窗口和有限候选域上执行列生成。 / Run column generation over fixed windows and a finite candidate domain.
pub fn run_finite_task_pool<T: Clone, R: FiniteTaskPoolRuntime<T>>(
    runtime: &mut R,
    mut remaining: Vec<FiniteTaskCandidate<T>>,
) -> Result<Vec<T>, R::Error> {
    checkpoint(runtime, false)?;
    runtime.build_initial()?;
    checkpoint(runtime, true)?;

    let mut added = Vec::new();
    while runtime.has_iteration_budget()? {
        let time = checkpoint(runtime, true)?;
        if let Err(error) = runtime.refresh(time) {
            runtime.discard_unpublished()?;
            return Err(error);
        }
        runtime.publish_current()?;

        if remaining.is_empty() {
            runtime.finish(true)?;
            return Ok(added);
        }
        let decisions = runtime.price(&remaining)?;
        let mut batch = Vec::new();
        for column in &remaining {
            if runtime.improves(&decisions, &column.key)? {
                batch.push(column.clone());
            }
        }
        checkpoint(runtime, false)?;
        if batch.is_empty() {
            runtime.finish(true)?;
            return Ok(added);
        }

        runtime.prepare_add(&batch)?;
        checkpoint(runtime, true)?;
        runtime.commit_add(&batch)?;
        let batch_keys: HashSet<_> = batch.iter().map(|column| column.key.as_str()).collect();
        remaining.retain(|column| !batch_keys.contains(column.key.as_str()));
        added.extend(batch.into_iter().map(|column| column.value));
    }
    runtime.finish(false)?;
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct ModelHost {
        events: Vec<&'static str>,
        fail_preview: bool,
        fail_build: bool,
        fail_commit: bool,
        fail_close: bool,
        candidate: bool,
        current: bool,
        published: bool,
    }

    impl FiniteTaskPoolModelRuntime for ModelHost {
        type Error = &'static str;
        type HostResult = (&'static str, bool);
        type ActiveColumns = usize;
        type Output = usize;

        fn current_is_published(&mut self) -> Result<bool, Self::Error> {
            self.events.push("identity");
            Ok(self.published)
        }
        fn replace_with_current(&mut self) -> Result<(), Self::Error> {
            self.events.push("replace-current");
            Ok(())
        }
        fn publish_windows(&mut self) -> Result<(), Self::Error> {
            self.events.push("windows");
            Ok(())
        }
        fn preview_columns(&mut self) -> Result<Self::HostResult, Self::Error> {
            self.events.push("preview");
            Ok(("preview-failure", self.fail_preview))
        }
        fn result_failed(&mut self, result: &Self::HostResult) -> Result<bool, Self::Error> {
            self.events.push("check");
            Ok(result.1)
        }
        fn failure(&mut self, result: &Self::HostResult) -> Self::Error {
            self.events.push("failure");
            result.0
        }
        fn preview_active(&mut self, _: &Self::HostResult) -> Result<usize, Self::Error> {
            self.events.push("unpack-preview");
            Ok(1)
        }
        fn build_candidate(&mut self, active: &usize) -> Result<Self::HostResult, Self::Error> {
            assert_eq!(*active, 1);
            self.events.push("build");
            Ok(("build-failure", self.fail_build))
        }
        fn save_candidate(&mut self, _: &Self::HostResult) -> Result<(), Self::Error> {
            self.events.push("save");
            self.candidate = true;
            Ok(())
        }
        fn commit_columns(&mut self) -> Result<Self::HostResult, Self::Error> {
            self.events.push("commit");
            Ok(("commit-failure", self.fail_commit))
        }
        fn replace_with_candidate(&mut self) -> Result<(), Self::Error> {
            self.events.push("replace-candidate");
            Ok(())
        }
        fn promote_candidate(&mut self) -> Result<(), Self::Error> {
            self.events.push("promote");
            Ok(())
        }
        fn clear_prices(&mut self) -> Result<(), Self::Error> {
            self.events.push("clear-prices");
            Ok(())
        }
        fn success(&mut self) -> Result<usize, Self::Error> {
            self.events.push("success");
            Ok(2)
        }
        fn has_candidate(&mut self) -> Result<bool, Self::Error> {
            self.events.push("has-candidate");
            Ok(self.candidate)
        }
        fn close_candidate(&mut self) -> Result<(), Self::Error> {
            self.events.push("close-candidate");
            if self.fail_close {
                Err("close-failure")
            } else {
                Ok(())
            }
        }
        fn clear_candidate(&mut self) -> Result<(), Self::Error> {
            self.events.push("clear-candidate");
            self.candidate = false;
            Ok(())
        }
        fn has_current(&mut self) -> Result<bool, Self::Error> {
            self.events.push("has-current");
            Ok(self.current)
        }
        fn close_current(&mut self) -> Result<(), Self::Error> {
            self.events.push("close-current");
            Ok(())
        }
    }

    #[test]
    fn model_publication_and_addition_preserve_lifecycle_order() {
        let mut host = ModelHost::default();
        assert_eq!(publish_finite_task_model(&mut host), Ok(()));
        assert_eq!(host.events, ["identity", "replace-current", "windows"]);
        host.events.clear();
        assert_eq!(prepare_finite_task_add(&mut host), Ok(2));
        assert_eq!(
            host.events,
            [
                "preview",
                "check",
                "unpack-preview",
                "build",
                "check",
                "save",
                "success"
            ]
        );
        host.events.clear();
        assert_eq!(commit_finite_task_add(&mut host), Ok(2));
        assert_eq!(
            host.events,
            [
                "commit",
                "check",
                "replace-candidate",
                "promote",
                "clear-candidate",
                "clear-prices",
                "success"
            ]
        );
        assert!(!host.candidate);
    }

    #[test]
    fn model_addition_failure_keeps_error_and_close_precedence() {
        let mut host = ModelHost {
            fail_preview: true,
            ..ModelHost::default()
        };
        assert_eq!(prepare_finite_task_add(&mut host), Err("preview-failure"));
        assert_eq!(host.events, ["preview", "check", "failure"]);
        let mut host = ModelHost {
            fail_build: true,
            ..ModelHost::default()
        };
        assert_eq!(prepare_finite_task_add(&mut host), Err("build-failure"));
        assert_eq!(
            host.events,
            [
                "preview",
                "check",
                "unpack-preview",
                "build",
                "check",
                "failure"
            ]
        );
        let mut host = ModelHost {
            fail_commit: true,
            candidate: true,
            ..ModelHost::default()
        };
        assert_eq!(commit_finite_task_add(&mut host), Err("commit-failure"));
        assert_eq!(
            host.events,
            [
                "commit",
                "check",
                "close-candidate",
                "clear-candidate",
                "failure"
            ]
        );
        let mut host = ModelHost {
            fail_commit: true,
            fail_close: true,
            candidate: true,
            ..ModelHost::default()
        };
        assert_eq!(commit_finite_task_add(&mut host), Err("close-failure"));
        assert_eq!(host.events, ["commit", "check", "close-candidate"]);
        assert!(host.candidate);
    }

    #[test]
    fn discard_closes_only_unpublished_models() {
        for published in [false, true] {
            let mut host = ModelHost {
                candidate: true,
                current: true,
                published,
                ..ModelHost::default()
            };
            assert_eq!(discard_finite_task_models(&mut host), Ok(()));
            let mut expected = vec![
                "has-candidate",
                "close-candidate",
                "clear-candidate",
                "has-current",
                "identity",
            ];
            if !published {
                expected.push("close-current");
            }
            assert_eq!(host.events, expected);
        }
    }

    #[derive(Default)]
    struct PricingHost {
        events: Vec<&'static str>,
        fail_coefficients: bool,
        has_certificate: bool,
        matches_model: bool,
    }

    impl FiniteTaskCertificatePricingRuntime for PricingHost {
        type Error = &'static str;
        type Coefficients = usize;
        type Certificate = usize;
        type Decisions = usize;

        fn coefficients(&mut self) -> Result<usize, Self::Error> {
            self.events.push("coefficients");
            if self.fail_coefficients {
                Err("coefficients")
            } else {
                Ok(3)
            }
        }

        fn certificate(&mut self) -> Result<Option<usize>, Self::Error> {
            self.events.push("certificate");
            Ok(self.has_certificate.then_some(4))
        }

        fn certificate_matches(&mut self, _: &usize) -> Result<bool, Self::Error> {
            self.events.push("matches");
            Ok(self.matches_model)
        }

        fn missing_certificate(&mut self) -> Self::Error {
            self.events.push("missing");
            "missing"
        }

        fn price_certified(
            &mut self,
            certificate: usize,
            coefficients: usize,
        ) -> Result<usize, Self::Error> {
            self.events.push("price");
            Ok(certificate + coefficients)
        }
    }

    #[test]
    fn certified_pricing_preserves_precedence_and_model_identity() {
        let mut host = PricingHost {
            fail_coefficients: true,
            ..PricingHost::default()
        };
        assert_eq!(
            price_certified_finite_task_candidates(&mut host),
            Err("coefficients")
        );
        assert_eq!(host.events, ["coefficients"]);

        let mut host = PricingHost::default();
        assert_eq!(
            price_certified_finite_task_candidates(&mut host),
            Err("missing")
        );
        assert_eq!(host.events, ["coefficients", "certificate", "missing"]);

        let mut host = PricingHost {
            has_certificate: true,
            ..PricingHost::default()
        };
        assert_eq!(
            price_certified_finite_task_candidates(&mut host),
            Err("missing")
        );
        assert_eq!(
            host.events,
            ["coefficients", "certificate", "matches", "missing"]
        );

        let mut host = PricingHost {
            has_certificate: true,
            matches_model: true,
            ..PricingHost::default()
        };
        assert_eq!(price_certified_finite_task_candidates(&mut host), Ok(7));
        assert_eq!(
            host.events,
            ["coefficients", "certificate", "matches", "price"]
        );
    }

    #[derive(Default)]
    struct Host {
        events: Vec<String>,
        batches: VecDeque<HashSet<String>>,
        iteration: usize,
        limit: usize,
        checks: usize,
        cancel_at: Option<usize>,
        exhausted: bool,
    }

    impl FiniteTaskPoolRuntime<usize> for Host {
        type Error = &'static str;
        type Decisions = HashSet<String>;

        fn is_cancelled(&mut self) -> Result<bool, Self::Error> {
            self.checks += 1;
            Ok(self.cancel_at == Some(self.checks))
        }

        fn remaining_time(&mut self) -> Result<Option<f64>, Self::Error> {
            Ok(None)
        }

        fn stopped(&mut self, reason: FiniteTaskPoolStop) -> Self::Error {
            self.events.push("stop".into());
            match reason {
                FiniteTaskPoolStop::Cancelled => "cancelled",
                FiniteTaskPoolStop::Timeout => "timeout",
            }
        }

        fn build_initial(&mut self) -> Result<(), Self::Error> {
            self.events.push("build".into());
            Ok(())
        }

        fn has_iteration_budget(&mut self) -> Result<bool, Self::Error> {
            Ok(self.iteration < self.limit)
        }

        fn refresh(&mut self, _: Option<f64>) -> Result<(), Self::Error> {
            self.events.push("refresh".into());
            self.iteration += 1;
            Ok(())
        }

        fn publish_current(&mut self) -> Result<(), Self::Error> {
            self.events.push("publish".into());
            Ok(())
        }

        fn price(
            &mut self,
            remaining: &[FiniteTaskCandidate<usize>],
        ) -> Result<Self::Decisions, Self::Error> {
            self.events.push(format!(
                "price:{}",
                remaining
                    .iter()
                    .map(|c| c.key.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            ));
            Ok(self.batches.pop_front().unwrap_or_default())
        }

        fn improves(
            &mut self,
            decisions: &Self::Decisions,
            key: &str,
        ) -> Result<bool, Self::Error> {
            Ok(decisions.contains(key))
        }

        fn prepare_add(&mut self, batch: &[FiniteTaskCandidate<usize>]) -> Result<(), Self::Error> {
            self.events.push(format!(
                "prepare:{}",
                batch
                    .iter()
                    .map(|c| c.key.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            ));
            Ok(())
        }

        fn commit_add(&mut self, _: &[FiniteTaskCandidate<usize>]) -> Result<(), Self::Error> {
            self.events.push("commit".into());
            Ok(())
        }

        fn discard_unpublished(&mut self) -> Result<(), Self::Error> {
            self.events.push("discard".into());
            Ok(())
        }

        fn finish(&mut self, exhausted: bool) -> Result<(), Self::Error> {
            self.events.push("finish".into());
            self.exhausted = exhausted;
            Ok(())
        }
    }

    fn candidates() -> Vec<FiniteTaskCandidate<usize>> {
        ["a", "b", "c"]
            .into_iter()
            .enumerate()
            .map(|(value, key)| FiniteTaskCandidate {
                key: key.into(),
                value,
            })
            .collect()
    }

    #[test]
    fn prices_only_remaining_columns_and_preserves_order() {
        let mut host = Host {
            limit: 3,
            batches: VecDeque::from([
                HashSet::from(["b".into()]),
                HashSet::from(["a".into(), "c".into()]),
            ]),
            ..Host::default()
        };
        let added = run_finite_task_pool(&mut host, candidates()).unwrap();
        assert_eq!(added, [1, 0, 2]);
        assert!(host.exhausted);
        assert_eq!(
            host.events,
            [
                "build",
                "refresh",
                "publish",
                "price:a,b,c",
                "prepare:b",
                "commit",
                "refresh",
                "publish",
                "price:a,c",
                "prepare:a,c",
                "commit",
                "refresh",
                "publish",
                "finish"
            ]
        );
    }

    #[test]
    fn iteration_limit_does_not_claim_exhaustion() {
        let mut host = Host {
            limit: 1,
            batches: VecDeque::from([HashSet::from(["a".into()])]),
            ..Host::default()
        };
        assert_eq!(run_finite_task_pool(&mut host, candidates()).unwrap(), [0]);
        assert!(!host.exhausted);
        assert_eq!(host.events.last().unwrap(), "finish");
    }

    #[test]
    fn cancellation_after_build_discards_unpublished_model() {
        let mut host = Host {
            limit: 2,
            cancel_at: Some(2),
            ..Host::default()
        };
        assert_eq!(
            run_finite_task_pool(&mut host, candidates()),
            Err("cancelled")
        );
        assert_eq!(host.events, ["build", "discard", "stop"]);
    }

    #[test]
    fn cancellation_after_prepare_discards_candidate_without_commit() {
        let mut host = Host {
            limit: 2,
            cancel_at: Some(5),
            batches: VecDeque::from([HashSet::from(["a".into()])]),
            ..Host::default()
        };
        assert_eq!(
            run_finite_task_pool(&mut host, candidates()),
            Err("cancelled")
        );
        assert_eq!(
            host.events,
            [
                "build",
                "refresh",
                "publish",
                "price:a,b,c",
                "prepare:a",
                "discard",
                "stop"
            ]
        );
    }
}
