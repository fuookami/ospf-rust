//! 任务编译可行性协议 / Task-compilation feasibility protocols.

use super::summation::{AmountField, RemainingBackend};

/// 映射、集合与属性访问由调用边界提供。 /
/// The calling boundary supplies mapping, set and attribute protocols.
pub trait FeasibilityBackend: RemainingBackend {
    /// 按资源累计的映射 / Mapping of accumulated values by resource.
    type Map;
    /// 容量资源集合 / Set of capacity resources.
    type Set;
    /// 资源集合迭代器 / Iterator over the resource set.
    type Keys: Iterator<Item = Result<Self::Value, Self::Error>>;

    /// 宿主是否逆序清理局部变量 / Whether host frame locals are cleared in reverse order.
    fn reverse_locals_drop(&self) -> bool;
    /// 读取容量记录 / Read capacity records.
    fn capacities(&self, context: &Self::Context) -> Result<Self::Sequence, Self::Error>;
    /// 读取判断精度 / Read the comparison precision.
    fn precision(&self, context: &Self::Context) -> Result<Self::Value, Self::Error>;
    /// 创建空映射 / Create an empty mapping.
    fn map(&self) -> Result<Self::Map, Self::Error>;
    /// 保留调用方的缺省值 / Read a mapping with the caller's default.
    fn map_get(
        &self,
        map: &Self::Map,
        key: &Self::Value,
        default: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 更新累计值 / Store an accumulated value.
    fn map_set(
        &self,
        map: &Self::Map,
        key: &Self::Value,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 创建空集合 / Create an empty set.
    fn set(&self) -> Result<Self::Set, Self::Error>;
    /// 向集合添加资源 / Insert a resource into the set.
    fn set_add(&self, set: &Self::Set, key: &Self::Value) -> Result<(), Self::Error>;
    /// 保持集合的原迭代顺序 / Iterate in the set's own order.
    fn set_keys(&self, set: &Self::Set) -> Result<Self::Keys, Self::Error>;
    /// 判断调用方空值的对象身份 / Test identity with the caller's null object.
    fn is_none(&self, value: &Self::Value) -> bool;
}

enum LoadLocal<B: FeasibilityBackend> {
    Record(B::Item),
    Total(B::Value),
}

/// 保留旧上下文的资源累计、集合遍历与短路顺序。 /
/// Preserve resource accumulation, set iteration and short-circuit order of the legacy context.
pub fn is_feasible<B: FeasibilityBackend>(
    backend: &B,
    context: &B::Context,
) -> Result<bool, B::Error> {
    let mut capacities = None;
    let mut capacity_totals = None;
    let mut last_capacity = None;
    let mut key = None;
    let mut load_totals = None;
    let mut last_load: Option<LoadLocal<B>> = None;
    let mut resources = None;
    let mut last_resource = None;
    let mut last_total_capacity = None;

    let outcome = (|| {
        let capacities = capacities.insert(backend.capacities(context)?);
        let capacity_totals = capacity_totals.insert(backend.map()?);
        let zero = backend.zero()?;
        for capacity in backend.items(capacities)? {
            let capacity = last_capacity.insert(capacity?);
            let key = key.insert(backend.resource(capacity, false)?);
            if !backend.is_none(key) {
                let previous = backend.map_get(capacity_totals, key, &zero)?;
                let amount = backend.amount(capacity, AmountField::Capacity, false)?;
                let total = backend.add(&previous, &amount)?;
                backend.map_set(capacity_totals, key, &total)?;
            }
        }

        let load_totals = load_totals.insert(backend.map()?);
        let loads = backend.loads(context)?;
        for load in backend.items(&loads)? {
            let LoadLocal::Record(load) = last_load.insert(LoadLocal::Record(load?)) else {
                unreachable!()
            };
            let key = key.insert(backend.resource(load, false)?);
            if !backend.is_none(key) {
                let previous = backend.map_get(load_totals, key, &zero)?;
                let amount = backend.amount(load, AmountField::Load, false)?;
                let total = backend.add(&previous, &amount)?;
                backend.map_set(load_totals, key, &total)?;
            }
        }
        drop(loads);

        let set = backend.set()?;
        let mut set_capacity = None;
        for capacity in backend.items(capacities)? {
            let capacity = set_capacity.insert(capacity?);
            backend.set_add(&set, &backend.resource(capacity, true)?)?;
        }
        drop(set_capacity);
        let resources = resources.insert(set);

        for resource in backend.set_keys(resources)? {
            let resource = last_resource.insert(resource?);
            let capacity =
                last_total_capacity.insert(backend.map_get(capacity_totals, resource, &zero)?);
            let LoadLocal::Total(load) = last_load.insert(LoadLocal::Total(backend.map_get(
                load_totals,
                resource,
                &zero,
            )?)) else {
                unreachable!()
            };
            let precision = backend.precision(context)?;
            let bound = backend.add(capacity, &precision)?;
            let exceeds = backend.greater(load, &bound)?;
            if backend.truth(&exceeds)? {
                return Ok(false);
            }
        }
        Ok(true)
    })();

    // 清理顺序影响用户析构回调。 / Cleanup order affects user destructor callbacks.
    if backend.reverse_locals_drop() {
        drop(last_total_capacity);
        drop(last_resource);
        drop(resources);
        drop(last_load);
        drop(load_totals);
        drop(key);
        drop(last_capacity);
        drop(capacity_totals);
        drop(capacities);
    } else {
        drop(capacities);
        drop(capacity_totals);
        drop(last_capacity);
        drop(key);
        drop(load_totals);
        drop(last_load);
        drop(resources);
        drop(last_resource);
        drop(last_total_capacity);
    }
    outcome
}
