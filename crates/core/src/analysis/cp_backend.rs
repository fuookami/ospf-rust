//! 基于 CP 求解器 SPI 的扰动后端 / CP-solver-backed perturbation backend.
//!
//! 该后端直接复用现有 [`ConstraintProgrammingSolver`] SPI，因此对任何后端都成立：
//! 分析器已经精确派生好的快照（RHS 扰动或约束移除）被忠实求解，结果映射回与后端
//! 无关的 [`ConstraintPerturbationSolveResult`]。
//! 两条语义红线：**热启动只影响性能，不影响结论**——提示值只是提示，最终结论必须
//! 来自本次求解的证明；**证明门控**——只有最优性 / 不可行性得到证明时才升格为
//! 已证明结论，否则一律 `Unknown`，绝不把「受限求解拿到 incumbent」当成已证明最优。
//! This backend reuses the existing [`ConstraintProgrammingSolver`] SPI and therefore
//! works for every backend: the analyzer has already derived an exact snapshot
//! (perturbed RHS or removed constraint), which this solves faithfully and maps back
//! to the backend-neutral [`ConstraintPerturbationSolveResult`].
//! Two semantic invariants: **warm start affects performance only, never the
//! conclusion**, and **proof gating** — only a proven optimum / infeasibility may be
//! upgraded to a proven conclusion; anything else stays `Unknown`.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::error::{CoreError, Result, SolverError};
use crate::model::constraint_programming::ConstraintProgrammingSnapshot;
use crate::solver::StableConstraintId;
use crate::solver::constraint_programming::{
    ConstraintProgrammingSolveOptions, ConstraintProgrammingSolver,
};
use crate::solver::report::{ProblemStatus, ProofStatus, SolutionPresence, SolveReport};

use super::{AnalysisStatus, ConstraintId};

fn invalid_perturbation_backend(message: impl Into<String>) -> CoreError {
    CoreError::Solver(SolverError::InvalidInput(message.into()))
}

/// 扰动操作类型 / Perturbation operation kind.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConstraintPerturbationKind {
    /// 修改整数比较约束 RHS / Change an integer comparison RHS.
    Rhs,
    /// 从派生快照删除一个原始约束 / Remove one original constraint from the derived snapshot.
    Removal,
}

/// 一次扰动模型的后端求解请求 / Backend solve request for one perturbed model.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintPerturbationRequest {
    /// 不可变基线快照 / Immutable baseline snapshot.
    pub baseline_snapshot: ConstraintProgrammingSnapshot,
    /// 不可变派生快照；CP 后端必须由调用方派生，缺失时后端拒绝求解。
    /// Immutable derived snapshot; the CP backend requires a caller-derived
    /// snapshot and refuses to solve without one.
    pub derived_snapshot: Option<ConstraintProgrammingSnapshot>,
    /// 候选原始约束 / Candidate original constraint.
    pub constraint_id: ConstraintId,
    /// 施加到候选上的操作 / Operation applied to the candidate.
    pub kind: ConstraintPerturbationKind,
    /// RHS 请求的 delta / RHS delta for an RHS request.
    pub delta: Option<f64>,
    /// 可表示时的结果 RHS / Resulting RHS when representable.
    pub perturbed_rhs: Option<f64>,
    /// 可用时的基线 incumbent（按派生快照变量顺序）/ Baseline incumbent aligned
    /// with the derived snapshot's variables, when available.
    pub baseline_solution: Option<Vec<i64>>,
    /// 启用时用于热启动的上一次可行解（按派生快照变量顺序）/ Previous feasible
    /// solution used as a warm start, aligned with the derived snapshot's
    /// variables, when enabled.
    pub warm_start: Option<Vec<i64>>,
}

impl ConstraintPerturbationRequest {
    /// 兼容名称：派生快照 / Compatibility name: the derived snapshot.
    pub fn snapshot(&self) -> Option<&ConstraintProgrammingSnapshot> {
        self.derived_snapshot.as_ref()
    }

    /// 此请求是否删除候选约束 / Whether this request removes the candidate.
    pub fn is_removal(&self) -> bool {
        self.kind == ConstraintPerturbationKind::Removal
    }

    /// 校验请求数值 / Validate the request numerics.
    ///
    /// # Errors / 错误
    ///
    /// `delta` 或 `perturbed_rhs` 非有限时返回错误。
    /// Returns an error when `delta` or `perturbed_rhs` is non-finite.
    pub fn validate(&self) -> Result<()> {
        if self.delta.is_some_and(|value| !value.is_finite())
            || self.perturbed_rhs.is_some_and(|value| !value.is_finite())
        {
            return Err(invalid_perturbation_backend(
                "perturbation delta and perturbed RHS must be finite",
            ));
        }
        Ok(())
    }
}

/// 一次扰动模型的后端结果 / Backend result for one perturbed model.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintPerturbationSolveResult {
    /// 求解状态 / Solve conclusion.
    pub status: AnalysisStatus,
    /// 可用时的新目标值 / New objective value, when available.
    pub objective_value: Option<f64>,
    /// 可用时的新 incumbent（按派生快照变量顺序）/ New incumbent aligned with
    /// the derived snapshot's variables, when available.
    pub solution: Option<Vec<i64>>,
    /// 后端求解耗时 / Backend solve duration.
    pub solve_time: Option<Duration>,
    /// 保留用于诊断的后端详情 / Backend detail retained for diagnostics.
    pub message: Option<String>,
}

impl ConstraintPerturbationSolveResult {
    /// 校验结果不变量 / Validate result invariants.
    ///
    /// # Errors / 错误
    ///
    /// 目标值非有限时返回错误。
    /// Returns an error when the objective value is non-finite.
    pub fn validate(&self) -> Result<()> {
        if self
            .objective_value
            .is_some_and(|value| !value.is_finite())
        {
            return Err(invalid_perturbation_backend(
                "perturbation objective must be finite",
            ));
        }
        Ok(())
    }
}

/// 与后端无关的重新优化钩子 / Backend-neutral reoptimization hook.
pub trait ConstraintPerturbationBackend {
    /// 求解请求中的不可变派生模型 / Solve the request's immutable derived model.
    ///
    /// # Errors / 错误
    ///
    /// 请求缺少派生快照或后端报告非法时返回错误。
    /// Returns an error when the request has no derived snapshot or the backend
    /// report is invalid.
    fn solve(
        &self,
        request: &ConstraintPerturbationRequest,
    ) -> Result<ConstraintPerturbationSolveResult>;
}

/// 是否已证明最优 / Whether optimality was proven.
///
/// 判定依据是 `SolutionPresence::Optimal`——它本身就是「具备可靠最优性证明」的
/// 语义标记。刻意不要求 `ProofStatus::Verified`：真实后端适配器对最优解上报的
/// 是 `ProofStatus::Claimed`，要求 Verified 会把所有真实后端的有效性阶段静默
/// 退化为「无结论」。
/// The signal is `SolutionPresence::Optimal`, which by definition means a reliable
/// optimality proof exists. `ProofStatus::Verified` is deliberately not required:
/// real backend adapters report `ProofStatus::Claimed` for optimal solutions, so
/// requiring `Verified` would silently degrade every real backend to no conclusion.
pub fn cp_report_is_proven_optimal(report: &SolveReport<i64>) -> bool {
    report.problem_status == ProblemStatus::Feasible
        && report.solution_presence == SolutionPresence::Optimal
}

/// 是否已证明不可行 / Whether infeasibility was proven.
///
/// 不可行性必须有证书，因此这里要求 `ProofStatus::Verified`：适配器对不可行
/// 上报的正是 `Verified`，而 `Claimed` 不足以支撑强结论。
/// Infeasibility requires a certificate, so `ProofStatus::Verified` is required:
/// adapters report `Verified` for infeasible, and a mere `Claimed` is not
/// sufficient to support a strong conclusion.
pub fn cp_report_is_proven_infeasible(report: &SolveReport<i64>) -> bool {
    report.problem_status == ProblemStatus::Infeasible
        && report
            .proof
            .as_ref()
            .is_some_and(|proof| proof.status == ProofStatus::Verified)
}

/// 通用 CP 扰动后端 / Generic CP perturbation backend.
pub struct ConstraintProgrammingPerturbationBackend<S: ConstraintProgrammingSolver> {
    /// 底层 CP 求解器 / Underlying CP solver.
    solver: S,
    /// 转发给后端的单次求解选项 / Per-solve options forwarded to the backend.
    options: ConstraintProgrammingSolveOptions<'static>,
}

impl<S: ConstraintProgrammingSolver> ConstraintProgrammingPerturbationBackend<S> {
    /// 创建默认选项的后端 / Create a backend with default solve options.
    pub fn new(solver: S) -> Self {
        Self {
            solver,
            options: ConstraintProgrammingSolveOptions::default(),
        }
    }

    /// 创建带显式选项的后端 / Create a backend with explicit solve options.
    pub fn with_options(solver: S, options: ConstraintProgrammingSolveOptions<'static>) -> Self {
        Self { solver, options }
    }

    /// 底层求解器 / The underlying solver.
    pub fn solver(&self) -> &S {
        &self.solver
    }
}

impl<S: ConstraintProgrammingSolver> ConstraintPerturbationBackend
    for ConstraintProgrammingPerturbationBackend<S>
{
    fn solve(
        &self,
        request: &ConstraintPerturbationRequest,
    ) -> Result<ConstraintPerturbationSolveResult> {
        request.validate()?;
        let derived = request.derived_snapshot.as_ref().ok_or_else(|| {
            invalid_perturbation_backend(
                "CP perturbation backend requires a caller-derived snapshot",
            )
        })?;

        // Warm start is a hint only; a rejected or ignored hint must not change
        // the conclusion. A length-mismatched hint is ignored outright.
        // 热启动只是提示；长度不匹配的提示直接忽略，被拒绝或忽略都不得改变结论。
        let hint: BTreeMap<crate::solver::StableVariableId, i64> = match &request.warm_start {
            Some(values) if values.len() == derived.variables.len() => derived
                .variables
                .iter()
                .zip(values.iter())
                .map(|(variable, value)| (variable.variable.stable_id.clone(), *value))
                .collect(),
            _ => BTreeMap::new(),
        };
        let mut options = self.options;
        if !hint.is_empty() {
            options.solution_hint = Some(&hint);
        }

        let started = Instant::now();
        let report = self.solver.solve_constraint_programming(derived, &options)?;
        let elapsed = started.elapsed();
        let result = map_cp_output(&report, elapsed);
        result.validate()?;
        Ok(result)
    }
}

fn map_cp_output(
    report: &SolveReport<i64>,
    elapsed: Duration,
) -> ConstraintPerturbationSolveResult {
    let solution = report.solution.as_ref();
    let objective_value = solution.and_then(|solution| {
        solution
            .objective_value
            .or_else(|| solution.objective.map(|value| value as f64))
    });
    let values = solution
        .filter(|solution| !solution.values.is_empty())
        .map(|solution| solution.values.clone());
    match report.problem_status {
        ProblemStatus::Feasible => {
            let proven = cp_report_is_proven_optimal(report);
            ConstraintPerturbationSolveResult {
                status: AnalysisStatus::from_problem_status_with_proof(
                    ProblemStatus::Feasible,
                    proven,
                ),
                objective_value,
                solution: values,
                solve_time: Some(elapsed),
                message: if proven {
                    None
                } else {
                    Some("CP perturbation solve did not prove optimality".to_owned())
                },
            }
        }
        ProblemStatus::Infeasible => {
            let proven = cp_report_is_proven_infeasible(report);
            ConstraintPerturbationSolveResult {
                status: AnalysisStatus::from_problem_status_with_proof(
                    ProblemStatus::Infeasible,
                    proven,
                ),
                objective_value: None,
                solution: None,
                solve_time: Some(elapsed),
                message: Some(
                    if proven {
                        "The perturbed model was proven infeasible"
                    } else {
                        "Infeasibility of the perturbed model was not proven"
                    }
                    .to_owned(),
                ),
            }
        }
        other => ConstraintPerturbationSolveResult {
            status: AnalysisStatus::Unknown,
            objective_value: None,
            solution: None,
            solve_time: Some(elapsed),
            message: Some(format!(
                "CP perturbation solve formed no conclusion: {:?}",
                report.termination_reason
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::constraint_programming::{
        ConstraintDefinition, ConstraintProgrammingConstraint, ConstraintProgrammingModel,
        IntegerDomain, IntegerExpression, IntegerObjective, IntegerRelation, IntegerVariable,
    };
    use crate::solver::constraint_programming::FakeConstraintProgrammingSolver;

    fn snapshot_with_rhs(rhs: i64) -> ConstraintProgrammingSnapshot {
        let x = IntegerVariable::new("x");
        let mut model = ConstraintProgrammingModel::new("cp-backend-test");
        model
            .register_variable(x.clone(), IntegerDomain::range(0, 5).expect("domain"))
            .expect("variable");
        model
            .add_constraint(ConstraintDefinition::new(
                "capacity",
                ConstraintProgrammingConstraint::integer(
                    IntegerExpression::variable(x.clone()),
                    IntegerRelation::LessOrEqual,
                    rhs,
                ),
            ))
            .expect("constraint");
        model.set_objective(IntegerObjective::maximize(IntegerExpression::variable(x)));
        model.freeze().expect("snapshot")
    }

    fn request_for(snapshot: ConstraintProgrammingSnapshot) -> ConstraintPerturbationRequest {
        ConstraintPerturbationRequest {
            baseline_snapshot: snapshot.clone(),
            derived_snapshot: Some(snapshot),
            constraint_id: StableConstraintId("capacity".to_owned()),
            kind: ConstraintPerturbationKind::Rhs,
            delta: Some(1.0),
            perturbed_rhs: Some(3.0),
            baseline_solution: None,
            warm_start: None,
        }
    }

    #[test]
    fn cp_backend_proves_a_feasible_optimum() {
        let backend =
            ConstraintProgrammingPerturbationBackend::new(FakeConstraintProgrammingSolver::new());
        let result = backend
            .solve(&request_for(snapshot_with_rhs(3)))
            .expect("solve");
        assert_eq!(result.status, AnalysisStatus::Reachable);
        assert_eq!(result.objective_value, Some(3.0));
        assert_eq!(result.solution, Some(vec![3]));
        assert!(result.message.is_none());
    }

    #[test]
    fn cp_backend_proves_infeasibility() {
        let backend =
            ConstraintProgrammingPerturbationBackend::new(FakeConstraintProgrammingSolver::new());
        let result = backend
            .solve(&request_for(snapshot_with_rhs(-1)))
            .expect("solve");
        assert_eq!(result.status, AnalysisStatus::Unreachable);
        assert!(result.solution.is_none());
        assert!(result.message.is_some());
    }

    #[test]
    fn cp_backend_requires_a_derived_snapshot() {
        let backend =
            ConstraintProgrammingPerturbationBackend::new(FakeConstraintProgrammingSolver::new());
        let mut request = request_for(snapshot_with_rhs(3));
        request.derived_snapshot = None;
        assert!(backend.solve(&request).is_err());
    }

    #[test]
    fn cp_backend_ignores_a_mismatched_warm_start_hint() {
        let backend =
            ConstraintProgrammingPerturbationBackend::new(FakeConstraintProgrammingSolver::new());
        let mut request = request_for(snapshot_with_rhs(3));
        request.warm_start = Some(vec![0, 0]);
        let result = backend.solve(&request).expect("solve");
        assert_eq!(result.status, AnalysisStatus::Reachable);
        assert_eq!(result.objective_value, Some(3.0));
    }
}
