//! CSP1D 应用状态生命周期 / CSP1D application-state lifecycle
//!
//! 承接 Python 公共门面此前直接持有的可变业务状态：列生命周期、
//! 影子价格、通用 MILP 模型描述和求解状态。
//! Host mutable business state previously held directly by Python public
//! facades: column lifecycle, shadow prices, generic MILP model descriptions,
//! and solve status.

use std::collections::HashSet;

use super::bare_shadow_price::BareCsp1dShadowPriceLifecycle;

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
    shadow_prices: BareCsp1dShadowPriceLifecycle,
    columns: Vec<Csp1dColumnLifecycleRecord>,
    iteration: i64,
    max_iterations: i64,
    converged: bool,
}

impl Csp1dColumnGenerationLifecycle {
    /// 创建生命周期状态 / Create lifecycle state
    pub fn new(max_iterations: i64) -> Self {
        Self::with_shadow_tolerance(max_iterations, 1e-6)
    }

    /// 指定影子价格容差创建生命周期状态 / Create lifecycle state with a shadow-price tolerance
    pub fn with_shadow_tolerance(max_iterations: i64, shadow_price_tolerance: f64) -> Self {
        Self {
            shadow_prices: BareCsp1dShadowPriceLifecycle::new(shadow_price_tolerance),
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
    pub fn shadow_prices(&self) -> Vec<(String, f64)> {
        self.shadow_prices
            .prices()
            .iter()
            .map(|entry| (entry.product.clone(), entry.price))
            .collect()
    }

    /// 获取单个影子价格 / Get one shadow price
    pub fn shadow_price(&self, product: &str) -> f64 {
        self.shadow_prices.get(product)
    }

    /// 是否包含影子价格产品 / Whether a shadow-price product is present
    pub fn contains_shadow_price(&self, product: &str) -> bool {
        self.shadow_prices.contains(product)
    }

    /// 影子价格数量 / Shadow-price count
    pub fn shadow_price_len(&self) -> usize {
        self.shadow_prices.price_count()
    }

    /// 设置单个影子价格 / Set one shadow price
    pub fn set_shadow_price(&mut self, product: String, price: f64) {
        self.shadow_prices.set(product, price);
    }

    /// 批量更新影子价格 / Update shadow prices in bulk
    pub fn update_shadow_prices(&mut self, prices: Vec<(String, f64)>) {
        self.shadow_prices.update_prices(prices);
    }

    /// 清空影子价格 / Clear shadow prices
    pub fn clear_shadow_prices(&mut self) {
        self.shadow_prices.clear_prices();
    }

    /// 初始化影子价格生命周期 / Initialize the shadow-price lifecycle
    pub fn initialize_shadow_prices(&mut self, products: Vec<String>) {
        self.shadow_prices.initialize(products);
    }

    /// 记录一次影子价格迭代 / Record one shadow-price iteration
    pub fn record_shadow_price_update(&mut self, prices: Vec<(String, f64)>) {
        self.shadow_prices.record_update(prices);
    }

    /// 影子价格历史迭代数 / Shadow-price historical iteration count
    pub fn shadow_price_iteration(&self) -> usize {
        self.shadow_prices.iteration()
    }

    /// 影子价格是否收敛 / Whether the shadow prices have converged
    pub fn shadow_price_converged(&self) -> bool {
        self.shadow_prices.converged()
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

    /// 冻结当前活跃列快照 / Freeze the current active-column snapshot
    pub fn snapshot_solution(&self) -> crate::Csp1dResult<Vec<Csp1dColumnLifecycleRecord>> {
        Ok(self.columns.clone())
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
    fn snapshot_returns_an_independent_order_preserving_copy() {
        let mut lifecycle = Csp1dColumnGenerationLifecycle::new(2);
        lifecycle.register(vec![column("b"), column("a")]).unwrap();

        let extracted = lifecycle.snapshot_solution().unwrap();
        lifecycle.remove_columns(&["b".into()]);

        assert_eq!(extracted, vec![column("b"), column("a")]);
        assert_eq!(lifecycle.active_columns(), &[column("a")]);
    }

    #[test]
    fn shadow_prices_keep_first_insertion_order() {
        let mut lifecycle = Csp1dColumnGenerationLifecycle::new(2);
        lifecycle.set_shadow_price("b".into(), 1.0);
        lifecycle.set_shadow_price("a".into(), 2.0);
        lifecycle.set_shadow_price("b".into(), 3.0);
        assert_eq!(
            lifecycle.shadow_prices(),
            vec![("b".into(), 3.0), ("a".into(), 2.0)]
        );
    }

    #[test]
    fn shadow_price_history_shares_the_column_lifecycle_price_state() {
        let mut lifecycle = Csp1dColumnGenerationLifecycle::with_shadow_tolerance(2, 0.1);
        lifecycle.initialize_shadow_prices(vec!["a".into()]);
        lifecycle.record_shadow_price_update(vec![("a".into(), 1.0)]);
        lifecycle.record_shadow_price_update(vec![("a".into(), 1.001)]);

        assert_eq!(lifecycle.shadow_price("a"), 1.001);
        assert_eq!(lifecycle.shadow_prices(), vec![("a".into(), 1.001)]);
        assert_eq!(lifecycle.shadow_price_iteration(), 2);
        assert!(lifecycle.shadow_price_converged());

        lifecycle.set_shadow_price("b".into(), 2.0);
        assert_eq!(lifecycle.shadow_price_iteration(), 2);
        assert_eq!(
            lifecycle.shadow_prices(),
            vec![("a".into(), 1.001), ("b".into(), 2.0)]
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
