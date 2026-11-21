//! Python 兼容的 CSP1D 生产值语义 / Python-compatible CSP1D produce value semantics
//!
//! 本模块承接旧 Python 生产记录、聚合、模型上下文和管线中的判断与计算。
//! This module owns the predicates and calculations from the former Python
//! production records, aggregations, model context and pipelines.

use std::collections::BTreeSet;

use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use ospf_rust_framework::python_sum::{PythonSum, PythonSumBackend, PythonSumNanPolicy};

use crate::application::bare_optimization::{first_shadow_price, stable_shadow_prices};
use crate::{Csp1dError, Csp1dResult};

/// 生产记录快照 / Production-record snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dProduceRecord {
    /// 产品标识 / Product identifier
    pub product_key: String,
    /// 材料标识 / Material identifier
    pub material_key: String,
    /// 机器标识 / Machine identifier
    pub machine_key: String,
    /// 任意精度生产数量 / Arbitrary-precision production quantity
    pub quantity: BigInt,
    /// 使用长度 / Used length
    pub length: f64,
    /// 切割方案标识 / Cutting-plan identifier
    pub cutting_plan_key: String,
}

impl BareCsp1dProduceRecord {
    /// 判断记录是否有效 / Whether the record is valid
    pub fn is_valid(&self) -> bool {
        !self.product_key.is_empty()
            && !self.material_key.is_empty()
            && !self.machine_key.is_empty()
            && self.quantity > BigInt::zero()
    }

    /// 计算使用长度乘以任意精度数量 / Calculate used length times arbitrary-precision quantity
    pub fn total_length(&self) -> Csp1dResult<f64> {
        Ok(self.length * bare_integer_to_f64(&self.quantity)?)
    }
}

/// 生产有效性判断需要的宿主协议。 / Host protocols needed for production validity.
pub trait ProduceValidityHost {
    /// 当前调用中的宿主对象。 / Host object within the current call.
    type Object;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 按当前作用域解析 bool。 / Resolve bool in the current scope.
    fn resolve_bool(&self) -> Result<Self::Object, Self::Error>;
    /// 读取对象属性。 / Read an object attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用单参数函数。 / Call a function with one argument.
    fn call_one(
        &self,
        callable: Self::Object,
        argument: Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 判断宿主对象的真值。 / Evaluate a host object's truth value.
    fn truth(&self, object: &Self::Object) -> Result<bool, Self::Error>;
    /// 保留数量与零比较的原始结果。 / Preserve the original result of quantity > zero.
    fn greater_than_zero(&self, quantity: &Self::Object) -> Result<Self::Object, Self::Error>;
}

/// 按宿主协议和短路顺序判断生产记录有效性。 /
/// Validate a production record with host protocols and short-circuit order.
pub fn produce_is_valid_with_host<H: ProduceValidityHost>(
    host: &H,
    record: &H::Object,
) -> Result<H::Object, H::Error> {
    for field in ["product_key", "material_key", "machine_key"] {
        let result = {
            let callable = host.resolve_bool()?;
            let value = host.attr(record, field)?;
            host.call_one(callable, value)?
        };
        if !host.truth(&result)? {
            return Ok(result);
        }
    }
    let quantity = host.attr(record, "quantity")?;
    host.greater_than_zero(&quantity)
}

/// 校验已读取的生产值，保留宿主短路与比较协议。 /
/// Validate already-read production values with host short-circuit and comparison protocols.
pub fn produce_values_are_valid_with<T, R, E>(
    keys: [&T; 3],
    quantity: &T,
    truth: impl Fn(&T) -> Result<bool, E>,
    false_value: impl FnOnce() -> R,
    greater_than_zero: impl FnOnce(&T) -> Result<R, E>,
) -> Result<R, E> {
    for key in keys {
        if !truth(key)? {
            return Ok(false_value());
        }
    }
    greater_than_zero(quantity)
}

/// 通过既有数值协议计算生产总长度 / Calculate production total length through the existing numeric protocol
///
/// 领域层固定“长度 × 数量”的运算顺序；传输层只提供具体数值协议。
/// The domain layer fixes the "length × quantity" order; the transport layer
/// supplies only the concrete numeric protocol.
pub fn production_total_length_with<L, Q, O, E>(
    length: &L,
    quantity: &Q,
    multiply: impl FnOnce(&L, &Q) -> Result<O, E>,
) -> Result<O, E> {
    multiply(length, quantity)
}

/// 生产聚合计 / Production aggregation metrics
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareCsp1dProduceAggregationMetrics {
    /// 所有生产数量之和 / Sum of all production quantities
    pub total_quantity: BigInt,
    /// 不同产品种类数 / Number of distinct product types
    pub product_count: usize,
}

/// 计算生产聚合指标 / Calculate production-aggregation metrics
pub fn aggregate_production_records(
    productions: &[BareCsp1dProduceRecord],
) -> BareCsp1dProduceAggregationMetrics {
    let total_quantity = productions
        .iter()
        .map(|production| &production.quantity)
        .fold(BigInt::zero(), |total, quantity| total + quantity);
    let product_keys = productions
        .iter()
        .map(|production| production.product_key.as_str())
        .collect::<BTreeSet<_>>();
    BareCsp1dProduceAggregationMetrics {
        total_quantity,
        product_count: product_keys.len(),
    }
}

/// 聚合所需的宿主对象、集合和数值协议。 /
/// Host object, set and numeric protocols needed by produce aggregation.
pub trait ProduceAggregationHost: PythonSumBackend<Self::Object, Self::Error> {
    /// 当前调用中的宿主对象。 / Host object within the current call.
    type Object: Clone;
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 解析模块或内建名称。 / Resolve a module or builtin name.
    fn name(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 读取对象属性。 / Read an object attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 创建迭代器。 / Create an iterator.
    fn iter(&self, object: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 获取下一项。 / Obtain the next item.
    fn next(&self, iterator: &Self::Object) -> Result<Option<Self::Object>, Self::Error>;
    /// 调用单参数函数。 / Call a function with one argument.
    fn call_one(
        &self,
        callable: &Self::Object,
        argument: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 创建空的宿主内建集合。 / Create an empty host builtin set.
    fn empty_set(&self) -> Result<Self::Object, Self::Error>;
    /// 插入集合并使用宿主哈希和相等协议。 / Insert using host hash and equality protocols.
    fn set_add(&self, set: &Self::Object, value: &Self::Object) -> Result<(), Self::Error>;
    /// 创建惰性数量生成器。 / Create a lazy quantity generator.
    fn quantity_generator(&self, iterator: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 判断是否为原始内建求和函数。 / Check whether this is the original builtin sum.
    fn builtin_sum(&self, callable: &Self::Object) -> bool;
    /// 探测该内建函数的 NaN 载荷选择。 / Probe NaN payload selection in the builtin sum.
    fn nan_policy(&self, callable: &Self::Object) -> Result<PythonSumNanPolicy, Self::Error>;
    /// 判断是否使用 3.14 起的求和规则。 / Whether to use summation rules from 3.14.
    fn modern_sum(&self) -> bool;
}

/// 获取下一项数量，并在读取属性前保留当前记录。 /
/// Obtain the next quantity, retaining the current record before reading its attribute.
pub fn next_production_quantity_with_host<H: ProduceAggregationHost>(
    host: &H,
    iterator: &H::Object,
    retain: impl FnOnce(&H::Object),
) -> Result<Option<H::Object>, H::Error> {
    let Some(production) = host.next(iterator)? else {
        return Ok(None);
    };
    retain(&production);
    host.attr(&production, "quantity").map(Some)
}

/// 使用惰性宿主数值协议计算生产总量。 /
/// Sum production quantities with lazy host numeric protocols.
pub fn production_total_quantity_with_host<H: ProduceAggregationHost>(
    host: &H,
    namespace: &H::Object,
    aggregation: &H::Object,
) -> Result<H::Object, H::Error> {
    let sum = host.name(namespace, "sum")?;
    let productions = host.attr(aggregation, "productions")?;
    let iterator = host.iter(&productions)?;
    drop(productions);
    let quantities = host.quantity_generator(&iterator)?;
    if !host.builtin_sum(&sum) {
        return host.call_one(&sum, &quantities);
    }
    let nan_policy = host.nan_policy(&sum)?;
    let iterator = host.iter(&quantities)?;
    let mut state = PythonSum::new();
    while let Some(value) = host.next(&iterator)? {
        state = state.add_with_nan_policy(host, &value, host.modern_sum(), nan_policy)?;
    }
    state.finish(host)
}

/// 使用宿主集合协议统计不同产品。 /
/// Count distinct products using host set protocols.
pub fn production_product_count_with_host<H: ProduceAggregationHost>(
    host: &H,
    namespace: &H::Object,
    aggregation: &H::Object,
) -> Result<H::Object, H::Error> {
    let len = host.name(namespace, "len")?;
    let keys = host.empty_set()?;
    let productions = host.attr(aggregation, "productions")?;
    let iterator = host.iter(&productions)?;
    drop(productions);
    let mut current = None;
    while let Some(production) = host.next(&iterator)? {
        current = Some(production);
        if let Some(production) = &current {
            let key = host.attr(production, "product_key")?;
            host.set_add(&keys, &key)?;
        }
    }
    drop(iterator);
    drop(current);
    host.call_one(&len, &keys)
}

/// 模型上下文的影子价格快照 / Shadow-price snapshot for a model context
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BareCsp1dModelContextShadowPrices {
    /// 按约束名稳定排序的价格 / Prices stably sorted by constraint name
    pub prices: Vec<(String, f64)>,
}

impl BareCsp1dModelContextShadowPrices {
    /// 从 Python 字典项构建快照 / Build a snapshot from Python dictionary items
    pub fn from_prices(prices: Vec<(String, f64)>) -> Self {
        Self {
            prices: stable_shadow_prices(prices),
        }
    }

    /// 返回首个同名约束的价格 / Return the first price with the requested name
    pub fn get(&self, constraint_name: &str) -> f64 {
        first_shadow_price(&self.prices, constraint_name)
    }
}

/// 需求约束策略 / Demand-constraint policy
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dDemandConstraintPolicy {
    /// 是否允许缺口；当前公开方法不改变判断 / Whether shortfall is allowed; current public methods do not alter the predicates
    pub allow_shortfall: bool,
    /// 缺口惩罚 / Shortfall penalty
    pub shortfall_penalty: f64,
}

impl Default for BareCsp1dDemandConstraintPolicy {
    fn default() -> Self {
        Self {
            allow_shortfall: false,
            shortfall_penalty: 1_000.0,
        }
    }
}

impl BareCsp1dDemandConstraintPolicy {
    /// 判断供应是否满足需求 / Whether supply satisfies demand
    pub fn is_satisfied(&self, supplied: &BigInt, demanded: &BigInt) -> bool {
        supplied >= demanded
    }

    /// 计算非负需求缺口 / Calculate the non-negative demand shortfall
    pub fn shortfall(&self, supplied: &BigInt, demanded: &BigInt) -> BigInt {
        std::cmp::max(BigInt::zero(), demanded - supplied)
    }

    /// 计算缺口惩罚成本 / Calculate the shortfall penalty cost
    pub fn shortfall_cost(&self, supplied: &BigInt, demanded: &BigInt) -> Csp1dResult<f64> {
        let shortfall = self.shortfall(supplied, demanded);
        Ok(bare_integer_to_f64(&shortfall)? * self.shortfall_penalty)
    }
}

/// 机器约束策略 / Machine-constraint policy
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareCsp1dMachineConstraintPolicy {
    /// 是否强制产能约束 / Whether to enforce capacity
    pub enforce_capacity: bool,
    /// 是否强制兼容性约束 / Whether to enforce compatibility
    pub enforce_compatibility: bool,
}

impl Default for BareCsp1dMachineConstraintPolicy {
    fn default() -> Self {
        Self {
            enforce_capacity: true,
            enforce_compatibility: true,
        }
    }
}

impl BareCsp1dMachineConstraintPolicy {
    /// 判断使用量是否位于产能内 / Whether usage is within capacity
    pub fn is_within_capacity(&self, used: &BigInt, capacity: &BigInt) -> bool {
        !self.enforce_capacity || used <= capacity
    }

    /// 计算非负剩余产能 / Calculate non-negative remaining capacity
    pub fn remaining_capacity(&self, used: &BigInt, capacity: &BigInt) -> BigInt {
        if !self.enforce_capacity {
            return capacity.clone();
        }
        std::cmp::max(BigInt::zero(), capacity - used)
    }

    /// 判断机器与产品是否兼容 / Whether a machine and product are compatible
    pub fn is_compatible(
        &self,
        machine_key: &str,
        product_key: &str,
        compatibility: &[(String, String)],
    ) -> bool {
        !self.enforce_compatibility
            || compatibility
                .iter()
                .any(|(machine, product)| machine == machine_key && product == product_key)
    }
}

/// 材料约束策略 / Material-constraint policy
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareCsp1dMaterialConstraintPolicy {
    /// 是否强制库存约束 / Whether to enforce inventory
    pub enforce_inventory: bool,
    /// 是否允许材料替代 / Whether material substitution is allowed
    pub allow_substitution: bool,
}

impl Default for BareCsp1dMaterialConstraintPolicy {
    fn default() -> Self {
        Self {
            enforce_inventory: true,
            allow_substitution: false,
        }
    }
}

impl BareCsp1dMaterialConstraintPolicy {
    /// 判断使用量是否位于库存内 / Whether usage is within inventory
    pub fn is_within_inventory(&self, used: f64, available: f64) -> bool {
        !self.enforce_inventory || used <= available + 1e-8
    }

    /// 计算非负剩余库存 / Calculate non-negative remaining inventory
    pub fn remaining_inventory(&self, used: f64, available: f64) -> f64 {
        if !self.enforce_inventory {
            return available;
        }
        let remaining = available - used;
        // Python max(0.0, NaN) 保留首个参数。/ Python max(0.0, NaN) retains its first argument.
        if remaining > 0.0 { remaining } else { 0.0 }
    }

    /// 判断材料替代是否允许 / Whether material substitution is allowed
    pub fn can_substitute(
        &self,
        original_material: &str,
        substitute_material: &str,
        substitution_rules: &[(String, String)],
    ) -> bool {
        self.allow_substitution
            && substitution_rules.iter().any(|(original, substitute)| {
                original == original_material && substitute == substitute_material
            })
    }
}

/// 批次最小化策略 / Batch-minimization policy
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dBatchMinimizationPolicy {
    /// 每批次惩罚 / Penalty per batch
    pub batch_penalty: f64,
    /// 每次切换惩罚 / Penalty per setup
    pub setup_penalty: f64,
}

impl Default for BareCsp1dBatchMinimizationPolicy {
    fn default() -> Self {
        Self {
            batch_penalty: 1.0,
            setup_penalty: 0.5,
        }
    }
}

impl BareCsp1dBatchMinimizationPolicy {
    /// 计算批次成本 / Calculate batch cost
    pub fn batch_cost(&self, batch_count: &BigInt) -> Csp1dResult<f64> {
        Ok(bare_integer_to_f64(batch_count)? * self.batch_penalty)
    }

    /// 计算切换成本 / Calculate setup cost
    pub fn setup_cost(&self, setup_count: &BigInt) -> Csp1dResult<f64> {
        Ok(bare_integer_to_f64(setup_count)? * self.setup_penalty)
    }

    /// 计算总成本 / Calculate total cost
    pub fn total_cost(&self, batch_count: &BigInt, setup_count: &BigInt) -> Csp1dResult<f64> {
        Ok(self.batch_cost(batch_count)? + self.setup_cost(setup_count)?)
    }
}

/// Rust 唯一持有的生产上下文状态 / Produce-context state uniquely owned by Rust
#[derive(Debug)]
pub struct BareCsp1dProduceContextState<Problem, Plan, Prices> {
    /// 问题定义对象 / Problem-definition object
    pub problem: Problem,
    plans: Vec<Plan>,
    shadow_prices: Prices,
}

impl<Problem, Plan, Prices> BareCsp1dProduceContextState<Problem, Plan, Prices> {
    /// 创建生产上下文状态 / Create produce-context state
    pub fn new(problem: Problem, shadow_prices: Prices) -> Self {
        Self {
            problem,
            plans: Vec::new(),
            shadow_prices,
        }
    }

    /// 按输入顺序追加方案 / Append plans in input order
    pub fn add_plans(&mut self, plans: impl IntoIterator<Item = Plan>) {
        self.plans.extend(plans);
    }

    /// 按零基索引移除方案并返回被移除项 / Remove plans by zero-based index and return removed items
    pub fn remove_plans(&mut self, indices: &[BigInt]) -> Vec<Plan> {
        let excluded = indices.iter().cloned().collect::<BTreeSet<_>>();
        let mut retained = Vec::with_capacity(self.plans.len());
        let mut removed = Vec::new();
        for (index, plan) in std::mem::take(&mut self.plans).into_iter().enumerate() {
            if excluded.contains(&BigInt::from(index)) {
                removed.push(plan);
            } else {
                retained.push(plan);
            }
        }
        self.plans = retained;
        removed
    }

    /// 返回方案引用 / Return plan references
    pub fn plans(&self) -> &[Plan] {
        &self.plans
    }

    /// 替换影子价格对象 / Replace the shadow-price object
    pub fn set_shadow_prices(&mut self, shadow_prices: Prices) {
        self.shadow_prices = shadow_prices;
    }

    /// 返回影子价格对象引用 / Return the shadow-price object reference
    pub fn shadow_prices(&self) -> &Prices {
        &self.shadow_prices
    }
}

fn bare_integer_to_f64(value: &BigInt) -> Csp1dResult<f64> {
    let converted = value
        .to_f64()
        .ok_or_else(|| Csp1dError::IntegerFloatOverflow {
            message: format!("integer {value} cannot be converted to a finite f64"),
        })?;
    if converted.is_finite() {
        Ok(converted)
    } else {
        Err(Csp1dError::IntegerFloatOverflow {
            message: format!("integer {value} cannot be converted to a finite f64"),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;

    struct ValidityHost {
        events: RefCell<Vec<String>>,
        stop: &'static str,
    }

    impl ProduceValidityHost for ValidityHost {
        type Object = String;
        type Error = ();

        fn resolve_bool(&self) -> Result<String, ()> {
            self.events.borrow_mut().push("resolve:bool".into());
            Ok("bool".into())
        }

        fn attr(&self, _: &String, name: &str) -> Result<String, ()> {
            self.events.borrow_mut().push(format!("attr:{name}"));
            Ok(name.into())
        }

        fn call_one(&self, _: String, argument: String) -> Result<String, ()> {
            self.events.borrow_mut().push(format!("call:{argument}"));
            Ok(argument)
        }

        fn truth(&self, object: &String) -> Result<bool, ()> {
            self.events.borrow_mut().push(format!("truth:{object}"));
            Ok(object != self.stop)
        }

        fn greater_than_zero(&self, quantity: &String) -> Result<String, ()> {
            self.events.borrow_mut().push(format!("gt:{quantity}"));
            Ok("comparison".into())
        }
    }

    #[test]
    fn produce_validity_resolves_each_bool_and_short_circuits_host_calls() {
        let host = ValidityHost {
            events: RefCell::new(Vec::new()),
            stop: "material_key",
        };
        assert_eq!(
            produce_is_valid_with_host(&host, &"record".into()),
            Ok("material_key".into())
        );
        assert_eq!(
            *host.events.borrow(),
            [
                "resolve:bool",
                "attr:product_key",
                "call:product_key",
                "truth:product_key",
                "resolve:bool",
                "attr:material_key",
                "call:material_key",
                "truth:material_key",
            ]
        );
        host.events.borrow_mut().clear();
        let complete = ValidityHost { stop: "", ..host };
        assert_eq!(
            produce_is_valid_with_host(&complete, &"record".into()),
            Ok("comparison".into())
        );
        assert_eq!(
            &complete.events.borrow()[8..],
            [
                "resolve:bool",
                "attr:machine_key",
                "call:machine_key",
                "truth:machine_key",
                "attr:quantity",
                "gt:quantity",
            ]
        );
    }

    #[test]
    fn produce_value_validity_stops_before_quantity_comparison() {
        let seen = RefCell::new(Vec::new());
        let keys = ["product", "", "machine"];
        let result: Result<&str, ()> = produce_values_are_valid_with(
            [&keys[0], &keys[1], &keys[2]],
            &"quantity",
            |key| {
                seen.borrow_mut().push(*key);
                Ok(!key.is_empty())
            },
            || "false",
            |_| panic!("quantity must not be compared"),
        );
        assert_eq!(result, Ok("false"));
        assert_eq!(*seen.borrow(), ["product", ""]);
    }

    struct AggregationHost {
        events: RefCell<Vec<String>>,
        values: RefCell<VecDeque<String>>,
        builtin: bool,
    }

    impl AggregationHost {
        fn new(values: &[&str], builtin: bool) -> Self {
            Self {
                events: RefCell::new(Vec::new()),
                values: RefCell::new(values.iter().map(|value| (*value).into()).collect()),
                builtin,
            }
        }

        fn event(&self, value: impl Into<String>) {
            self.events.borrow_mut().push(value.into());
        }
    }

    impl PythonSumBackend<String, ()> for AggregationHost {
        fn exact_integer(&self, value: &String) -> Result<Option<isize>, ()> {
            Ok(value.parse().ok())
        }
        fn integer_for_float(&self, _: &String) -> Result<Option<isize>, ()> {
            Ok(None)
        }
        fn integer_as_float(&self, _: &String) -> Result<Option<f64>, ()> {
            Ok(None)
        }
        fn exact_float(&self, _: &String) -> Result<Option<f64>, ()> {
            Ok(None)
        }
        fn float_for_complex(&self, _: &String) -> Result<Option<f64>, ()> {
            Ok(None)
        }
        fn exact_complex(&self, _: &String) -> Result<Option<(f64, f64)>, ()> {
            Ok(None)
        }
        fn integer(&self, value: isize) -> Result<String, ()> {
            Ok(value.to_string())
        }
        fn float(&self, _: f64) -> Result<String, ()> {
            unreachable!()
        }
        fn complex(&self, _: f64, _: f64) -> Result<String, ()> {
            unreachable!()
        }
        fn add(&self, _: &String, _: &String) -> Result<String, ()> {
            unreachable!()
        }
    }

    impl ProduceAggregationHost for AggregationHost {
        type Object = String;
        type Error = ();

        fn name(&self, _: &String, name: &str) -> Result<String, ()> {
            self.event(format!("name:{name}"));
            Ok(name.into())
        }
        fn attr(&self, object: &String, name: &str) -> Result<String, ()> {
            self.event(format!("attr:{object}:{name}"));
            Ok(if name == "productions" {
                "productions".into()
            } else {
                object.clone()
            })
        }
        fn iter(&self, object: &String) -> Result<String, ()> {
            self.event(format!("iter:{object}"));
            Ok(object.clone())
        }
        fn next(&self, iterator: &String) -> Result<Option<String>, ()> {
            self.event(format!("next:{iterator}"));
            Ok(self.values.borrow_mut().pop_front())
        }
        fn call_one(&self, callable: &String, argument: &String) -> Result<String, ()> {
            self.event(format!("call:{callable}:{argument}"));
            Ok("sentinel".into())
        }
        fn empty_set(&self) -> Result<String, ()> {
            self.event("set");
            Ok("keys".into())
        }
        fn set_add(&self, _: &String, value: &String) -> Result<(), ()> {
            self.event(format!("add:{value}"));
            Ok(())
        }
        fn quantity_generator(&self, _: &String) -> Result<String, ()> {
            self.event("generator");
            Ok("values".into())
        }
        fn builtin_sum(&self, _: &String) -> bool {
            self.builtin
        }
        fn nan_policy(&self, _: &String) -> Result<PythonSumNanPolicy, ()> {
            Ok(PythonSumNanPolicy::default())
        }
        fn modern_sum(&self) -> bool {
            false
        }
    }

    #[test]
    fn produce_aggregation_controls_host_order_and_lazy_sum() {
        let namespace = "namespace".into();
        let aggregation = "aggregate".into();
        let custom = AggregationHost::new(&["3", "4"], false);
        assert_eq!(
            production_total_quantity_with_host(&custom, &namespace, &aggregation),
            Ok("sentinel".into())
        );
        assert_eq!(
            *custom.events.borrow(),
            [
                "name:sum",
                "attr:aggregate:productions",
                "iter:productions",
                "generator",
                "call:sum:values"
            ]
        );
        assert_eq!(custom.values.borrow().len(), 2);

        let builtin = AggregationHost::new(&["3", "4"], true);
        assert_eq!(
            production_total_quantity_with_host(&builtin, &namespace, &aggregation),
            Ok("7".into())
        );

        let products = AggregationHost::new(&["first", "second"], false);
        assert_eq!(
            production_product_count_with_host(&products, &namespace, &aggregation),
            Ok("sentinel".into())
        );
        assert_eq!(
            *products.events.borrow(),
            [
                "name:len",
                "set",
                "attr:aggregate:productions",
                "iter:productions",
                "next:productions",
                "attr:first:product_key",
                "add:first",
                "next:productions",
                "attr:second:product_key",
                "add:second",
                "next:productions",
                "call:len:keys"
            ]
        );
    }

    fn record(
        product: &str,
        material: &str,
        machine: &str,
        quantity: i64,
    ) -> BareCsp1dProduceRecord {
        BareCsp1dProduceRecord {
            product_key: product.into(),
            material_key: material.into(),
            machine_key: machine.into(),
            quantity: quantity.into(),
            length: 0.0,
            cutting_plan_key: String::new(),
        }
    }

    #[test]
    fn produce_validation_and_aggregation_keep_big_integers_and_distinct_products() {
        let wide = BigInt::from(1) << 2_000usize;
        let records = vec![
            BareCsp1dProduceRecord {
                quantity: wide.clone(),
                ..record("A", "M", "C", 1)
            },
            record("A", "M", "C", 2),
            record("", "M", "C", 3),
            record("B", "M", "", 4),
            record("C", "M", "C", 0),
        ];

        assert!(records[0].is_valid());
        assert!(!records[2].is_valid());
        assert!(!records[3].is_valid());
        assert!(!records[4].is_valid());
        let metrics = aggregate_production_records(&records);
        assert_eq!(metrics.total_quantity, &wide + 9);
        assert_eq!(metrics.product_count, 4);
    }

    #[test]
    fn production_total_length_preserves_float_edges_and_overflow() {
        let mut production = record("A", "M", "C", 3);
        production.length = 200.0;
        assert_eq!(production.total_length().unwrap(), 600.0);

        production.length = f64::NAN;
        assert!(production.total_length().unwrap().is_nan());

        production.length = f64::INFINITY;
        production.quantity = BigInt::from(0);
        assert!(production.total_length().unwrap().is_nan());

        production.length = -0.0;
        production.quantity = BigInt::from(3);
        assert!(production.total_length().unwrap().is_sign_negative());

        production.length = 2.0;
        production.quantity = BigInt::from(1) << 2_000usize;
        assert!(matches!(
            production.total_length(),
            Err(Csp1dError::IntegerFloatOverflow { .. })
        ));
    }

    #[test]
    fn model_context_sorts_string_keys_and_returns_the_first_match() {
        let context = BareCsp1dModelContextShadowPrices::from_prices(vec![
            ("B".into(), 2.0),
            ("A".into(), f64::NAN),
            ("A".into(), 9.0),
            ("中".into(), 4.0),
        ]);

        assert_eq!(context.prices[0].0, "A");
        assert_eq!(context.prices[1].0, "A");
        assert_eq!(context.prices[2].0, "B");
        assert_eq!(context.prices[3].0, "中");
        assert!(context.get("A").is_nan());
        assert_eq!(context.get("missing"), 0.0);
    }

    #[test]
    fn demand_policy_preserves_predicates_floating_values_and_overflow() {
        let policy = BareCsp1dDemandConstraintPolicy::default();
        assert!(policy.is_satisfied(&10.into(), &8.into()));
        assert_eq!(policy.shortfall(&5.into(), &8.into()), 3.into());
        assert_eq!(policy.shortfall(&10.into(), &8.into()), 0.into());

        let negative_zero = BareCsp1dDemandConstraintPolicy {
            shortfall_penalty: -0.0,
            ..policy.clone()
        };
        assert!(
            negative_zero
                .shortfall_cost(&0.into(), &3.into())
                .unwrap()
                .is_sign_negative()
        );

        let huge = BigInt::from(1) << 1_100usize;
        assert!(matches!(
            policy.shortfall_cost(&BigInt::zero(), &huge),
            Err(Csp1dError::IntegerFloatOverflow { .. })
        ));
    }

    #[test]
    fn machine_policy_keeps_big_integer_capacity_and_compatibility() {
        let policy = BareCsp1dMachineConstraintPolicy::default();
        let wide = BigInt::from(1) << 2_000usize;
        assert!(policy.is_within_capacity(&wide, &wide));
        assert_eq!(policy.remaining_capacity(&3.into(), &10.into()), 7.into());
        assert_eq!(policy.remaining_capacity(&15.into(), &10.into()), 0.into());
        let rules = vec![("M".into(), "P".into())];
        assert!(policy.is_compatible("M", "P", &rules));
        assert!(!policy.is_compatible("M", "Q", &rules));
        assert!(
            BareCsp1dMachineConstraintPolicy {
                enforce_compatibility: false,
                ..policy
            }
            .is_compatible("M", "Q", &[])
        );
    }

    #[test]
    fn material_policy_keeps_nan_infinity_and_substitution_semantics() {
        let policy = BareCsp1dMaterialConstraintPolicy::default();
        assert!(policy.is_within_inventory(10.0 + 1e-9, 10.0));
        assert!(!policy.is_within_inventory(f64::NAN, 10.0));
        assert_eq!(policy.remaining_inventory(f64::NAN, 1.0), 0.0);
        assert_eq!(policy.remaining_inventory(1.0, f64::NAN), 0.0);
        assert_eq!(
            policy.remaining_inventory(f64::NEG_INFINITY, 1.0),
            f64::INFINITY
        );
        assert_eq!(
            policy.remaining_inventory(1.0, f64::INFINITY),
            f64::INFINITY
        );

        let rules = vec![("A".into(), "B".into())];
        assert!(!policy.can_substitute("A", "B", &rules));
        assert!(
            BareCsp1dMaterialConstraintPolicy {
                allow_substitution: true,
                ..policy
            }
            .can_substitute("A", "B", &rules)
        );
    }

    #[test]
    fn batch_policy_preserves_float_rounding_and_overflow() {
        let policy = BareCsp1dBatchMinimizationPolicy::default();
        assert_eq!(policy.batch_cost(&3.into()).unwrap(), 3.0);
        assert_eq!(policy.setup_cost(&4.into()).unwrap(), 2.0);
        assert_eq!(policy.total_cost(&3.into(), &4.into()).unwrap(), 5.0);
        let huge = BigInt::from(1) << 1_100usize;
        assert!(matches!(
            policy.batch_cost(&huge),
            Err(Csp1dError::IntegerFloatOverflow { .. })
        ));
    }

    #[test]
    fn context_state_owns_order_replacement_and_removal() {
        let mut context = BareCsp1dProduceContextState::new("problem", "prices");
        context.add_plans(["first", "second", "third"]);
        context.add_plans(["fourth"]);
        let removed = context.remove_plans(&[1.into(), 3.into()]);
        assert_eq!(removed, vec!["second", "fourth"]);
        assert_eq!(context.plans(), ["first", "third"]);
        context.set_shadow_prices("updated");
        assert_eq!(context.shadow_prices(), &"updated");

        let removed = context.remove_plans(&[(-1).into(), BigInt::from(1) << 100usize]);
        assert!(removed.is_empty());
        assert_eq!(context.plans(), ["first", "third"]);
    }
}
