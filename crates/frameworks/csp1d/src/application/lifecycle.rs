//! CSP1D 应用状态生命周期 / CSP1D application-state lifecycle
//!
//! 承接 Python 公共门面此前直接持有的可变业务状态：列生命周期、
//! 影子价格、通用 MILP 模型描述和求解状态。
//! Host mutable business state previously held directly by Python public
//! facades: column lifecycle, shadow prices, generic MILP model descriptions,
//! and solve status.

use std::collections::HashSet;

/// 列记录 / Column record
#[derive(Debug, Clone, PartialEq)]
pub struct Csp1dColumnLifecycleRecord {
    /// 列名称 / Column name
    pub name: String,
    /// 列系数 / Column coefficients
    pub coefficients: Vec<f64>,
    /// 缩减成本 / Reduced cost
    pub reduced_cost: f64,
}

/// 列生成生命周期状态 / Column-generation lifecycle state
#[derive(Debug, Clone, PartialEq)]
pub struct Csp1dColumnGenerationLifecycle {
    shadow_prices: Vec<(String, f64)>,
    columns: Vec<Csp1dColumnLifecycleRecord>,
    iteration: i64,
    max_iterations: i64,
    converged: bool,
}

impl Csp1dColumnGenerationLifecycle {
    /// 创建生命周期状态 / Create lifecycle state
    pub fn new(max_iterations: i64) -> Self {
        Self {
            shadow_prices: Vec::new(),
            columns: Vec::new(),
            iteration: 0,
            max_iterations,
            converged: false,
        }
    }

    /// 注册初始列 / Register initial columns
    pub fn register(
        &mut self,
        initial_columns: Vec<Csp1dColumnLifecycleRecord>,
    ) -> crate::Csp1dResult<()> {
        if initial_columns.is_empty() {
            return Err(crate::Csp1dError::InvalidInput {
                message: "初始列集合不能为空 / Initial columns must not be empty".into(),
            });
        }
        self.columns.extend(initial_columns);
        self.iteration = 0;
        self.converged = false;
        Ok(())
    }

    /// 追加列 / Append columns
    pub fn add_columns(&mut self, columns: Vec<Csp1dColumnLifecycleRecord>) {
        self.columns.extend(columns);
    }

    /// 按名称移除列 / Remove columns by name
    pub fn remove_columns(&mut self, names: &[String]) {
        let names = names.iter().map(String::as_str).collect::<HashSet<_>>();
        self.columns
            .retain(|column| !names.contains(column.name.as_str()));
    }

    /// 推进一次迭代 / Advance one iteration
    pub fn advance_iteration(&mut self) -> crate::Csp1dResult<()> {
        self.iteration =
            self.iteration
                .checked_add(1)
                .ok_or_else(|| crate::Csp1dError::Calculation {
                    message: "列生成迭代计数器溢出 / Column-generation iteration counter overflow"
                        .into(),
                })?;
        if self.iteration >= self.max_iterations {
            self.converged = true;
        }
        Ok(())
    }

    /// 标记终止 / Mark as final
    pub fn finalize(&mut self) {
        self.converged = true;
    }

    /// 影子价格快照 / Shadow-price snapshot
    pub fn shadow_prices(&self) -> &[(String, f64)] {
        &self.shadow_prices
    }

    /// 设置单个影子价格 / Set one shadow price
    pub fn set_shadow_price(&mut self, product: String, price: f64) {
        if let Some((_, current)) = self
            .shadow_prices
            .iter_mut()
            .find(|(key, _)| key == &product)
        {
            *current = price;
        } else {
            self.shadow_prices.push((product, price));
        }
    }

    /// 批量更新影子价格 / Update shadow prices in bulk
    pub fn update_shadow_prices(&mut self, prices: Vec<(String, f64)>) {
        for (product, price) in prices {
            self.set_shadow_price(product, price);
        }
    }

    /// 清空影子价格 / Clear shadow prices
    pub fn clear_shadow_prices(&mut self) {
        self.shadow_prices.clear();
    }

    /// 当前迭代 / Current iteration
    pub fn iteration(&self) -> i64 {
        self.iteration
    }

    /// 是否已收敛 / Whether converged
    pub fn converged(&self) -> bool {
        self.converged
    }

    /// 活跃列快照 / Active-column snapshot
    pub fn active_columns(&self) -> &[Csp1dColumnLifecycleRecord] {
        &self.columns
    }
}

/// MILP 变量描述 / MILP variable descriptor
#[derive(Debug, Clone, PartialEq)]
pub struct Csp1dMilpVariableSpec {
    /// 变量名 / Variable name
    pub name: String,
    /// 下界 / Lower bound
    pub lower: f64,
    /// 上界 / Upper bound
    pub upper: f64,
    /// 是否整数 / Whether integral
    pub is_integer: bool,
}

/// MILP 约束描述 / MILP constraint descriptor
#[derive(Debug, Clone, PartialEq)]
pub struct Csp1dMilpConstraintSpec {
    /// 约束名 / Constraint name
    pub name: String,
    /// 系数 / Coefficients
    pub coefficients: Vec<(String, f64)>,
    /// 约束方向 / Constraint sense
    pub sense: String,
    /// 右端值 / Right-hand side
    pub rhs: f64,
}

/// 公共 MILP 状态 / Public MILP status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Csp1dMilpCompatibilityStatus {
    /// 最优 / Optimal
    Optimal,
    /// 不可行 / Infeasible
    Infeasible,
    /// 超时 / Timeout
    Timeout,
}

impl Csp1dMilpCompatibilityStatus {
    /// 从稳定字符串解析 / Parse from a stable string
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "optimal" => Some(Self::Optimal),
            "infeasible" => Some(Self::Infeasible),
            "timeout" => Some(Self::Timeout),
            _ => None,
        }
    }

    /// 转换为稳定字符串 / Convert to a stable string
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Optimal => "optimal",
            Self::Infeasible => "infeasible",
            Self::Timeout => "timeout",
        }
    }

    /// 求解结果是否可接受 / Whether the solve result is acceptable
    pub fn is_acceptable(self) -> bool {
        self != Self::Infeasible
    }
}

/// 通用 MILP 模型状态 / Generic MILP model state
#[derive(Debug, Clone, PartialEq)]
pub struct Csp1dMilpModelState {
    variables: Vec<Csp1dMilpVariableSpec>,
    constraints: Vec<Csp1dMilpConstraintSpec>,
    objective: Vec<(String, f64)>,
    status: Csp1dMilpCompatibilityStatus,
}

impl Default for Csp1dMilpModelState {
    fn default() -> Self {
        Self {
            variables: Vec::new(),
            constraints: Vec::new(),
            objective: Vec::new(),
            status: Csp1dMilpCompatibilityStatus::Infeasible,
        }
    }
}

impl Csp1dMilpModelState {
    /// 添加变量 / Add a variable
    pub fn add_variable(&mut self, variable: Csp1dMilpVariableSpec) {
        self.variables.push(variable);
    }

    /// 添加约束 / Add a constraint
    pub fn add_constraint(&mut self, constraint: Csp1dMilpConstraintSpec) {
        self.constraints.push(constraint);
    }

    /// 设置目标系数 / Set objective coefficients
    pub fn set_objective(&mut self, coefficients: Vec<(String, f64)>) {
        self.objective = coefficients;
    }

    /// 设置求解状态 / Set solve status
    pub fn set_status(&mut self, status: Csp1dMilpCompatibilityStatus) {
        self.status = status;
    }

    /// 变量快照 / Variable snapshot
    pub fn variables(&self) -> &[Csp1dMilpVariableSpec] {
        &self.variables
    }

    /// 约束快照 / Constraint snapshot
    pub fn constraints(&self) -> &[Csp1dMilpConstraintSpec] {
        &self.constraints
    }

    /// 目标快照 / Objective snapshot
    pub fn objective(&self) -> &[(String, f64)] {
        &self.objective
    }

    /// 状态 / Status
    pub fn status(&self) -> Csp1dMilpCompatibilityStatus {
        self.status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(name: &str) -> Csp1dColumnLifecycleRecord {
        Csp1dColumnLifecycleRecord {
            name: name.into(),
            coefficients: vec![1.0],
            reduced_cost: 0.0,
        }
    }

    #[test]
    fn empty_registration_fails_without_mutating_existing_state() {
        let mut lifecycle = Csp1dColumnGenerationLifecycle::new(2);
        lifecycle.register(vec![column("a")]).unwrap();
        lifecycle.advance_iteration().unwrap();
        assert_eq!(lifecycle.iteration(), 1);
        assert!(lifecycle.register(Vec::new()).is_err());
        assert_eq!(lifecycle.iteration(), 1);
        assert_eq!(lifecycle.active_columns().len(), 1);
    }

    #[test]
    fn registration_resets_counter_and_extends_existing_columns() {
        let mut lifecycle = Csp1dColumnGenerationLifecycle::new(1);
        lifecycle.register(vec![column("a")]).unwrap();
        lifecycle.advance_iteration().unwrap();
        assert!(lifecycle.converged());
        lifecycle.register(vec![column("b")]).unwrap();
        assert_eq!(lifecycle.iteration(), 0);
        assert!(!lifecycle.converged());
        assert_eq!(lifecycle.active_columns().len(), 2);
    }

    #[test]
    fn shadow_prices_keep_first_insertion_order() {
        let mut lifecycle = Csp1dColumnGenerationLifecycle::new(2);
        lifecycle.set_shadow_price("b".into(), 1.0);
        lifecycle.set_shadow_price("a".into(), 2.0);
        lifecycle.set_shadow_price("b".into(), 3.0);
        assert_eq!(
            lifecycle.shadow_prices(),
            &[("b".into(), 3.0), ("a".into(), 2.0)]
        );
    }

    #[test]
    fn removal_uses_names_and_preserves_the_remaining_order() {
        let mut lifecycle = Csp1dColumnGenerationLifecycle::new(2);
        lifecycle
            .register(vec![column("a"), column("b"), column("a")])
            .unwrap();
        lifecycle.remove_columns(&["a".into()]);
        assert_eq!(lifecycle.active_columns(), &[column("b")]);
    }

    #[test]
    fn milp_state_preserves_insertion_and_status_semantics() {
        let mut model = Csp1dMilpModelState::default();
        assert_eq!(model.status(), Csp1dMilpCompatibilityStatus::Infeasible);
        assert!(!model.status().is_acceptable());
        model.set_status(Csp1dMilpCompatibilityStatus::Timeout);
        assert!(model.status().is_acceptable());
        model.set_objective(vec![("b".into(), 2.0), ("a".into(), 1.0)]);
        assert_eq!(model.objective(), &[("b".into(), 2.0), ("a".into(), 1.0)]);
    }
}
