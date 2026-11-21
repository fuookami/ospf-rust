//! 生产容量目标的宿主对象协议 / Host-object protocols for produce-volume objectives.

use super::batch_objective_protocol::ProduceObjectiveBackend;
use super::usage_objective_protocol::UsageObjectiveBackend;
use crate::domain::task_compilation::context_model::ContextModelBackend;
use crate::domain::task_compilation::summation::{
    ResourceSumAdapter, ResourceSumBackend, SumState,
};

/// 节省计算的宿主对象及数值协议 / Host-object and numeric protocols for savings.
pub trait VolumeSavingsBackend:
    ContextModelBackend
    + ResourceSumBackend<
        Value = <Self as ContextModelBackend>::Object,
        Error = <Self as ContextModelBackend>::Error,
    >
{
    /// 按调用帧解析全局名称 / Resolve a global name using the calling frame.
    fn savings_global(
        &self,
        namespace: &Self::Object,
        name: &str,
    ) -> Result<Self::Object, <Self as ContextModelBackend>::Error>;
    /// 判断是否为原生内建函数 / Identify an unmodified builtin function.
    fn is_builtin(
        &self,
        function: &Self::Object,
        name: &str,
    ) -> Result<bool, <Self as ContextModelBackend>::Error>;
    /// 小于等于并按宿主协议求真 / Compare less-or-equal and evaluate host truth.
    fn less_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<bool, <Self as ContextModelBackend>::Error>;
    /// 大于并按宿主协议求真 / Compare greater-than and evaluate host truth.
    fn greater_than(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<bool, <Self as ContextModelBackend>::Error>;
    /// 除法 / Division.
    fn divide(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, <Self as ContextModelBackend>::Error>;
    /// 减法 / Subtraction.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, <Self as ContextModelBackend>::Error>;
}

fn total<B: VolumeSavingsBackend>(
    backend: &B,
    function: &B::Object,
    values: &B::Object,
) -> Result<B::Object, <B as ContextModelBackend>::Error> {
    if !backend.is_builtin(function, "sum")? {
        return backend.call(function, std::slice::from_ref(values), &[]);
    }
    let mut state = SumState::new();
    let modern = backend.modern_sum();
    for value in backend.iter(values)? {
        state = state.add(&ResourceSumAdapter(backend), &value?, modern)?;
    }
    state.finish(&ResourceSumAdapter(backend))
}

fn total_mapping<B: VolumeSavingsBackend>(
    backend: &B,
    mapping: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, <B as ContextModelBackend>::Error> {
    let function = backend.savings_global(namespace, "sum")?;
    let values_method = backend.attr(mapping, "values")?;
    let values = backend.call(&values_method, &[], &[])?;
    drop(values_method);
    let result = total(backend, &function, &values)?;
    drop(values);
    drop(function);
    Ok(result)
}

fn volume_savings_with_constructor<B: VolumeSavingsBackend>(
    backend: &B,
    original: &B::Object,
    optimized: &B::Object,
    namespace: &B::Object,
    constructor_name: &str,
) -> Result<B::Object, <B as ContextModelBackend>::Error> {
    let original_total = total_mapping(backend, original, namespace)?;
    let optimized_total = total_mapping(backend, optimized, namespace)?;
    let constructor = backend.savings_global(namespace, constructor_name)?;
    let fields = [
        ("original_volume", original_total),
        ("optimized_volume", optimized_total),
    ];
    backend.call(&constructor, &[], &fields)
}

/// 保留求和与构造器回调的生产容量节省结果 / Build produce savings with original callbacks.
pub fn volume_savings<B: VolumeSavingsBackend>(
    backend: &B,
    original: &B::Object,
    optimized: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, <B as ContextModelBackend>::Error> {
    volume_savings_with_constructor(
        backend,
        original,
        optimized,
        namespace,
        "VolumeSavingsResult",
    )
}

/// 构建批次容量节省结果 / Build batch-volume savings.
pub fn batch_volume_savings<B: VolumeSavingsBackend>(
    backend: &B,
    original: &B::Object,
    optimized: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, <B as ContextModelBackend>::Error> {
    volume_savings_with_constructor(
        backend,
        original,
        optimized,
        namespace,
        "BatchVolumeSavingsResult",
    )
}

/// 构建时间窗口容量节省结果 / Build time-window volume savings.
pub fn time_volume_savings<B: VolumeSavingsBackend>(
    backend: &B,
    original: &B::Object,
    optimized: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, <B as ContextModelBackend>::Error> {
    volume_savings_with_constructor(
        backend,
        original,
        optimized,
        namespace,
        "TimeVolumeSavingsResult",
    )
}

/// 按原数值协议计算节省比例 / Calculate savings ratio with original numeric protocols.
pub fn savings_ratio<B: VolumeSavingsBackend>(
    backend: &B,
    result: &B::Object,
    zero: &B::Object,
    one: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, <B as ContextModelBackend>::Error> {
    let original = backend.attr(result, "original_volume")?;
    let nonpositive = backend.less_equal(&original, zero)?;
    drop(original);
    if nonpositive {
        return Ok(zero.clone());
    }
    let maximum = backend.savings_global(namespace, "max")?;
    let optimized = backend.attr(result, "optimized_volume")?;
    let original = backend.attr(result, "original_volume")?;
    let quotient = backend.divide(&optimized, &original)?;
    drop(optimized);
    drop(original);
    let difference = backend.subtract(one, &quotient)?;
    drop(quotient);
    let value = if backend.is_builtin(&maximum, "max")? {
        if backend.greater_than(&difference, zero)? {
            difference
        } else {
            zero.clone()
        }
    } else {
        backend.call(&maximum, &[zero.clone(), difference], &[])?
    };
    drop(maximum);
    Ok(value)
}

struct VolumeLocals<O> {
    reverse: bool,
    weights: Option<O>,
    costs: Option<O>,
    terms: Option<O>,
    key: Option<O>,
    weight: Option<O>,
}

impl<O> Drop for VolumeLocals<O> {
    fn drop(&mut self) {
        // 保留 Python 局部变量的释放次序。 / Preserve Python local-variable release order.
        if self.reverse {
            drop(self.weight.take());
            drop(self.key.take());
            drop(self.terms.take());
            drop(self.costs.take());
            drop(self.weights.take());
            return;
        }
        drop(self.weights.take());
        drop(self.costs.take());
        drop(self.terms.take());
        drop(self.key.take());
        drop(self.weight.take());
    }
}

fn keyed_volume_terms<B: ProduceObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    keys: &B::Object,
    weights: &B::Object,
    fixed_costs: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
    key_field: &str,
    constructor_name: &str,
) -> Result<B::Object, B::Error> {
    let weights = if backend.truth(weights)? {
        weights.clone()
    } else {
        backend.mapping()?
    };
    let costs = if backend.truth(fixed_costs)? {
        fixed_costs.clone()
    } else {
        backend.mapping()?
    };
    let terms = backend.list()?;
    let mut locals = VolumeLocals {
        reverse: backend.reverse_locals_drop(),
        weights: Some(weights),
        costs: Some(costs),
        terms: Some(terms),
        key: None,
        weight: None,
    };
    let mut iterator = backend.iter(keys)?;
    for key in iterator.by_ref() {
        locals.key = Some(key?);
        let key = locals.key.as_ref().expect("key was assigned");
        let get = backend.attr(locals.weights.as_ref().expect("weights exist"), "get")?;
        let default_weight = backend.attr(service, "default_weight")?;
        let weight = backend.call(&get, &[key.clone(), default_weight], &[])?;
        drop(get);
        locals.weight = Some(weight);
        let weight = locals.weight.as_ref().expect("weight was assigned");
        if !backend.greater(weight, zero)? {
            continue;
        }
        let constructor = backend.global(namespace, constructor_name)?;
        let name = backend.attr(service, "_var_name")?;
        let variable = backend.call(&name, std::slice::from_ref(key), &[])?;
        drop(name);
        let get_cost = backend.attr(locals.costs.as_ref().expect("costs exist"), "get")?;
        let cost = backend.call(&get_cost, &[key.clone(), zero.clone()], &[])?;
        drop(get_cost);
        let fields = vec![
            (key_field, key.clone()),
            ("weight", weight.clone()),
            ("variable_name", variable),
            ("fixed_cost", cost),
        ];
        let term = backend.call(&constructor, &[], &fields)?;
        drop(fields);
        drop(constructor);
        backend.append(locals.terms.as_ref().expect("terms exist"), &term)?;
    }
    drop(iterator);
    let tuple = backend.global(namespace, "tuple")?;
    let result = backend.call(
        &tuple,
        std::slice::from_ref(locals.terms.as_ref().expect("terms exist")),
        &[],
    )?;
    drop(tuple);
    drop(locals);
    Ok(result)
}

/// 构建生产容量目标项 / Build production-volume objective terms.
pub fn volume_terms<B: ProduceObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    produce_keys: &B::Object,
    weights: &B::Object,
    fixed_costs: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    keyed_volume_terms(
        backend,
        service,
        produce_keys,
        weights,
        fixed_costs,
        zero,
        namespace,
        "produce_key",
        "VolumeObjectiveTerm",
    )
}

/// 构建批次容量目标项 / Build batch-volume objective terms.
pub fn batch_volume_terms<B: ProduceObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    batch_keys: &B::Object,
    weights: &B::Object,
    fixed_costs: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    keyed_volume_terms(
        backend,
        service,
        batch_keys,
        weights,
        fixed_costs,
        zero,
        namespace,
        "batch_key",
        "BatchVolumeObjectiveTerm",
    )
}

struct TimeVolumeLocals<O> {
    reverse: bool,
    weights: Option<O>,
    costs: Option<O>,
    terms: Option<O>,
    start: Option<O>,
    end: Option<O>,
    key: Option<O>,
    weight: Option<O>,
    capacity: Option<O>,
}

impl<O> Drop for TimeVolumeLocals<O> {
    fn drop(&mut self) {
        // 保留 Python 局部变量的释放次序。 / Preserve Python local-variable release order.
        if self.reverse {
            drop(self.capacity.take());
            drop(self.weight.take());
            drop(self.key.take());
            drop(self.end.take());
            drop(self.start.take());
            drop(self.terms.take());
            drop(self.costs.take());
            drop(self.weights.take());
            return;
        }
        drop(self.weights.take());
        drop(self.costs.take());
        drop(self.terms.take());
        drop(self.start.take());
        drop(self.end.take());
        drop(self.key.take());
        drop(self.weight.take());
        drop(self.capacity.take());
    }
}

/// 构建带正容量过滤的时间窗口容量目标项 / Build time-window volume terms with positive-capacity filtering.
pub fn time_volume_terms<B: UsageObjectiveBackend>(
    backend: &B,
    service: &B::Object,
    windows: &B::Object,
    capacities: &B::Object,
    weights: &B::Object,
    fixed_costs: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let weights = if backend.truth(weights)? {
        weights.clone()
    } else {
        backend.mapping()?
    };
    let costs = if backend.truth(fixed_costs)? {
        fixed_costs.clone()
    } else {
        backend.mapping()?
    };
    let terms = backend.list()?;
    let mut locals = TimeVolumeLocals {
        reverse: backend.reverse_locals_drop(),
        weights: Some(weights),
        costs: Some(costs),
        terms: Some(terms),
        start: None,
        end: None,
        key: None,
        weight: None,
        capacity: None,
    };
    let mut iterator = backend.iter(windows)?;
    for next_window in iterator.by_ref() {
        let [start, end] = backend.unpack_pair(&next_window?)?;
        locals.start = Some(start);
        locals.end = Some(end);
        let start = locals.start.as_ref().expect("start was assigned");
        let end = locals.end.as_ref().expect("end was assigned");
        locals.key = Some(backend.tuple(vec![start.clone(), end.clone()])?);
        let key = locals.key.as_ref().expect("key was assigned");
        let get_weight = backend.attr(locals.weights.as_ref().expect("weights exist"), "get")?;
        let default_weight = backend.attr(service, "default_weight")?;
        let weight = backend.call(&get_weight, &[key.clone(), default_weight], &[])?;
        drop(get_weight);
        locals.weight = Some(weight);
        let get_capacity = backend.attr(capacities, "get")?;
        let capacity = backend.call(&get_capacity, &[key.clone(), zero.clone()], &[])?;
        drop(get_capacity);
        locals.capacity = Some(capacity);
        let weight = locals.weight.as_ref().expect("weight was assigned");
        if !backend.greater(weight, zero)? {
            continue;
        }
        let capacity = locals.capacity.as_ref().expect("capacity was assigned");
        if !backend.greater(capacity, zero)? {
            continue;
        }
        let constructor = backend.global(namespace, "TimeVolumeObjectiveTerm")?;
        let name = backend.attr(service, "_var_name")?;
        let variable = backend.call(
            &name,
            &[],
            &[("window_start", start.clone()), ("window_end", end.clone())],
        )?;
        drop(name);
        let get_cost = backend.attr(locals.costs.as_ref().expect("costs exist"), "get")?;
        let cost = backend.call(&get_cost, &[key.clone(), zero.clone()], &[])?;
        drop(get_cost);
        let fields = [
            ("window_start", start.clone()),
            ("window_end", end.clone()),
            ("weight", weight.clone()),
            ("capacity", capacity.clone()),
            ("variable_name", variable),
            ("fixed_cost", cost),
        ];
        let term = backend.call(&constructor, &[], &fields)?;
        drop(fields);
        drop(constructor);
        backend.append(locals.terms.as_ref().expect("terms exist"), &term)?;
    }
    drop(iterator);
    let tuple = backend.global(namespace, "tuple")?;
    let result = backend.call(
        &tuple,
        std::slice::from_ref(locals.terms.as_ref().expect("terms exist")),
        &[],
    )?;
    drop(tuple);
    drop(locals);
    Ok(result)
}
