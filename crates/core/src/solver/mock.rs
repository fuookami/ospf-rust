//! 名称键控的简单线性求解器 / Name-keyed simple linear solver.
//!
//! 本模块承载 Python `MockSolver` 的业务语义，避免在 PyO3 边界复制变量回退、
//! 约束可行性、目标计算或求解决策。所有迭代均保留输入顺序。
//! This module owns the business semantics of the Python `MockSolver` so the PyO3
//! boundary does not duplicate variable fallback, feasibility, objective evaluation,
//! or solve decisions. Every iteration preserves input order.

use std::collections::HashMap;

const FEASIBILITY_TOLERANCE: f64 = 1e-8;

/// 补偿求和累加器 / Compensated-sum accumulator.
///
/// 与 CPython 3.15 的 `sum()` 使用相同的 Neumaier 算法和最终合并规则。
/// It uses the same Neumaier algorithm and final merge rules as CPython 3.15 `sum()`.
#[derive(Debug, Clone, Copy)]
struct CompensatedSum {
    hi: f64,
    lo: f64,
}

impl CompensatedSum {
    fn new(value: f64) -> Self {
        Self { hi: value, lo: 0.0 }
    }

    fn add(self, value: f64) -> Self {
        let next = self.hi + value;
        let lo = if self.hi.abs() >= value.abs() {
            self.lo + ((self.hi - next) + value)
        } else {
            self.lo + ((value - next) + self.hi)
        };
        Self { hi: next, lo }
    }

    fn total(self) -> f64 {
        if self.lo != 0.0 && self.lo.is_finite() {
            self.hi + self.lo
        } else {
            self.hi
        }
    }
}

/// 名称键控的线性约束 / Name-keyed linear constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct MockLinearConstraint {
    /// 约束名称 / Constraint name.
    pub name: String,
    /// 按输入顺序排列的变量系数 / Coefficients in input order.
    pub coefficients: Vec<(String, f64)>,
    /// 约束右端项 / Constraint right-hand side.
    pub rhs: f64,
    /// Python 兼容的约束方向 / Python-compatible constraint sense.
    pub sense: String,
}

/// 名称键控的线性模型快照 / Name-keyed linear model snapshot.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MockLinearProgram {
    /// 显式变量顺序；为空时由目标键推断 / Explicit variable order, inferred from objective keys when empty.
    pub variables: Vec<String>,
    /// 按插入顺序排列的约束 / Constraints in insertion order.
    pub constraints: Vec<MockLinearConstraint>,
    /// 按插入顺序排列的目标系数 / Objective coefficients in insertion order.
    pub objective: Vec<(String, f64)>,
    /// 变量下界；缺失时使用 `0.0` / Variable lower bounds, defaulting to `0.0`.
    pub lower_bounds: Vec<(String, f64)>,
    /// 原目标常数 / Objective constant in the original objective space.
    pub objective_constant: f64,
}

/// MockSolver 结果状态 / MockSolver result status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockSolverStatus {
    /// 找到目标快照 / Objective snapshot produced.
    Optimal,
    /// 没有变量或赋值不可行 / No variables or assignment infeasible.
    Infeasible,
}

impl MockSolverStatus {
    /// 返回 Python 公开枚举的稳定整数值 / Return the stable Python enum integer value.
    pub const fn as_wire_value(self) -> u8 {
        match self {
            Self::Optimal => 0,
            Self::Infeasible => 1,
        }
    }
}

/// MockSolver 求解快照 / MockSolver solve snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct MockSolveReport {
    /// 求解状态 / Solve status.
    pub status: MockSolverStatus,
    /// 目标值；不可行时缺失 / Objective value, absent when infeasible.
    pub objective: Option<f64>,
    /// 按变量首次出现顺序排列的赋值 / Assignments in first-variable-occurrence order.
    pub values: Vec<(String, f64)>,
}

impl MockLinearProgram {
    fn selected_variables(&self) -> Vec<String> {
        if self.variables.is_empty() && !self.objective.is_empty() {
            self.objective
                .iter()
                .map(|(name, _)| name.clone())
                .collect()
        } else {
            self.variables.clone()
        }
    }

    fn lower_bounds_by_name(&self) -> HashMap<&str, f64> {
        self.lower_bounds
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .collect()
    }

    /// 将所有变量设为其下界，缺失下界使用零 / Assign every variable to its lower bound or zero.
    pub fn lower_bound_assignment(&self) -> Vec<(String, f64)> {
        let lower_bounds = self.lower_bounds_by_name();
        let selected = self.selected_variables();
        let mut values: Vec<(String, f64)> = Vec::with_capacity(selected.len());
        let mut positions = HashMap::<String, usize>::new();
        for name in selected {
            let value = lower_bounds.get(name.as_str()).copied().unwrap_or(0.0);
            if let Some(index) = positions.get(&name).copied() {
                values[index].1 = value;
            } else {
                positions.insert(name.clone(), values.len());
                values.push((name, value));
            }
        }
        values
    }

    /// 检查给定赋值是否满足全部已知约束 / Check whether an assignment satisfies every recognized constraint.
    pub fn check_feasibility(&self, values: &[(String, f64)]) -> bool {
        let values: HashMap<&str, f64> = values
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .collect();
        for constraint in &self.constraints {
            let mut lhs = CompensatedSum::new(0.0);
            for (variable, coefficient) in &constraint.coefficients {
                let value = values.get(variable.as_str()).copied().unwrap_or(0.0);
                lhs = lhs.add(*coefficient * value);
            }
            let lhs = lhs.total();
            match constraint.sense.as_str() {
                "<=" if lhs > constraint.rhs + FEASIBILITY_TOLERANCE => return false,
                ">=" if lhs < constraint.rhs - FEASIBILITY_TOLERANCE => return false,
                "==" if (lhs - constraint.rhs).abs() > FEASIBILITY_TOLERANCE => return false,
                _ => {}
            }
        }
        true
    }

    /// 计算目标值和原目标常数 / Evaluate the objective and its original constant.
    pub fn compute_objective(&self, values: &[(String, f64)]) -> f64 {
        let values: HashMap<&str, f64> = values
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .collect();
        let mut sum = CompensatedSum::new(0.0);
        for (variable, coefficient) in &self.objective {
            let value = values.get(variable.as_str()).copied().unwrap_or(0.0);
            sum = sum.add(*coefficient * value);
        }
        self.objective_constant + sum.total()
    }
}

/// 执行确定性的下界赋值求解 / Execute deterministic lower-bound assignment solve.
pub fn solve_mock_linear_program(model: &MockLinearProgram) -> MockSolveReport {
    let values = model.lower_bound_assignment();
    if values.is_empty() || !model.check_feasibility(&values) {
        return MockSolveReport {
            status: MockSolverStatus::Infeasible,
            objective: None,
            values: Vec::new(),
        };
    }
    MockSolveReport {
        status: MockSolverStatus::Optimal,
        objective: Some(model.compute_objective(&values)),
        values,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MockLinearConstraint, MockLinearProgram, MockSolverStatus, solve_mock_linear_program,
    };

    fn constraint(
        name: &str,
        coefficients: &[(&str, f64)],
        rhs: f64,
        sense: &str,
    ) -> MockLinearConstraint {
        MockLinearConstraint {
            name: name.to_owned(),
            coefficients: coefficients
                .iter()
                .map(|(name, value)| ((*name).to_owned(), *value))
                .collect(),
            rhs,
            sense: sense.to_owned(),
        }
    }

    #[test]
    fn empty_models_are_infeasible() {
        let report = solve_mock_linear_program(&MockLinearProgram::default());
        assert_eq!(report.status, MockSolverStatus::Infeasible);
        assert_eq!(report.objective, None);
        assert!(report.values.is_empty());
    }

    #[test]
    fn objective_keys_supply_variables_and_lower_bounds_supply_values() {
        let model = MockLinearProgram {
            objective: vec![("y".to_owned(), 2.0), ("x".to_owned(), 3.0)],
            lower_bounds: vec![("x".to_owned(), 4.0)],
            objective_constant: -1.5,
            ..MockLinearProgram::default()
        };
        let report = solve_mock_linear_program(&model);
        assert_eq!(report.status, MockSolverStatus::Optimal);
        assert_eq!(
            report.values,
            vec![("y".to_owned(), 0.0), ("x".to_owned(), 4.0)]
        );
        assert_eq!(report.objective, Some(10.5));
    }

    #[test]
    fn feasibility_uses_tolerance_and_recognized_senses_only() {
        let mut model = MockLinearProgram {
            variables: vec!["x".to_owned()],
            lower_bounds: vec![("x".to_owned(), 1.0)],
            constraints: vec![
                constraint("upper", &[("x", 1.0)], 1.0 + 5e-9, "<="),
                constraint("lower", &[("x", 1.0)], 1.0 - 5e-9, ">="),
                constraint("equal", &[("x", 1.0)], 1.0 + 5e-9, "=="),
                constraint("ignored", &[("x", 1.0)], -10.0, "!="),
            ],
            ..MockLinearProgram::default()
        };
        assert!(model.check_feasibility(&[("x".to_owned(), 1.0)]));

        model.constraints[0].rhs = 1.0 - 2e-8;
        assert!(!model.check_feasibility(&[("x".to_owned(), 1.0)]));
    }

    #[test]
    fn objective_uses_cpython_compensated_float_sum() {
        let model = MockLinearProgram {
            variables: vec!["large".to_owned(), "one".to_owned(), "negative".to_owned()],
            objective: vec![
                ("large".to_owned(), 1.0),
                ("one".to_owned(), 1.0),
                ("negative".to_owned(), -1.0),
            ],
            lower_bounds: vec![
                ("large".to_owned(), 1e16),
                ("one".to_owned(), 1.0),
                ("negative".to_owned(), 1e16),
            ],
            ..MockLinearProgram::default()
        };
        assert_eq!(
            model.compute_objective(&model.lower_bound_assignment()),
            1.0
        );
    }

    #[test]
    fn duplicate_variables_keep_the_first_key_position() {
        let model = MockLinearProgram {
            variables: vec!["x".to_owned(), "x".to_owned(), "y".to_owned()],
            lower_bounds: vec![("x".to_owned(), 2.0), ("y".to_owned(), 3.0)],
            ..MockLinearProgram::default()
        };
        assert_eq!(
            model.lower_bound_assignment(),
            vec![("x".to_owned(), 2.0), ("y".to_owned(), 3.0)]
        );
    }
}
