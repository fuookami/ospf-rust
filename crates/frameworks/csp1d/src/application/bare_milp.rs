//! 通用 MILP 的构建、求解编排与报告恢复。 / Generic MILP construction, solve orchestration and report extraction.

use crate::application::lifecycle::{
    Csp1dMilpCompatibilityStatus, Csp1dMilpModelState, Csp1dMilpVariableSpec,
};
use ospf_rust_core::error::CoreError;
use ospf_rust_core::model::{ConstraintRelation, LinearObjectiveInput, MetaModel};
use ospf_rust_core::solver::{
    ProblemStatus, SolutionPresence, SolveOptions, SolveReport, TerminationReason,
};
use ospf_rust_core::variable::{Continuous, Integer, VariableRange};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// MILP 构建及报告恢复错误。 / MILP construction and report-extraction error.
#[derive(Debug, thiserror::Error)]
pub enum Csp1dMilpExecutionError {
    /// 输入不符合模型合同。 / Input violates the model contract.
    #[error("{0}")]
    InvalidInput(String),
    /// 求解报告无法映射为可靠结果。 / The solve report cannot be mapped to a reliable result.
    #[error("{0}")]
    InvalidReport(String),
    /// 后端没有给出可用解。 / The backend did not provide a usable solution.
    #[error("{0}")]
    NoSolution(String),
    /// 指定的后端不可用。 / The requested backend is unavailable.
    #[error("{0}")]
    SolverUnavailable(String),
    /// 底层模型或求解器错误。 / Underlying model or solver error.
    #[error(transparent)]
    Core(#[from] CoreError),
}

/// 保留变量注册顺序的求解结果。 / Solve result retaining variable registration order.
#[derive(Debug, Clone, PartialEq)]
pub struct Csp1dBareMilpOutput {
    /// 公开兼容状态。 / Public compatibility status.
    pub status: Csp1dMilpCompatibilityStatus,
    /// 真实目标值，不可行时为空。 / Actual objective, absent for an infeasible model.
    pub objective: Option<f64>,
    /// 按注册顺序排列的变量及取值。 / Variables and values in registration order.
    pub values: Vec<(String, f64)>,
}

/// 宿主状态比较及公开状态读取协议。 / Host status comparison and public-status lookup protocols.
pub trait Csp1dMilpPublicationRuntime {
    /// 原始公开状态对象。 / Original public status object.
    type Status;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 比较当前结果与给定兼容状态。 / Compare the current result with a compatibility status.
    fn matches_status(&mut self, status: Csp1dMilpCompatibilityStatus)
    -> Result<bool, Self::Error>;
    /// 重新读取公开状态对象。 / Read the public status object again.
    fn public_status(
        &mut self,
        status: Csp1dMilpCompatibilityStatus,
    ) -> Result<Self::Status, Self::Error>;
    /// 判断原始目标值是否存在。 / Check whether the original objective is present.
    fn has_objective(&self) -> bool;
}

/// 公开结果的领域判断。 / Domain decision for a public solve result.
#[derive(Debug, PartialEq, Eq)]
pub enum Csp1dMilpPublication<T> {
    /// 保留原始公开状态对象。 / Retain the original public status object.
    Success(T),
    /// 最优结果缺少目标值。 / An optimal result lacks an objective.
    MissingOptimalObjective,
    /// 超时结果缺少目标值。 / A timed-out result lacks an objective.
    MissingTimeoutObjective,
    /// 已校验状态无法通过宿主比较映射。 / A validated status cannot be mapped by host comparison.
    UnmappedStatus,
}

/// 按宿主协议判断公开结果，保留比较和读取顺序。 /
/// Decide the public result through host protocols, preserving comparison and lookup order.
pub fn csp1d_milp_publication<R: Csp1dMilpPublicationRuntime>(
    runtime: &mut R,
) -> Result<Csp1dMilpPublication<R::Status>, R::Error> {
    use Csp1dMilpCompatibilityStatus::{Optimal, Timeout};
    if runtime.matches_status(Optimal)? {
        return if runtime.has_objective() {
            Ok(Csp1dMilpPublication::Success(
                runtime.public_status(Optimal)?,
            ))
        } else {
            Ok(Csp1dMilpPublication::MissingOptimalObjective)
        };
    }
    if runtime.matches_status(Timeout)? {
        return if runtime.has_objective() {
            Ok(Csp1dMilpPublication::Success(
                runtime.public_status(Timeout)?,
            ))
        } else {
            Ok(Csp1dMilpPublication::MissingTimeoutObjective)
        };
    }
    Ok(Csp1dMilpPublication::UnmappedStatus)
}

fn finite(value: f64, field: &str) -> Result<(), Csp1dMilpExecutionError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(Csp1dMilpExecutionError::InvalidInput(format!(
            "CSP1D MILP {field} 必须有限 / CSP1D MILP {field} must be finite"
        )))
    }
}

fn build_model(state: &Csp1dMilpModelState) -> Result<MetaModel<f64>, Csp1dMilpExecutionError> {
    use Csp1dMilpExecutionError::InvalidInput;

    if state.variables().is_empty() {
        return Err(InvalidInput(
            "CSP1D MILP 至少需要一个变量 / CSP1D MILP requires at least one variable".into(),
        ));
    }
    let mut variable_names = HashSet::new();
    for variable in state.variables() {
        if !variable_names.insert(variable.name.clone()) {
            return Err(InvalidInput(format!(
                "CSP1D MILP 变量名必须唯一 / CSP1D MILP variable name must be unique: {}",
                variable.name
            )));
        }
    }
    let mut objective_names = HashSet::new();
    for (name, _) in state.objective() {
        if !objective_names.insert(name) {
            return Err(InvalidInput(format!(
                "CSP1D MILP 目标变量必须唯一 / CSP1D MILP objective variable must be unique: {name}"
            )));
        }
    }
    let mut model = MetaModel::<f64>::new("csp1d_milp");
    let mut indices = HashMap::new();
    for variable in state.variables() {
        if variable.name.is_empty() {
            return Err(InvalidInput(format!(
                "CSP1D MILP 变量名必须非空 / CSP1D MILP variable name must be nonempty: {}",
                variable.name
            )));
        }
        finite(variable.lower, "lower bound")?;
        if variable.upper != f64::INFINITY {
            finite(variable.upper, "upper bound")?;
        }
        if variable.lower > variable.upper {
            return Err(InvalidInput(
                "CSP1D MILP 变量下界大于上界 / CSP1D MILP lower bound exceeds upper bound".into(),
            ));
        }
        if variable.is_integer
            && (variable.lower.fract() != 0.0
                || variable.upper != f64::INFINITY && variable.upper.fract() != 0.0)
        {
            return Err(InvalidInput(
                "CSP1D MILP 整数变量边界必须为整数 / CSP1D MILP integer bounds must be integral"
                    .into(),
            ));
        }
        let range = VariableRange::new(
            Some(variable.lower),
            (variable.upper != f64::INFINITY).then_some(variable.upper),
        );
        let index = if variable.is_integer {
            model.register_auto_variable_with_range::<Integer>(&variable.name, range)
        } else {
            model.register_auto_variable_with_range::<Continuous>(&variable.name, range)
        }?;
        indices.insert(variable.name.clone(), index);
    }

    let mut constraint_names = HashSet::new();
    for row in state.constraints() {
        if row.name.is_empty() {
            return Err(InvalidInput(format!(
                "CSP1D MILP 约束名必须非空 / CSP1D MILP constraint name must be nonempty: {}",
                row.name
            )));
        }
        if !constraint_names.insert(row.name.clone()) {
            return Err(InvalidInput(format!(
                "CSP1D MILP 约束名必须唯一 / CSP1D MILP constraint name must be unique: {}",
                row.name
            )));
        }
        let relation = match row.sense.as_str() {
            "<=" => ConstraintRelation::LessEqual,
            ">=" => ConstraintRelation::GreaterEqual,
            "==" => ConstraintRelation::Equal,
            _ => {
                return Err(InvalidInput(format!(
                    "未知 CSP1D MILP 约束方向 / Unknown CSP1D MILP constraint sense: {}",
                    row.sense
                )));
            }
        };
        finite(row.rhs, "constraint rhs")?;
        let terms = row.coefficients.iter().map(|(name, coefficient)| {
            finite(*coefficient, "constraint coefficient")?;
            indices.get(name).copied().map(|index| (index, *coefficient)).ok_or_else(|| {
                InvalidInput(format!(
                    "CSP1D MILP 约束引用未知变量 / CSP1D MILP constraint references an unknown variable: {name}"
                ))
            })
        }).collect::<Result<Vec<_>, _>>()?;
        model.add_linear_constraint(&terms, relation, row.rhs, &row.name)?;
    }

    let terms = state.objective().iter().map(|(name, coefficient)| {
        finite(*coefficient, "objective coefficient")?;
        indices.get(name).copied().map(|index| (index, *coefficient)).ok_or_else(|| {
            InvalidInput(format!(
                "CSP1D MILP 目标引用未知变量 / CSP1D MILP objective references an unknown variable: {name}"
            ))
        })
    }).collect::<Result<Vec<_>, _>>()?;
    model.set_linear_objective_input(
        LinearObjectiveInput::minimize("csp1d_milp_objective").terms(terms),
    );
    Ok(model)
}

fn compiled_columns(
    model: &MetaModel<f64>,
) -> Result<HashMap<String, usize>, Csp1dMilpExecutionError> {
    let variables = model.linear_model_snapshot()?.variables;
    let mut columns = HashMap::with_capacity(variables.len());
    for (column, variable) in variables.into_iter().enumerate() {
        if columns.insert(variable.name.clone(), column).is_some() {
            return Err(Csp1dMilpExecutionError::InvalidReport(format!(
                "CSP1D MILP 编译模型包含重复变量名 / CSP1D MILP compiled model contains a duplicate variable name: {}",
                variable.name
            )));
        }
    }
    Ok(columns)
}

fn extract_report(
    report: &SolveReport<f64>,
    variables: &[Csp1dMilpVariableSpec],
    columns: &HashMap<String, usize>,
) -> Result<Csp1dBareMilpOutput, Csp1dMilpExecutionError> {
    use Csp1dMilpCompatibilityStatus::{Infeasible, Optimal, Timeout};
    use Csp1dMilpExecutionError::{InvalidReport, NoSolution};

    let status = match report.problem_status {
        ProblemStatus::Feasible
            if report.solution_presence == SolutionPresence::Optimal
                && report
                    .solution
                    .as_ref()
                    .is_some_and(|solution| solution.objective_value.is_some()) =>
        {
            Optimal
        }
        ProblemStatus::Infeasible => Infeasible,
        ProblemStatus::Unbounded | ProblemStatus::InfeasibleOrUnbounded => {
            return Err(NoSolution(
                "CSP1D MILP 模型无界或无法区分不可行/无界 / CSP1D MILP model is unbounded or infeasible-or-unbounded".into(),
            ));
        }
        ProblemStatus::Unknown | ProblemStatus::Feasible
            if report.termination_reason == TerminationReason::TimeLimit =>
        {
            Timeout
        }
        ProblemStatus::Feasible | ProblemStatus::Unknown => {
            return Err(InvalidReport(
                "CSP1D MILP 求解结果没有可靠数学结论 / CSP1D MILP result has no reliable mathematical conclusion".into(),
            ));
        }
    };
    if status == Infeasible {
        return Ok(Csp1dBareMilpOutput {
            status,
            objective: None,
            values: Vec::new(),
        });
    }
    let Some(solution) = report.solution.as_ref() else {
        if status == Timeout {
            return Err(NoSolution(
                "CSP1D 超时且没有可用可行解 / CSP1D timed out without an available incumbent"
                    .into(),
            ));
        }
        return Err(InvalidReport(
            "CSP1D 最优报告缺少解 / CSP1D optimal report has no solution".into(),
        ));
    };
    let objective = solution.objective_value.ok_or_else(|| {
        InvalidReport("CSP1D 报告缺少目标值 / CSP1D report has no objective value".into())
    })?;
    finite(objective, "objective")?;
    let values = variables.iter().map(|variable| {
        let column = columns.get(&variable.name).copied().ok_or_else(|| {
            InvalidReport(format!(
                "CSP1D MILP 编译模型缺少已注册变量 / CSP1D MILP compiled model is missing a registered variable: {}",
                variable.name
            ))
        })?;
        let value = solution.values.get(column).copied().ok_or_else(|| {
            InvalidReport(format!(
                "CSP1D MILP 求解解缺少变量列 / CSP1D MILP solver solution is missing a variable column: {}",
                variable.name
            ))
        })?;
        finite(value, "solution value")?;
        Ok((variable.name.clone(), value))
    }).collect::<Result<Vec<_>, Csp1dMilpExecutionError>>()?;
    Ok(Csp1dBareMilpOutput {
        status,
        objective: Some(objective),
        values,
    })
}

/// 校验并转换求解时限。 / Validate and convert the solve time limit.
pub fn csp1d_milp_solve_options(
    time_limit: Option<f64>,
) -> Result<SolveOptions<'static>, Csp1dMilpExecutionError> {
    let duration = time_limit.map(|seconds| {
        if !seconds.is_finite() || seconds <= 0.0 {
            return Err(Csp1dMilpExecutionError::InvalidInput(
                "CSP1D MILP 时间限制必须有限且为正 / CSP1D MILP time limit must be finite and positive".into(),
            ));
        }
        Duration::try_from_secs_f64(seconds).map_err(|_| {
            Csp1dMilpExecutionError::InvalidInput("无效 CSP1D MILP 时间限制 / Invalid CSP1D MILP time limit".into())
        })
    }).transpose()?;
    Ok(SolveOptions {
        time_limit: duration,
        ..Default::default()
    })
}

/// 使用调用方提供的后端构建并求解模型；不会自动替换后端。 /
/// Build and solve with the supplied backend; the backend is never replaced implicitly.
pub fn solve_bare_csp1d_milp<F>(
    state: &Csp1dMilpModelState,
    solver: F,
) -> Result<Csp1dBareMilpOutput, Csp1dMilpExecutionError>
where
    F: FnOnce(&MetaModel<f64>) -> Result<SolveReport<f64>, Csp1dMilpExecutionError>,
{
    let model = build_model(state)?;
    let columns = compiled_columns(&model)?;
    let report = solver(&model)?;
    extract_report(&report, state.variables(), &columns)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::lifecycle::Csp1dMilpConstraintSpec;
    use ospf_rust_core::solver::{SolveProof, SolveSolution};

    struct PublicationRuntime {
        expected: Option<Csp1dMilpCompatibilityStatus>,
        has_objective: bool,
        events: Vec<(bool, Csp1dMilpCompatibilityStatus)>,
    }

    impl Csp1dMilpPublicationRuntime for PublicationRuntime {
        type Status = Csp1dMilpCompatibilityStatus;
        type Error = ();

        fn matches_status(&mut self, status: Csp1dMilpCompatibilityStatus) -> Result<bool, ()> {
            self.events.push((false, status));
            Ok(self.expected == Some(status))
        }

        fn public_status(
            &mut self,
            status: Csp1dMilpCompatibilityStatus,
        ) -> Result<Self::Status, ()> {
            self.events.push((true, status));
            Ok(status)
        }

        fn has_objective(&self) -> bool {
            self.has_objective
        }
    }

    #[test]
    fn publication_decides_in_order_before_reading_the_public_status() {
        use Csp1dMilpCompatibilityStatus::{Optimal, Timeout};
        let mut runtime = PublicationRuntime {
            expected: Some(Timeout),
            has_objective: true,
            events: Vec::new(),
        };
        assert_eq!(
            csp1d_milp_publication(&mut runtime),
            Ok(Csp1dMilpPublication::Success(Timeout))
        );
        assert_eq!(
            runtime.events,
            [(false, Optimal), (false, Timeout), (true, Timeout)]
        );
        runtime.has_objective = false;
        runtime.events.clear();
        assert_eq!(
            csp1d_milp_publication(&mut runtime),
            Ok(Csp1dMilpPublication::MissingTimeoutObjective)
        );
        assert_eq!(runtime.events, [(false, Optimal), (false, Timeout)]);
        runtime.expected = None;
        runtime.events.clear();
        assert_eq!(
            csp1d_milp_publication(&mut runtime),
            Ok(Csp1dMilpPublication::UnmappedStatus)
        );
        assert_eq!(runtime.events, [(false, Optimal), (false, Timeout)]);
    }

    fn variable(name: &str, is_integer: bool) -> Csp1dMilpVariableSpec {
        Csp1dMilpVariableSpec {
            name: name.into(),
            lower: 0.0,
            upper: 10.0,
            is_integer,
        }
    }

    fn state() -> Csp1dMilpModelState {
        let mut state = Csp1dMilpModelState::default();
        state.add_variable(variable("z", true));
        state.add_variable(variable("x", false));
        state.add_constraint(Csp1dMilpConstraintSpec {
            name: "demand".into(),
            coefficients: vec![("x".into(), 1.0), ("z".into(), 2.0)],
            sense: ">=".into(),
            rhs: 3.0,
        });
        state.set_objective(vec![("x".into(), 1.0), ("z".into(), 2.0)]);
        state
    }

    fn solution_report(
        reason: TerminationReason,
        optimal: bool,
        objective: Option<f64>,
        values: Vec<f64>,
    ) -> SolveReport<f64> {
        let mut solution = SolveSolution::vector(values);
        solution.objective_value = objective;
        let builder = SolveReport::builder(ProblemStatus::Feasible, reason).solution(solution);
        let builder = if optimal {
            builder.proof(SolveProof::optimality())
        } else {
            builder
        };
        builder.build().unwrap()
    }

    #[test]
    fn model_assembly_and_extraction_keep_coefficients_and_registration_order() {
        let result = solve_bare_csp1d_milp(&state(), |model| {
            let snapshot = model.linear_model_snapshot()?;
            assert_eq!(snapshot.variables.len(), 2);
            let z = snapshot.variables.iter().find(|v| v.name == "z").unwrap();
            let x = snapshot.variables.iter().find(|v| v.name == "x").unwrap();
            assert_eq!(snapshot.objective[&z.variable], 2.0);
            assert_eq!(snapshot.objective[&x.variable], 1.0);
            assert_eq!(snapshot.rows.len(), 1);
            assert_eq!(snapshot.rows[0].relation, ConstraintRelation::GreaterEqual);
            assert_eq!(snapshot.rows[0].rhs, 3.0);
            assert_eq!(snapshot.rows[0].coefficients[&z.variable], 2.0);
            assert_eq!(snapshot.rows[0].coefficients[&x.variable], 1.0);
            let values = snapshot
                .variables
                .iter()
                .map(|v| if v.name == "z" { 1.0 } else { 2.0 })
                .collect();
            Ok(solution_report(
                TerminationReason::Completed,
                true,
                Some(4.0),
                values,
            ))
        })
        .unwrap();
        assert_eq!(result.status, Csp1dMilpCompatibilityStatus::Optimal);
        assert_eq!(result.objective, Some(4.0));
        assert_eq!(result.values, vec![("z".into(), 1.0), ("x".into(), 2.0)]);
    }

    #[test]
    fn invalid_models_do_not_invoke_backend() {
        let mut duplicate = state();
        duplicate.add_variable(variable("x", false));
        let result = solve_bare_csp1d_milp(&duplicate, |_| panic!("backend must not run"));
        assert!(
            matches!(result, Err(Csp1dMilpExecutionError::InvalidInput(message)) if message.contains("variable name must be unique"))
        );
        let mut unknown = state();
        unknown.set_objective(vec![("missing".into(), 1.0)]);
        let result = solve_bare_csp1d_milp(&unknown, |_| panic!("backend must not run"));
        assert!(
            matches!(result, Err(Csp1dMilpExecutionError::InvalidInput(message)) if message.contains("objective references an unknown variable"))
        );
    }

    #[test]
    fn report_decisions_preserve_timeout_incumbents_and_failures() {
        let model = state();
        let with_incumbent = solve_bare_csp1d_milp(&model, |model| {
            let columns = compiled_columns(model)?;
            let mut values = vec![0.0; columns.len()];
            values[columns["z"]] = 2.0;
            values[columns["x"]] = 3.0;
            Ok(solution_report(
                TerminationReason::TimeLimit,
                false,
                Some(7.0),
                values,
            ))
        })
        .unwrap();
        assert_eq!(with_incumbent.status, Csp1dMilpCompatibilityStatus::Timeout);
        assert_eq!(with_incumbent.objective, Some(7.0));
        assert_eq!(
            with_incumbent.values,
            vec![("z".into(), 2.0), ("x".into(), 3.0)]
        );
        let no_incumbent =
            SolveReport::builder(ProblemStatus::Unknown, TerminationReason::TimeLimit)
                .build()
                .unwrap();
        assert!(
            matches!(solve_bare_csp1d_milp(&model, |_| Ok(no_incumbent)), Err(Csp1dMilpExecutionError::NoSolution(message)) if message.contains("timed out"))
        );
        let infeasible =
            SolveReport::builder(ProblemStatus::Infeasible, TerminationReason::Completed)
                .build()
                .unwrap();
        let output = solve_bare_csp1d_milp(&model, |_| Ok(infeasible)).unwrap();
        assert_eq!(output.status, Csp1dMilpCompatibilityStatus::Infeasible);
        assert_eq!(output.objective, None);
        let unbounded =
            SolveReport::builder(ProblemStatus::Unbounded, TerminationReason::Completed)
                .build()
                .unwrap();
        assert!(
            matches!(solve_bare_csp1d_milp(&model, |_| Ok(unbounded)), Err(Csp1dMilpExecutionError::NoSolution(message)) if message.contains("unbounded"))
        );
        let missing_column =
            solution_report(TerminationReason::TimeLimit, false, Some(1.0), vec![1.0]);
        assert!(
            matches!(solve_bare_csp1d_milp(&model, |_| Ok(missing_column)), Err(Csp1dMilpExecutionError::InvalidReport(message)) if message.contains("missing a variable column"))
        );
    }

    #[test]
    fn time_limits_validate_before_the_backend() {
        for value in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e300] {
            assert!(matches!(
                csp1d_milp_solve_options(Some(value)),
                Err(Csp1dMilpExecutionError::InvalidInput(_))
            ));
        }
        assert_eq!(
            csp1d_milp_solve_options(Some(0.25)).unwrap().time_limit,
            Some(Duration::from_millis(250))
        );
        assert_eq!(csp1d_milp_solve_options(None).unwrap().time_limit, None);
    }
}
