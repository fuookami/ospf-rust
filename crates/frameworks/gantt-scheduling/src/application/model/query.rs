//! 甘特应用模型查询 / Queries for Gantt application models.
//!
//! Rust 负责字段遍历、索引选择、成员判断和结果汇总；宿主对象属性、
//! 序列长度、比较、数值运算及模块级聚合函数通过后端协议接入。
//! Rust owns field traversal, index selection, membership and result aggregation;
//! host attributes, sequence lengths, comparisons, numeric operations and
//! module-level aggregation functions enter through the backend protocol.

use num_bigint::BigInt;

use crate::domain::bunch_compilation::SolutionAnalysisBackend;

/// 应用模型查询所需的扩展宿主协议 / Extended host protocol required by application-model queries.
pub trait ApplicationModelQueryBackend: SolutionAnalysisBackend {
    /// 读取查询字段；空名称表示对象本身，`@n` 表示宿主序列索引。
    ///
    /// Read a query field; an empty name denotes the object itself and `@n`
    /// denotes a host-sequence index.
    fn field(&self, object: &Self::Object, field: &str) -> Result<Self::Object, Self::Error>;
    /// 使用宿主长度协议读取序列长度 / Read a sequence length using the host protocol.
    fn length(&self, value: &Self::Object) -> Result<usize, Self::Error>;
    /// 使用宿主相等比较协议 / Compare equality using the host protocol.
    fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 使用宿主不等比较协议并保留结果对象 / Compare inequality and preserve the host result.
    fn not_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 使用宿主小于等于比较协议 / Compare less-than-or-equal using the host protocol.
    fn less_or_equal(&self, left: &Self::Object, right: &Self::Object)
    -> Result<bool, Self::Error>;
    /// 使用宿主大于等于比较并保留结果对象 / Compare greater-or-equal and preserve the host result.
    fn greater_or_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 使用宿主大于比较并保留结果对象 / Compare greater-than and preserve the host result.
    fn greater_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 使用宿主小于比较并保留结果对象 / Compare less-than and preserve the host result.
    fn less_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 使用宿主一元负号协议 / Apply the host unary-negation protocol.
    fn negative(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 使用宿主容器成员协议 / Test membership using the host container protocol.
    fn contains(&self, container: &Self::Object, value: &Self::Object)
    -> Result<bool, Self::Error>;
}

fn first_index<T, E, F>(
    items: impl IntoIterator<Item = Result<T, E>>,
    matches: F,
) -> Result<Option<usize>, E>
where
    F: Fn(&T) -> Result<bool, E>,
{
    for (index, item) in items.into_iter().enumerate() {
        let item = item?;
        if matches(&item)? {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

fn matching_indices<T, E, F>(
    items: impl IntoIterator<Item = Result<T, E>>,
    matches: F,
) -> Result<Vec<usize>, E>
where
    F: Fn(&T) -> Result<bool, E>,
{
    let mut result = Vec::new();
    for (index, item) in items.into_iter().enumerate() {
        let item = item?;
        if matches(&item)? {
            result.push(index);
        }
    }
    Ok(result)
}

fn nonmatching_indices<T, E, F>(
    items: impl IntoIterator<Item = Result<T, E>>,
    matches: F,
) -> Result<Vec<usize>, E>
where
    F: Fn(&T) -> Result<bool, E>,
{
    let mut result = Vec::new();
    for (index, item) in items.into_iter().enumerate() {
        let item = item?;
        if !matches(&item)? {
            result.push(index);
        }
    }
    Ok(result)
}

fn call_global<B: ApplicationModelQueryBackend>(
    backend: &B,
    namespace: &B::Object,
    name: &str,
    values: &B::Object,
) -> Result<B::Object, B::Error> {
    let callable = backend.global(namespace, name)?;
    backend.call(&callable, std::slice::from_ref(values), &[])
}

fn attribute_values<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
) -> Result<(B::Object, usize), B::Error> {
    let mut values = Vec::new();
    let mut previous = None;
    for item in backend.iter(sequence)? {
        let item = previous.insert(item.map_err(|error| backend.generator_body_error(error))?);
        values.push(
            backend
                .field(item, field)
                .map_err(|error| backend.generator_body_error(error))?,
        );
    }
    let length = values.len();
    Ok((backend.tuple(values)?, length))
}

/// 读取对象长度 / Read an object length.
pub fn length<B: ApplicationModelQueryBackend>(
    backend: &B,
    value: &B::Object,
) -> Result<usize, B::Error> {
    backend.length(value)
}

/// 读取对象字段长度 / Read the length of an object field.
pub fn attribute_length<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    field: &str,
) -> Result<usize, B::Error> {
    let value = backend.field(object, field)?;
    backend.length(&value)
}

/// 按原顺序读取字段并通过宿主 tuple 协议构造快照。
///
/// Read fields in their original order and construct a snapshot through the
/// host tuple protocol.
pub fn attribute_tuple<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let (values, _) = attribute_values(backend, sequence, field)?;
    call_global(backend, namespace, "tuple", &values)
}

/// 按索引逐项读取对象序列字段并投影为宿主元组。
///
/// Read an indexed object-sequence field item by item and project the selected
/// fields into a host tuple.
pub fn projected_attribute_tuple<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    sequence_field: &str,
    indices: &[usize],
    field: &str,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let mut values = Vec::with_capacity(indices.len());
    for index in indices {
        let sequence = backend
            .field(object, sequence_field)
            .map_err(|error| backend.generator_body_error(error))?;
        let item = backend
            .field(&sequence, &format!("@{index}"))
            .map_err(|error| backend.generator_body_error(error))?;
        let value = backend
            .field(&item, field)
            .map_err(|error| backend.generator_body_error(error))?;
        values.push(value);
    }
    let values = backend.tuple(values)?;
    call_global(backend, namespace, "tuple", &values)
}

/// 返回字段与查询值相等的首个索引 / Return the first index whose field equals the query.
pub fn first_attribute_index<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    query: &B::Object,
) -> Result<Option<usize>, B::Error> {
    first_index(backend.iter(sequence)?, |item| {
        let value = backend
            .field(item, field)
            .map_err(|error| backend.generator_body_error(error))?;
        backend.equal(&value, query)
    })
}

/// 返回字段与查询值相等的全部索引 / Return every index whose field equals the query.
pub fn attribute_indices<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    query: &B::Object,
) -> Result<Vec<usize>, B::Error> {
    matching_indices(backend.iter(sequence)?, |item| {
        let value = backend
            .field(item, field)
            .map_err(|error| backend.generator_body_error(error))?;
        backend.equal(&value, query)
    })
}

/// 返回字段与查询值不等的全部索引 / Return every index whose field differs from the query.
pub fn attribute_excluding_indices<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    query: &B::Object,
) -> Result<Vec<usize>, B::Error> {
    nonmatching_indices(backend.iter(sequence)?, |item| {
        let value = backend
            .field(item, field)
            .map_err(|error| backend.generator_body_error(error))?;
        backend.equal(&value, query)
    })
}

/// 返回字段最小值的宿主对象 / Return the minimum field value as a host object.
pub fn minimum_attribute<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let (values, length) = attribute_values(backend, sequence, field)?;
    if length == 0 {
        return backend.float(0.0);
    }
    call_global(backend, namespace, "min", &values)
}

/// 按原顺序汇总字段并除以元素数 / Sum fields in order and divide by the element count.
pub fn average_attribute<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let (values, length) = attribute_values(backend, sequence, field)?;
    if length == 0 {
        return backend.float(0.0);
    }
    let total = call_global(backend, namespace, "sum", &values)?;
    let divisor = backend.integer(&BigInt::from(length))?;
    backend.divide(&total, &divisor)
}

/// 返回字段最大值的宿主对象 / Return the maximum field value as a host object.
pub fn maximum_attribute<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let (values, length) = attribute_values(backend, sequence, field)?;
    if length == 0 {
        return backend.float(0.0);
    }
    call_global(backend, namespace, "max", &values)
}

/// 返回字段小于等于边界的全部索引 / Return every index whose field is at most the bound.
pub fn attribute_indices_less_or_equal<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    bound: &B::Object,
) -> Result<Vec<usize>, B::Error> {
    matching_indices(backend.iter(sequence)?, |item| {
        let value = backend
            .field(item, field)
            .map_err(|error| backend.generator_body_error(error))?;
        backend.less_or_equal(&value, bound)
    })
}

/// 按宿主真值与集合协议计算非空字段的去重数量 / Count distinct non-empty fields using host truth and set protocols.
pub fn distinct_nonempty_attribute_count<B: ApplicationModelQueryBackend>(
    backend: &B,
    sequence: &B::Object,
    field: &str,
    namespace: &B::Object,
) -> Result<usize, B::Error> {
    let mut values = Vec::new();
    let mut previous = None;
    for item in backend.iter(sequence)? {
        let item = previous.insert(item.map_err(|error| backend.generator_body_error(error))?);
        let value = backend
            .field(item, field)
            .map_err(|error| backend.generator_body_error(error))?;
        if backend.truth(&value)? {
            values.push(value);
        }
    }
    let values = backend.tuple(values)?;
    let distinct = call_global(backend, namespace, "set", &values)?;
    backend.length(&distinct)
}

/// 按宿主数值协议相减两个字段 / Subtract two fields using the host numeric protocol.
pub fn subtract_attributes<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    left: &str,
    right: &str,
) -> Result<B::Object, B::Error> {
    let left = backend.field(object, left)?;
    let right = backend.field(object, right)?;
    backend.subtract(&left, &right)
}

/// 按宿主比较协议判断字段是否大于 / Compare fields using the host greater-than protocol.
pub fn attribute_greater<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    left: &str,
    right: &B::Object,
) -> Result<bool, B::Error> {
    let left = backend.field(object, left)?;
    backend.greater(&left, right)
}

/// 判断两个时间区间是否重叠 / Check whether two time intervals overlap.
pub fn intervals_overlap<B: ApplicationModelQueryBackend>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
) -> Result<bool, B::Error> {
    let first_start = backend.field(first, "start_time")?;
    let second_end = backend.field(second, "end_time")?;
    if !backend.less(&first_start, &second_end)? {
        return Ok(false);
    }
    let second_start = backend.field(second, "start_time")?;
    let first_end = backend.field(first, "end_time")?;
    backend.less(&second_start, &first_end)
}

/// 判断非空字段是否与查询值相等 / Check whether a non-empty field equals the query.
pub fn nonempty_attribute_equal<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    field: &str,
    query: &B::Object,
) -> Result<bool, B::Error> {
    let value = backend.field(object, field)?;
    if backend.length(&value)? == 0 {
        return Ok(false);
    }
    backend.equal(&value, query)
}

fn effective_value<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    explicit_field: &str,
    fallback_field: &str,
) -> Result<B::Object, B::Error> {
    let explicit = backend.field(object, explicit_field)?;
    if backend.is_none(&explicit) {
        backend.field(object, fallback_field)
    } else {
        Ok(explicit)
    }
}

/// 任务类型是否允许抢占 / Whether a task type allows preemption.
pub fn task_attribute_is_preemptive<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
) -> Result<B::Object, B::Error> {
    let task_type = backend.field(object, "task_type")?;
    backend.field(&task_type, "allows_preemption")
}

/// 读取属性是否启用后计算有效上限 / Compute an effective limit after checking the enabled flag.
pub fn task_attribute_effective_limit<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    enabled_field: &str,
    maximum_field: &str,
) -> Result<B::Object, B::Error> {
    let enabled = backend.field(object, enabled_field)?;
    if !backend.truth(&enabled)? {
        return backend.float(0.0);
    }
    let maximum = backend.field(object, maximum_field)?;
    if backend.is_none(&maximum) {
        backend.float(f64::INFINITY)
    } else {
        Ok(maximum)
    }
}

/// 任务属性的不可变字段快照 / Immutable field snapshot for task attributes.
pub struct TaskAttributeSnapshot<O> {
    pub task_type: O,
    pub priority: O,
    pub cancel_enabled: O,
    pub delay_enabled: O,
    pub advance_enabled: O,
    pub max_delay: O,
    pub max_advance: O,
    pub parallelable: O,
    pub divisible: O,
}

/// 按原字段顺序读取任务属性并替换优先级 / Read task attributes in field order and replace priority.
pub fn task_attribute_with_priority<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    priority: B::Object,
) -> Result<TaskAttributeSnapshot<B::Object>, B::Error> {
    Ok(TaskAttributeSnapshot {
        task_type: backend.field(object, "task_type")?,
        priority,
        cancel_enabled: backend.field(object, "cancel_enabled")?,
        delay_enabled: backend.field(object, "delay_enabled")?,
        advance_enabled: backend.field(object, "advance_enabled")?,
        max_delay: backend.field(object, "max_delay")?,
        max_advance: backend.field(object, "max_advance")?,
        parallelable: backend.field(object, "parallelable")?,
        divisible: backend.field(object, "divisible")?,
    })
}

/// 计算任务需求的有效最小值 / Compute the effective minimum task demand.
pub fn task_demand_effective_min<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
) -> Result<B::Object, B::Error> {
    effective_value(backend, object, "min_amount", "amount")
}

/// 计算任务需求的有效最大值 / Compute the effective maximum task demand.
pub fn task_demand_effective_max<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
) -> Result<B::Object, B::Error> {
    effective_value(backend, object, "max_amount", "amount")
}

/// 判断任务需求是否具有弹性区间 / Check whether a task demand has a flexible range.
pub fn task_demand_is_flexible<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
) -> Result<B::Object, B::Error> {
    let minimum = task_demand_effective_min(backend, object)?;
    let maximum = task_demand_effective_max(backend, object)?;
    backend.not_equal(&minimum, &maximum)
}

/// 判断可用量是否满足任务需求 / Check whether available amount satisfies task demand.
pub fn task_demand_is_satisfied_by<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    available: &B::Object,
) -> Result<B::Object, B::Error> {
    let minimum = task_demand_effective_min(backend, object)?;
    backend.greater_or_equal(available, &minimum)
}

/// 任务需求的不可变字段快照 / Immutable field snapshot for task demands.
pub struct TaskDemandSnapshot<O> {
    pub task_key: O,
    pub resource_key: O,
    pub amount: O,
    pub min_amount: O,
    pub max_amount: O,
}

/// 按原字段顺序读取任务需求并替换数量 / Read task demand fields and replace amount.
pub fn task_demand_with_amount<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    amount: B::Object,
) -> Result<TaskDemandSnapshot<B::Object>, B::Error> {
    Ok(TaskDemandSnapshot {
        task_key: backend.field(object, "task_key")?,
        resource_key: backend.field(object, "resource_key")?,
        amount,
        min_amount: backend.field(object, "min_amount")?,
        max_amount: backend.field(object, "max_amount")?,
    })
}

/// 判断需求贡献是否为资源消耗 / Check whether a demand contribution consumes resources.
pub fn task_contribution_is_consumption<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
) -> Result<B::Object, B::Error> {
    let coefficient = backend.field(object, "coefficient")?;
    backend.greater_value(&coefficient, &backend.float(0.0)?)
}

/// 判断需求贡献是否为资源释放 / Check whether a demand contribution releases resources.
pub fn task_contribution_is_release<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
) -> Result<B::Object, B::Error> {
    let coefficient = backend.field(object, "coefficient")?;
    backend.less_value(&coefficient, &backend.float(0.0)?)
}

/// 使用宿主绝对值协议计算贡献量 / Compute contribution magnitude with the host absolute-value protocol.
pub fn task_contribution_absolute<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let coefficient = backend.field(object, "coefficient")?;
    call_global(backend, namespace, "abs", &coefficient)
}

/// 任务贡献的不可变缩放快照 / Immutable scaled snapshot for task contributions.
pub struct TaskDemandContributionSnapshot<O> {
    pub task_key: O,
    pub resource_key: O,
    pub coefficient: O,
}

/// 按原字段顺序缩放贡献系数 / Scale a contribution coefficient in original field order.
pub fn task_contribution_scaled<B: ApplicationModelQueryBackend>(
    backend: &B,
    object: &B::Object,
    factor: &B::Object,
) -> Result<TaskDemandContributionSnapshot<B::Object>, B::Error> {
    let task_key = backend.field(object, "task_key")?;
    let resource_key = backend.field(object, "resource_key")?;
    let coefficient = backend.field(object, "coefficient")?;
    Ok(TaskDemandContributionSnapshot {
        task_key,
        resource_key,
        coefficient: backend.multiply(&coefficient, factor)?,
    })
}

/// 计算资源释放贡献的负系数 / Compute the negative coefficient for a release contribution.
pub fn task_contribution_release_coefficient<B: ApplicationModelQueryBackend>(
    backend: &B,
    amount: &B::Object,
) -> Result<B::Object, B::Error> {
    backend.negative(amount)
}

/// 影子价格查询范围 / Shadow-price query scope.
#[derive(Clone, Copy)]
pub enum ShadowPriceScope {
    /// 任务级 / Task-level.
    Task,
    /// 全局 / Global.
    Global,
    /// 执行者级 / Executor-level.
    Executor,
}

impl ShadowPriceScope {
    fn key_method(self) -> &'static str {
        match self {
            Self::Task => "task_constraint",
            Self::Global => "global_constraint",
            Self::Executor => "executor_constraint",
        }
    }
}

fn shadow_price_key<B: ApplicationModelQueryBackend>(
    backend: &B,
    namespace: &B::Object,
    scope: ShadowPriceScope,
    constraint_name: &B::Object,
    detail: Option<&B::Object>,
) -> Result<B::Object, B::Error> {
    let constructor = backend.global(namespace, "ShadowPriceKey")?;
    let method = backend.attr(&constructor, scope.key_method())?;
    let mut arguments = vec![constraint_name.clone()];
    if let Some(detail) = detail {
        arguments.push(detail.clone());
    }
    backend.call(&method, &arguments, &[])
}

/// 读取影子价格，缺失时返回宿主浮点零 / Read a shadow price, returning host floating zero when absent.
pub fn shadow_price_get<B: ApplicationModelQueryBackend>(
    backend: &B,
    prices: &B::Object,
    key: &B::Object,
) -> Result<B::Object, B::Error> {
    let get = backend.attr(prices, "get")?;
    backend.call(&get, &[key.clone(), backend.float(0.0)?], &[])
}

/// 设置影子价格 / Set a shadow price.
pub fn shadow_price_set<B: ApplicationModelQueryBackend>(
    backend: &B,
    prices: &B::Object,
    key: &B::Object,
    price: &B::Object,
) -> Result<(), B::Error> {
    let setter = backend.attr(prices, "__setitem__")?;
    backend.call(&setter, &[key.clone(), price.clone()], &[])?;
    Ok(())
}

/// 批量更新影子价格 / Update shadow prices in bulk.
pub fn shadow_price_update<B: ApplicationModelQueryBackend>(
    backend: &B,
    prices: &B::Object,
    values: &B::Object,
) -> Result<(), B::Error> {
    let update = backend.attr(prices, "update")?;
    backend.call(&update, std::slice::from_ref(values), &[])?;
    Ok(())
}

/// 清空影子价格 / Clear every shadow price.
pub fn shadow_price_clear<B: ApplicationModelQueryBackend>(
    backend: &B,
    prices: &B::Object,
) -> Result<(), B::Error> {
    let clear = backend.attr(prices, "clear")?;
    backend.call(&clear, &[], &[])?;
    Ok(())
}

/// 返回影子价格键的宿主有序元组 / Return host-ordered shadow-price keys as a tuple.
pub fn shadow_price_keys<B: ApplicationModelQueryBackend>(
    backend: &B,
    prices: &B::Object,
) -> Result<B::Object, B::Error> {
    let keys_method = backend.attr(prices, "keys")?;
    let keys = backend.call(&keys_method, &[], &[])?;
    backend.tuple(backend.iter(&keys)?.collect::<Result<Vec<_>, _>>()?)
}

/// 返回影子价格条目数量 / Return the number of shadow prices.
pub fn shadow_price_size<B: ApplicationModelQueryBackend>(
    backend: &B,
    prices: &B::Object,
) -> Result<usize, B::Error> {
    backend.length(prices)
}

/// 判断影子价格键是否存在 / Check whether a shadow-price key exists.
pub fn shadow_price_contains<B: ApplicationModelQueryBackend>(
    backend: &B,
    prices: &B::Object,
    key: &B::Object,
) -> Result<bool, B::Error> {
    backend.contains(prices, key)
}

/// 读取指定范围的影子价格 / Read a shadow price for one scope.
pub fn shadow_price_for<B: ApplicationModelQueryBackend>(
    backend: &B,
    prices: &B::Object,
    namespace: &B::Object,
    scope: ShadowPriceScope,
    constraint_name: &B::Object,
    detail: Option<&B::Object>,
) -> Result<B::Object, B::Error> {
    let key = shadow_price_key(backend, namespace, scope, constraint_name, detail)?;
    shadow_price_get(backend, prices, &key)
}

/// 按宿主影子价格序列计算缩减成本 / Compute reduced cost from a host shadow-price stream.
pub fn shadow_price_reduced_cost<B: ApplicationModelQueryBackend>(
    backend: &B,
    namespace: &B::Object,
    base_cost: &B::Object,
    price_values: &B::Object,
) -> Result<B::Object, B::Error> {
    let price_sum = call_global(backend, namespace, "sum", price_values)?;
    backend.subtract(base_cost, &price_sum)
}

#[cfg(test)]
mod tests {
    use super::{ShadowPriceScope, first_index, matching_indices, nonmatching_indices};

    #[test]
    fn first_index_keeps_the_first_match() {
        let values = [3, 1, 3, 2].map(Ok::<_, ()>);
        let index = first_index(values, |value| Ok::<_, ()>(*value == 3)).unwrap();
        assert_eq!(index, Some(0));
    }

    #[test]
    fn matching_and_nonmatching_indices_preserve_input_order() {
        let values = ["r2", "r1", "r2", "r1"].map(Ok::<_, ()>);
        let matching = matching_indices(values, |value| Ok::<_, ()>(*value == "r2")).unwrap();
        let nonmatching = nonmatching_indices(values, |value| Ok::<_, ()>(*value == "r2")).unwrap();
        assert_eq!(matching, vec![0, 2]);
        assert_eq!(nonmatching, vec![1, 3]);
    }

    #[test]
    fn index_helpers_propagate_item_and_predicate_errors() {
        let item_error = first_index([Err::<i32, _>("item")], |_| Ok(false));
        assert_eq!(item_error, Err("item"));

        let predicate_error = first_index([Ok::<_, &str>(1)], |_| Err::<bool, _>("predicate"));
        assert_eq!(predicate_error, Err("predicate"));
    }

    #[test]
    fn shadow_price_scopes_keep_legacy_method_names() {
        assert_eq!(ShadowPriceScope::Task.key_method(), "task_constraint");
        assert_eq!(ShadowPriceScope::Global.key_method(), "global_constraint");
        assert_eq!(
            ShadowPriceScope::Executor.key_method(),
            "executor_constraint"
        );
    }
}
