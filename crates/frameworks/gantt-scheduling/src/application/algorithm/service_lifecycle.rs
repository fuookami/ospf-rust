//! 甘特任务和束服务的模型生命周期。 / Model lifecycle for Gantt task and bunch services.

/// 使用生命周期的服务。 / Service using the lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GanttServiceKind {
    /// 任务服务。 / Task service.
    Task,
    /// 束服务。 / Bunch service.
    Bunch,
}

/// 服务模型的目标。 / Objective of the service model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GanttServiceObjective {
    /// 最小化任务完工时间和列成本。 / Minimize task makespan and column cost.
    TaskMakespanCost,
    /// 最小化束列成本。 / Minimize bunch-column cost.
    BunchColumnCost,
}

impl GanttServiceKind {
    fn objective(self) -> GanttServiceObjective {
        match self {
            Self::Task => GanttServiceObjective::TaskMakespanCost,
            Self::Bunch => GanttServiceObjective::BunchColumnCost,
        }
    }
}

/// 列状态更新类型。 / Column-state update kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GanttColumnChange {
    /// 增加列。 / Add columns.
    Add,
    /// 移除列。 / Remove columns.
    Remove,
}

/// 宿主对象、结果和模型的协议边界。 / Host-object, result and model protocol boundary.
pub trait GanttServiceLifecycleRuntime {
    /// 宿主异常。 / Host exception.
    type Error;
    /// 保持身份的宿主结果或模型。 / Identity-preserving host result or model.
    type Value;
    /// 已解包的候选列。 / Unpacked candidate columns.
    type Columns;
    /// 已解析的模型发布入口。 / Resolved model-publication entry.
    type Publication;

    /// 输入批次是否为空。 / Whether the input batch is empty.
    fn batch_is_empty(&mut self) -> Result<bool, Self::Error>;
    /// 读取取消作用域。 / Observe the cancellation scope.
    fn cancelled(&mut self) -> Result<bool, Self::Error>;
    /// 生成取消结果。 / Create the cancellation result.
    fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error>;
    /// 生成成功结果。 / Create the success result.
    fn success(&mut self) -> Result<Self::Value, Self::Error>;
    /// 校验注册问题。 / Validate the registration problem.
    fn validate_problem(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取当前模型。 / Require the current model.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 捕获待更新模型、问题和列状态。 / Capture the model, problem and column state to be updated.
    fn capture_column_source(&mut self) -> Result<Option<Self::Value>, Self::Error>;
    /// 检查来源身份和列版本。 / Check source identities and column revision.
    fn column_source_matches(&mut self, after_commit: bool) -> Result<bool, Self::Error>;
    /// 返回列来源已改变的错误。 / Return a changed-column-source failure.
    fn column_source_changed(&mut self, after_commit: bool) -> Result<Self::Value, Self::Error>;
    /// 校验增列批次。 / Validate an addition batch.
    fn validate_columns(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取当前问题。 / Require the current problem.
    fn require_problem(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取模型替换入口。 / Require the model-replacement entry.
    fn require_replacement(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查宿主结果。 / Check a host result.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 按宿主协议原样返回结果。 / Return the original host result.
    fn original_result(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 将绑定错误映射到服务错误。 / Map a binding failure to a service failure.
    fn mapped_failure(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 预览增列。 / Preview an addition.
    fn preview_add(&mut self) -> Result<Self::Value, Self::Error>;
    /// 解包增列预览。 / Unpack the addition preview.
    fn unpack_add(&mut self, result: &Self::Value) -> Result<Self::Columns, Self::Error>;
    /// 预览并解包删列。 / Preview and unpack a removal.
    fn preview_remove(&mut self) -> Result<Self::Columns, Self::Error>;
    /// 按宿主长度协议读取候选列数。 / Read the candidate count through the host length protocol.
    fn candidate_count(&mut self, columns: &Self::Columns) -> Result<usize, Self::Error>;
    /// 按宿主长度协议读取当前列数。 / Read the active count through the host length protocol.
    fn active_count(&mut self) -> Result<usize, Self::Error>;
    /// 构建新模型。 / Build a new model.
    fn build_model(
        &mut self,
        objective: GanttServiceObjective,
        problem: Option<&Self::Value>,
        columns: Option<&Self::Columns>,
    ) -> Result<Self::Value, Self::Error>;
    /// 解包候选模型。 / Unpack a candidate model.
    fn unwrap_model(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 关闭候选模型。 / Close the candidate model.
    fn close_model(&mut self, model: &Self::Value) -> Result<(), Self::Error>;
    /// 检查构建策略是否仍与求解器配置一致。 / Check whether the build policy still matches the solver configuration.
    fn solver_policy_matches(&mut self) -> Result<bool, Self::Error>;
    /// 返回策略已改变的结构化错误。 / Return a structured solver-policy change failure.
    fn solver_policy_changed(&mut self) -> Result<Self::Value, Self::Error>;
    /// 提交列状态。 / Commit the column state.
    fn commit_columns(
        &mut self,
        change: GanttColumnChange,
        columns: &Self::Columns,
    ) -> Result<Self::Value, Self::Error>;
    /// 解析模型发布入口。 / Resolve the model-publication entry.
    fn prepare_publication(
        &mut self,
        replacement: &Self::Value,
    ) -> Result<Self::Publication, Self::Error>;
    /// 发布候选模型。 / Publish the candidate model.
    fn publish_model(
        &mut self,
        model: &Self::Value,
        publication: &Self::Publication,
    ) -> Result<(), Self::Error>;
    /// 失效不属于候选模型的任务定价证据。 / Invalidate task-pricing evidence not owned by the candidate.
    fn invalidate_task_certificate(&mut self, model: &Self::Value) -> Result<(), Self::Error>;
    /// 核对候选模型仍由服务持有。 / Check that the service still holds the candidate model.
    fn published_model_matches(&mut self, model: &Self::Value) -> Result<bool, Self::Error>;
    /// 返回发布期间模型被替换的错误。 / Return a model-replaced-during-publication failure.
    fn publication_changed(&mut self) -> Result<Self::Value, Self::Error>;
    /// 返回发布后策略改变的错误。 / Return a policy-changed-after-publication failure.
    fn published_solver_policy_changed(&mut self) -> Result<Self::Value, Self::Error>;
    /// 发布注册问题。 / Publish the registered problem.
    fn publish_problem(&mut self) -> Result<(), Self::Error>;
    /// 新建列状态。 / Replace the column state.
    fn reset_column_state(&mut self) -> Result<(), Self::Error>;
    /// 重置任务问题状态。 / Reset task-problem state.
    fn reset_task_problem(&mut self) -> Result<(), Self::Error>;
    /// 清空束价格。 / Clear bunch prices.
    fn clear_bunch_prices(&mut self) -> Result<(), Self::Error>;
    /// 重置束迭代次数。 / Reset bunch iteration.
    fn reset_bunch_iteration(&mut self) -> Result<(), Self::Error>;
    /// 重置束收敛状态。 / Reset bunch convergence.
    fn reset_bunch_convergence(&mut self) -> Result<(), Self::Error>;
    /// 重置任务列状态。 / Reset task column-dependent state.
    fn reset_task_columns(&mut self) -> Result<(), Self::Error>;
    /// 放弃尚未发布的候选并补偿列提交。 / Abort an unpublished candidate and compensate column commits.
    fn abort_publication(&mut self, candidate: &Self::Value) -> Result<(), Self::Error>;
    /// 回滚已发布的事务状态并关闭候选。 / Roll back published transaction state and close the candidate.
    fn rollback_publication(
        &mut self,
        candidate: &Self::Value,
        publication: &Self::Publication,
    ) -> Result<(), Self::Error>;
    /// 关闭事务发布前的旧模型。 / Close the previous model after a successful publication transaction.
    fn close_previous_model(&mut self, publication: &Self::Publication) -> Result<(), Self::Error>;
}

fn reject_changed_solver_policy<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
) -> Result<Option<R::Value>, R::Error> {
    match runtime.solver_policy_matches() {
        Ok(true) => Ok(None),
        Ok(false) => runtime.solver_policy_changed().map(Some),
        Err(error) => Err(error),
    }
}

fn reject_changed_column_source<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
    after_commit: bool,
) -> Result<Option<R::Value>, R::Error> {
    match runtime.column_source_matches(after_commit) {
        Ok(true) => Ok(None),
        Ok(false) => runtime.column_source_changed(after_commit).map(Some),
        Err(error) => Err(error),
    }
}

fn reject_replaced_model<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
    candidate: &R::Value,
) -> Result<Option<R::Value>, R::Error> {
    if runtime.published_model_matches(candidate)? {
        Ok(None)
    } else {
        runtime.publication_changed().map(Some)
    }
}

fn finish_published_model<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
    candidate: &R::Value,
) -> Result<R::Value, R::Error> {
    if let Some(failure) = reject_replaced_model(runtime, candidate)? {
        return Ok(failure);
    }
    if !runtime.solver_policy_matches()? {
        return runtime.published_solver_policy_changed();
    }
    runtime.success()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PublicationAbort {
    ModelChanged,
    SolverPolicyChanged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GanttServicePublicationMode {
    Register,
    Columns,
}

fn apply_publication_state<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
    kind: GanttServiceKind,
    mode: GanttServicePublicationMode,
    candidate: &R::Value,
) -> Result<Option<PublicationAbort>, R::Error> {
    match mode {
        GanttServicePublicationMode::Register => {
            runtime.publish_problem()?;
            if !runtime.published_model_matches(candidate)? {
                return Ok(Some(PublicationAbort::ModelChanged));
            }
            runtime.reset_column_state()?;
            if !runtime.published_model_matches(candidate)? {
                return Ok(Some(PublicationAbort::ModelChanged));
            }
            match kind {
                GanttServiceKind::Task => runtime.reset_task_problem()?,
                GanttServiceKind::Bunch => {
                    runtime.clear_bunch_prices()?;
                    runtime.reset_bunch_iteration()?;
                    runtime.reset_bunch_convergence()?;
                }
            }
        }
        GanttServicePublicationMode::Columns => {
            if kind == GanttServiceKind::Task {
                runtime.reset_task_columns()?;
            }
        }
    }
    if !runtime.published_model_matches(candidate)? {
        return Ok(Some(PublicationAbort::ModelChanged));
    }
    if kind == GanttServiceKind::Task {
        runtime.invalidate_task_certificate(candidate)?;
    }
    if !runtime.solver_policy_matches()? {
        return Ok(Some(PublicationAbort::SolverPolicyChanged));
    }
    Ok(None)
}

fn finish_publication_transaction<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
    kind: GanttServiceKind,
    mode: GanttServicePublicationMode,
    candidate: &R::Value,
    publication: &R::Publication,
) -> Result<R::Value, R::Error> {
    match apply_publication_state(runtime, kind, mode, candidate) {
        Ok(None) => {}
        Ok(Some(PublicationAbort::ModelChanged)) => {
            let _ = runtime.rollback_publication(candidate, publication);
            return runtime.publication_changed();
        }
        Ok(Some(PublicationAbort::SolverPolicyChanged)) => {
            // 候选模型及其状态更新已经发布，只关闭旧模型并报告已发布状态。
            // The candidate model and its state updates are already published;
            // close the previous model and report the committed state.
            let _ = runtime.close_previous_model(publication);
            return runtime.published_solver_policy_changed();
        }
        Err(error) => {
            let _ = runtime.rollback_publication(candidate, publication);
            return Err(error);
        }
    }
    if !runtime.published_model_matches(candidate)? {
        let _ = runtime.rollback_publication(candidate, publication);
        return runtime.publication_changed();
    }
    if !runtime.solver_policy_matches()? {
        let _ = runtime.close_previous_model(publication);
        return runtime.published_solver_policy_changed();
    }
    runtime.close_previous_model(publication)?;
    finish_published_model(runtime, candidate)
}

/// 按既有取消、错误和发布顺序注册服务模型。
/// Register the service model with the established cancellation, failure and publication order.
pub fn register_gantt_service<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
    kind: GanttServiceKind,
) -> Result<R::Value, R::Error> {
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let validation = runtime.validate_problem()?;
    if runtime.failed(&validation)? {
        return runtime.original_result(&validation);
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let replacement = runtime.require_replacement()?;
    if runtime.failed(&replacement)? {
        return runtime.mapped_failure(&replacement);
    }
    let built = runtime.build_model(kind.objective(), None, None)?;
    if runtime.failed(&built)? {
        return runtime.mapped_failure(&built);
    }
    let candidate = runtime.unwrap_model(&built)?;
    if runtime.cancelled()? {
        let _ = runtime.abort_publication(&candidate);
        return runtime.cancelled_result();
    }
    match reject_changed_solver_policy(runtime) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    let publication = match runtime.prepare_publication(&replacement) {
        Ok(publication) => publication,
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    };
    if let Err(error) = runtime.publish_model(&candidate, &publication) {
        let _ = runtime.rollback_publication(&candidate, &publication);
        return Err(error);
    }
    finish_publication_transaction(
        runtime,
        kind,
        GanttServicePublicationMode::Register,
        &candidate,
        &publication,
    )
}

/// 在完整建模后提交并发布增列结果。 / Commit and publish additions after the model is built.
pub fn add_gantt_columns<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
    kind: GanttServiceKind,
) -> Result<R::Value, R::Error> {
    if runtime.batch_is_empty()? {
        return runtime.success();
    }
    let model = runtime.require_model()?;
    if runtime.failed(&model)? {
        return runtime.original_result(&model);
    }
    if let Some(failure) = runtime.capture_column_source()? {
        return Ok(failure);
    }
    let validation = runtime.validate_columns()?;
    if runtime.failed(&validation)? {
        return runtime.original_result(&validation);
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    let problem = runtime.require_problem()?;
    if runtime.failed(&problem)? {
        return runtime.original_result(&problem);
    }
    let replacement = runtime.require_replacement()?;
    if runtime.failed(&replacement)? {
        return runtime.mapped_failure(&replacement);
    }
    match reject_changed_column_source(runtime, false) {
        Ok(None) => {}
        Ok(Some(failure)) => return Ok(failure),
        Err(error) => return Err(error),
    }
    let preview = runtime.preview_add()?;
    if runtime.failed(&preview)? {
        return runtime.mapped_failure(&preview);
    }
    let columns = runtime.unpack_add(&preview)?;
    let built = runtime.build_model(kind.objective(), Some(&problem), Some(&columns))?;
    if runtime.failed(&built)? {
        return runtime.mapped_failure(&built);
    }
    let candidate = runtime.unwrap_model(&built)?;
    if runtime.cancelled()? {
        let _ = runtime.abort_publication(&candidate);
        return runtime.cancelled_result();
    }
    match reject_changed_solver_policy(runtime) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    match reject_changed_column_source(runtime, false) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    let committed = match runtime.commit_columns(GanttColumnChange::Add, &columns) {
        Ok(committed) => committed,
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    };
    if runtime.failed(&committed)? {
        let _ = runtime.abort_publication(&candidate);
        return runtime.mapped_failure(&committed);
    }
    match reject_changed_column_source(runtime, true) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    let publication = match runtime.prepare_publication(&replacement) {
        Ok(publication) => publication,
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    };
    match reject_changed_column_source(runtime, true) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    if let Err(error) = runtime.publish_model(&candidate, &publication) {
        let _ = runtime.rollback_publication(&candidate, &publication);
        return Err(error);
    }
    finish_publication_transaction(
        runtime,
        kind,
        GanttServicePublicationMode::Columns,
        &candidate,
        &publication,
    )
}

/// 在完整建模后提交并发布删列结果。 / Commit and publish removals after the model is built.
pub fn remove_gantt_columns<R: GanttServiceLifecycleRuntime>(
    runtime: &mut R,
    kind: GanttServiceKind,
) -> Result<R::Value, R::Error> {
    if runtime.batch_is_empty()? {
        return runtime.success();
    }
    let model = runtime.require_model()?;
    if runtime.failed(&model)? {
        return runtime.original_result(&model);
    }
    if let Some(failure) = runtime.capture_column_source()? {
        return Ok(failure);
    }
    let problem = runtime.require_problem()?;
    if runtime.failed(&problem)? {
        return runtime.original_result(&problem);
    }
    if runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    if kind == GanttServiceKind::Task && runtime.cancelled()? {
        return runtime.cancelled_result();
    }
    match reject_changed_column_source(runtime, false) {
        Ok(None) => {}
        Ok(Some(failure)) => return Ok(failure),
        Err(error) => return Err(error),
    }
    let columns = runtime.preview_remove()?;
    let candidate_count = runtime.candidate_count(&columns)?;
    if candidate_count == runtime.active_count()? {
        match reject_changed_column_source(runtime, false) {
            Ok(None) => {}
            Ok(Some(failure)) => return Ok(failure),
            Err(error) => return Err(error),
        }
        return runtime.success();
    }
    let replacement = runtime.require_replacement()?;
    if runtime.failed(&replacement)? {
        return runtime.mapped_failure(&replacement);
    }
    let built = runtime.build_model(kind.objective(), Some(&problem), Some(&columns))?;
    if runtime.failed(&built)? {
        return runtime.mapped_failure(&built);
    }
    let candidate = runtime.unwrap_model(&built)?;
    if runtime.cancelled()? {
        let _ = runtime.abort_publication(&candidate);
        return runtime.cancelled_result();
    }
    match reject_changed_solver_policy(runtime) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    match reject_changed_column_source(runtime, false) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    let committed = match runtime.commit_columns(GanttColumnChange::Remove, &columns) {
        Ok(committed) => committed,
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    };
    if runtime.failed(&committed)? {
        let _ = runtime.abort_publication(&candidate);
        return runtime.mapped_failure(&committed);
    }
    match reject_changed_column_source(runtime, true) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    let publication = match runtime.prepare_publication(&replacement) {
        Ok(publication) => publication,
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    };
    match reject_changed_column_source(runtime, true) {
        Ok(None) => {}
        Ok(Some(failure)) => {
            let _ = runtime.abort_publication(&candidate);
            return Ok(failure);
        }
        Err(error) => {
            let _ = runtime.abort_publication(&candidate);
            return Err(error);
        }
    }
    if let Err(error) = runtime.publish_model(&candidate, &publication) {
        let _ = runtime.rollback_publication(&candidate, &publication);
        return Err(error);
    }
    finish_publication_transaction(
        runtime,
        kind,
        GanttServicePublicationMode::Columns,
        &candidate,
        &publication,
    )
}

/// 服务终止入口的宿主协议。 / Host protocols for the service finalization entry.
pub trait GanttServiceFinalizeRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主结果。 / Host result.
    type Value;

    /// 获取当前模型。 / Require the current model.
    fn require_model(&mut self) -> Result<Self::Value, Self::Error>;
    /// 检查宿主结果是否失败。 / Check whether a host result failed.
    fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error>;
    /// 发布收敛状态。 / Publish the converged state.
    fn mark_converged(&mut self) -> Result<(), Self::Error>;
    /// 构造成功结果。 / Construct the success result.
    fn success(&mut self) -> Result<Self::Value, Self::Error>;
}

/// 在模型存在时发布终止状态，并保留原失败结果身份。
/// Publish finalization state when a model exists and preserve the original failure identity.
pub fn finalize_gantt_service<R: GanttServiceFinalizeRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    let model = runtime.require_model()?;
    if runtime.failed(&model)? {
        return Ok(model);
    }
    runtime.mark_converged()?;
    runtime.success()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        events: Vec<&'static str>,
        objectives: Vec<GanttServiceObjective>,
        failure: Option<&'static str>,
        cancel_at: Option<usize>,
        checks: usize,
        unchanged: bool,
        close_fails: bool,
        policy_changed: bool,
        policy_check_fails: bool,
        replace_on_publish: bool,
        change_policy_on_publish: bool,
        change_policy_on_close_previous: bool,
        operation_failure: Option<&'static str>,
        source_mismatch_at: Option<usize>,
        source_checks: usize,
    }

    impl GanttServiceLifecycleRuntime for Host {
        type Error = &'static str;
        type Value = &'static str;
        type Columns = ();
        type Publication = &'static str;

        fn batch_is_empty(&mut self) -> Result<bool, Self::Error> {
            self.events.push("batch");
            Ok(false)
        }
        fn cancelled(&mut self) -> Result<bool, Self::Error> {
            self.events.push("cancel-check");
            self.checks += 1;
            Ok(self.cancel_at == Some(self.checks))
        }
        fn cancelled_result(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("cancelled");
            Ok("cancelled")
        }
        fn success(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("success");
            Ok("success")
        }
        fn validate_problem(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("validate-problem");
            Ok("validation")
        }
        fn require_model(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("require-model");
            Ok("model")
        }
        fn capture_column_source(&mut self) -> Result<Option<Self::Value>, Self::Error> {
            Ok(None)
        }
        fn column_source_matches(&mut self, _: bool) -> Result<bool, Self::Error> {
            self.source_checks += 1;
            Ok(self.source_mismatch_at != Some(self.source_checks))
        }
        fn column_source_changed(&mut self, _: bool) -> Result<Self::Value, Self::Error> {
            self.events.push("source-changed");
            Ok("source-changed")
        }
        fn validate_columns(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("validate-columns");
            Ok("validation")
        }
        fn require_problem(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("require-problem");
            Ok("problem")
        }
        fn require_replacement(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("require-replacement");
            Ok("replacement")
        }
        fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error> {
            Ok(self.failure == Some(*result))
        }
        fn original_result(&mut self, result: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("original-failure");
            Ok(result)
        }
        fn mapped_failure(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("mapped-failure");
            Ok("mapped-failure")
        }
        fn preview_add(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("preview-add");
            Ok("preview")
        }
        fn unpack_add(&mut self, _: &Self::Value) -> Result<Self::Columns, Self::Error> {
            self.events.push("unpack-add");
            Ok(())
        }
        fn preview_remove(&mut self) -> Result<Self::Columns, Self::Error> {
            self.events.push("preview-remove");
            Ok(())
        }
        fn candidate_count(&mut self, _: &Self::Columns) -> Result<usize, Self::Error> {
            self.events.push("candidate-count");
            Ok(if self.unchanged { 1 } else { 0 })
        }
        fn active_count(&mut self) -> Result<usize, Self::Error> {
            self.events.push("active-count");
            Ok(1)
        }
        fn build_model(
            &mut self,
            objective: GanttServiceObjective,
            _: Option<&Self::Value>,
            _: Option<&Self::Columns>,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("build");
            self.objectives.push(objective);
            Ok("build")
        }
        fn unwrap_model(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            self.events.push("unwrap-model");
            Ok("candidate")
        }
        fn close_model(&mut self, _: &Self::Value) -> Result<(), Self::Error> {
            self.events.push("close");
            if self.close_fails {
                Err("close failed")
            } else {
                Ok(())
            }
        }
        fn solver_policy_matches(&mut self) -> Result<bool, Self::Error> {
            if self.policy_check_fails {
                Err("policy-check failed")
            } else {
                Ok(!self.policy_changed)
            }
        }
        fn solver_policy_changed(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("policy-changed");
            Ok("policy-changed")
        }
        fn commit_columns(
            &mut self,
            _: GanttColumnChange,
            _: &Self::Columns,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("commit");
            Ok("commit")
        }
        fn prepare_publication(
            &mut self,
            replacement: &Self::Value,
        ) -> Result<Self::Publication, Self::Error> {
            Ok(replacement)
        }
        fn publish_model(
            &mut self,
            _: &Self::Value,
            _: &Self::Publication,
        ) -> Result<(), Self::Error> {
            self.events.push("publish-model");
            self.policy_changed |= self.change_policy_on_publish;
            Ok(())
        }
        fn invalidate_task_certificate(&mut self, _: &Self::Value) -> Result<(), Self::Error> {
            self.events.push("invalidate-certificate");
            if self.operation_failure == Some("invalidate-certificate") {
                Err("operation failed")
            } else {
                Ok(())
            }
        }
        fn published_model_matches(&mut self, _: &Self::Value) -> Result<bool, Self::Error> {
            Ok(!self.replace_on_publish)
        }
        fn publication_changed(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("publication-changed");
            Ok("publication-changed")
        }
        fn published_solver_policy_changed(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("published-policy-changed");
            Ok("published-policy-changed")
        }
        fn publish_problem(&mut self) -> Result<(), Self::Error> {
            self.events.push("publish-problem");
            if self.operation_failure == Some("publish-problem") {
                Err("operation failed")
            } else {
                Ok(())
            }
        }
        fn reset_column_state(&mut self) -> Result<(), Self::Error> {
            self.events.push("reset-columns");
            if self.operation_failure == Some("reset-columns") {
                Err("operation failed")
            } else {
                Ok(())
            }
        }
        fn reset_task_problem(&mut self) -> Result<(), Self::Error> {
            self.events.push("reset-task-problem");
            if self.operation_failure == Some("reset-task-problem") {
                Err("operation failed")
            } else {
                Ok(())
            }
        }
        fn clear_bunch_prices(&mut self) -> Result<(), Self::Error> {
            self.events.push("clear-prices");
            Ok(())
        }
        fn reset_bunch_iteration(&mut self) -> Result<(), Self::Error> {
            self.events.push("reset-iteration");
            Ok(())
        }
        fn reset_bunch_convergence(&mut self) -> Result<(), Self::Error> {
            self.events.push("reset-convergence");
            Ok(())
        }
        fn reset_task_columns(&mut self) -> Result<(), Self::Error> {
            self.events.push("reset-task-columns");
            if self.operation_failure == Some("reset-task-columns") {
                Err("operation failed")
            } else {
                Ok(())
            }
        }
        fn abort_publication(&mut self, candidate: &Self::Value) -> Result<(), Self::Error> {
            self.close_model(candidate)
        }
        fn rollback_publication(
            &mut self,
            candidate: &Self::Value,
            _: &Self::Publication,
        ) -> Result<(), Self::Error> {
            self.events.push("rollback");
            self.close_model(candidate)
        }
        fn close_previous_model(&mut self, _: &Self::Publication) -> Result<(), Self::Error> {
            self.events.push("close-previous");
            self.policy_changed |= self.change_policy_on_close_previous;
            if self.close_fails {
                Err("close failed")
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn registration_preserves_task_and_bunch_publication_order() {
        let mut task = Host::default();
        assert_eq!(
            register_gantt_service(&mut task, GanttServiceKind::Task),
            Ok("success")
        );
        assert_eq!(task.objectives, [GanttServiceObjective::TaskMakespanCost]);
        assert_eq!(
            task.events,
            [
                "cancel-check",
                "validate-problem",
                "cancel-check",
                "require-replacement",
                "build",
                "unwrap-model",
                "cancel-check",
                "publish-model",
                "publish-problem",
                "reset-columns",
                "reset-task-problem",
                "invalidate-certificate",
                "close-previous",
                "success"
            ]
        );
        let mut bunch = Host::default();
        assert_eq!(
            register_gantt_service(&mut bunch, GanttServiceKind::Bunch),
            Ok("success")
        );
        assert_eq!(bunch.objectives, [GanttServiceObjective::BunchColumnCost]);
        assert_eq!(
            &bunch.events[9..],
            [
                "reset-columns",
                "clear-prices",
                "reset-iteration",
                "reset-convergence",
                "close-previous",
                "success"
            ]
        );
    }

    #[test]
    fn failed_commit_preserves_the_primary_failure_when_cleanup_fails() {
        let mut host = Host {
            failure: Some("commit"),
            ..Host::default()
        };
        assert_eq!(
            add_gantt_columns(&mut host, GanttServiceKind::Task),
            Ok("mapped-failure")
        );
        assert!(
            host.events
                .ends_with(&["commit", "close", "mapped-failure"])
        );
        host.events.clear();
        host.close_fails = true;
        assert_eq!(
            add_gantt_columns(&mut host, GanttServiceKind::Task),
            Ok("mapped-failure")
        );
        assert!(
            host.events
                .ends_with(&["commit", "close", "mapped-failure"])
        );
    }

    #[test]
    fn changed_policy_or_failed_check_closes_without_committing_or_publishing() {
        for operation in [
            register_gantt_service::<Host>,
            add_gantt_columns::<Host>,
            remove_gantt_columns::<Host>,
        ] {
            let mut changed = Host {
                policy_changed: true,
                ..Host::default()
            };
            assert_eq!(
                operation(&mut changed, GanttServiceKind::Task),
                Ok("policy-changed")
            );
            assert!(changed.events.ends_with(&["policy-changed", "close"]));
            assert!(!changed.events.contains(&"commit"));
            assert!(!changed.events.contains(&"publish-model"));

            let mut failed = Host {
                policy_check_fails: true,
                ..Host::default()
            };
            assert_eq!(
                operation(&mut failed, GanttServiceKind::Bunch),
                Err("policy-check failed")
            );
            assert_eq!(failed.events.last(), Some(&"close"));
            assert!(!failed.events.contains(&"commit"));
            assert!(!failed.events.contains(&"publish-model"));
        }
    }

    #[test]
    fn replacement_or_policy_change_after_publication_is_reported() {
        for (index, operation) in [
            register_gantt_service::<Host>,
            add_gantt_columns::<Host>,
            remove_gantt_columns::<Host>,
        ]
        .into_iter()
        .enumerate()
        {
            let mut replaced = Host {
                replace_on_publish: true,
                ..Host::default()
            };
            assert_eq!(
                operation(&mut replaced, GanttServiceKind::Task),
                Ok("publication-changed")
            );
            assert!(
                replaced
                    .events
                    .ends_with(&["rollback", "close", "publication-changed"])
            );
            assert!(replaced.events.contains(&"publish-model"));

            let mut changed = Host {
                change_policy_on_publish: true,
                ..Host::default()
            };
            assert_eq!(
                operation(&mut changed, GanttServiceKind::Task),
                Ok("published-policy-changed")
            );
            assert!(
                changed
                    .events
                    .ends_with(&["close-previous", "published-policy-changed"])
            );
            assert!(!changed.events.contains(&"rollback"));
            if index == 0 {
                assert!(changed.events.contains(&"publish-problem"));
                assert!(changed.events.contains(&"reset-columns"));
            } else {
                assert!(changed.events.contains(&"commit"));
            }
        }
    }

    #[test]
    fn post_publish_state_failure_rolls_back_before_old_model_cleanup() {
        for failure in [
            "publish-problem",
            "reset-columns",
            "reset-task-problem",
            "invalidate-certificate",
        ] {
            let mut host = Host {
                operation_failure: Some(failure),
                ..Host::default()
            };
            assert_eq!(
                register_gantt_service(&mut host, GanttServiceKind::Task),
                Err("operation failed")
            );
            assert!(host.events.ends_with(&["rollback", "close"]));
            assert!(!host.events.contains(&"close-previous"));
            assert!(!host.events.contains(&"success"));
        }

        let mut changed_columns = Host {
            operation_failure: Some("reset-task-columns"),
            ..Host::default()
        };
        assert_eq!(
            add_gantt_columns(&mut changed_columns, GanttServiceKind::Task),
            Err("operation failed")
        );
        assert!(changed_columns.events.contains(&"commit"));
        assert!(changed_columns.events.ends_with(&["rollback", "close"]));
    }

    #[test]
    fn policy_change_during_previous_model_close_reports_committed_state() {
        let mut host = Host {
            change_policy_on_close_previous: true,
            ..Host::default()
        };
        assert_eq!(
            register_gantt_service(&mut host, GanttServiceKind::Task),
            Ok("published-policy-changed")
        );
        assert!(
            host.events
                .ends_with(&["close-previous", "published-policy-changed"])
        );
        assert!(!host.events.contains(&"rollback"));
    }

    #[test]
    fn changed_column_source_stops_before_publication() {
        for operation in [add_gantt_columns::<Host>, remove_gantt_columns::<Host>] {
            for mismatch in 1..=4 {
                let mut host = Host {
                    source_mismatch_at: Some(mismatch),
                    ..Host::default()
                };
                assert_eq!(
                    operation(&mut host, GanttServiceKind::Task),
                    Ok("source-changed")
                );
                assert!(!host.events.contains(&"publish-model"));
                assert_eq!(host.events.contains(&"commit"), mismatch >= 3);
                assert_eq!(host.events.contains(&"close"), mismatch != 1);
            }
        }
    }

    #[test]
    fn unchanged_removal_stops_before_replacement_and_build() {
        let mut host = Host {
            unchanged: true,
            ..Host::default()
        };
        assert_eq!(
            remove_gantt_columns(&mut host, GanttServiceKind::Bunch),
            Ok("success")
        );
        assert_eq!(
            host.events,
            [
                "batch",
                "require-model",
                "require-problem",
                "cancel-check",
                "preview-remove",
                "candidate-count",
                "active-count",
                "success"
            ]
        );
    }

    #[test]
    fn task_removal_preserves_both_pre_preview_cancellation_checks() {
        let mut task = Host {
            cancel_at: Some(2),
            ..Host::default()
        };
        assert_eq!(
            remove_gantt_columns(&mut task, GanttServiceKind::Task),
            Ok("cancelled")
        );
        assert!(
            task.events
                .ends_with(&["cancel-check", "cancel-check", "cancelled"])
        );
        let mut bunch = Host {
            cancel_at: Some(2),
            ..Host::default()
        };
        assert_eq!(
            remove_gantt_columns(&mut bunch, GanttServiceKind::Bunch),
            Ok("cancelled")
        );
        assert!(bunch.events.contains(&"build"));
        assert!(
            bunch
                .events
                .ends_with(&["cancel-check", "close", "cancelled"])
        );
    }

    struct FinalizeHost {
        model: &'static str,
        events: Vec<&'static str>,
    }

    impl GanttServiceFinalizeRuntime for FinalizeHost {
        type Error = &'static str;
        type Value = &'static str;

        fn require_model(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("model");
            Ok(self.model)
        }
        fn failed(&mut self, result: &Self::Value) -> Result<bool, Self::Error> {
            self.events.push("failed");
            Ok(*result == "failure")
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
    fn finalize_preserves_model_failure_priority() {
        let mut failure = FinalizeHost {
            model: "failure",
            events: Vec::new(),
        };
        assert_eq!(finalize_gantt_service(&mut failure), Ok("failure"));
        assert_eq!(failure.events, ["model", "failed"]);

        let mut success = FinalizeHost {
            model: "model",
            events: Vec::new(),
        };
        assert_eq!(finalize_gantt_service(&mut success), Ok("success"));
        assert_eq!(success.events, ["model", "failed", "converged", "success"]);
    }
}
