//! 任务编译容量约束的宿主对象协议 / Host-object protocols for task-compilation capacity limits.

use super::context_model::ContextModelBackend;

/// 容量约束所需的宿主迭代、解包和数值协议。
/// Host iteration, unpacking and numeric protocols required by capacity limits.
pub trait CapacityConstraintBackend: ContextModelBackend {
    /// 按宿主规则解包二元组 / Unpack a pair using host rules.
    fn unpack_pair(&self, value: &Self::Object) -> Result<[Self::Object; 2], Self::Error>;

    /// 按宿主 `sum` 与属性协议汇总字段 / Sum a field with host `sum` and attribute protocols.
    fn sum_field(
        &self,
        values: &Self::Object,
        field: &str,
        sum_function: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主 `all` 与 `not` 协议判断全部记录 / Check all records with host `all` and `not` protocols.
    fn all_not_over_capacity(
        &self,
        records: &Self::Object,
        all_function: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主协议减法 / Subtract using host protocols.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主协议除法 / Divide using host protocols.
    fn divide(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主比较协议判断小于等于 / Compare less-or-equal using host protocols.
    fn less_equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;

    /// 按宿主 rich comparison 协议返回原始比较结果 / Return the raw rich-comparison result.
    fn greater_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主真值协议判断 / Evaluate truth using host protocols.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
}

fn construct<B: CapacityConstraintBackend>(
    backend: &B,
    namespace: &B::Object,
    class_name: &str,
    fields: &[(&str, B::Object)],
) -> Result<B::Object, B::Error> {
    let constructor = backend.global(namespace, class_name)?;
    backend.call(&constructor, &[], fields)
}

fn append<B: CapacityConstraintBackend>(
    backend: &B,
    values: &B::Object,
    value: &B::Object,
) -> Result<(), B::Error> {
    let append = backend.attr(values, "append")?;
    backend.call(&append, std::slice::from_ref(value), &[])?;
    Ok(())
}

fn tuple_from_values<B: CapacityConstraintBackend>(
    backend: &B,
    namespace: &B::Object,
    values: &B::Object,
) -> Result<B::Object, B::Error> {
    let tuple = backend.global(namespace, "tuple")?;
    backend.call(&tuple, std::slice::from_ref(values), &[])
}

fn sum_field<B: CapacityConstraintBackend>(
    backend: &B,
    namespace: &B::Object,
    values: &B::Object,
    field: &str,
) -> Result<B::Object, B::Error> {
    let sum = backend.global(namespace, "sum")?;
    backend.sum_field(values, field, &sum)
}

/// 构建任务容量约束数据 / Build task-capacity constraint data.
pub fn task_capacity_constraints<B: CapacityConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let tasks = backend.attr(adapter, "tasks")?;
    let constraints = backend.list()?;
    for task in backend.iter(&tasks)? {
        let task = task?;
        let requirements = backend.attr(&task, "resource_requirements")?;
        for requirement in backend.iter(&requirements)? {
            let [resource_key, demand] = backend.unpack_pair(&requirement?)?;
            let capacity = backend.attr(adapter, "resource_capacity")?;
            let max_capacity = backend.call(&capacity, std::slice::from_ref(&resource_key), &[])?;
            let task_key = backend.attr(&task, "task_key")?;
            let data = construct(
                backend,
                namespace,
                "TaskCapacityData",
                &[
                    ("task_key", task_key),
                    ("resource_key", resource_key),
                    ("max_capacity", max_capacity),
                    ("used_capacity", demand),
                ],
            )?;
            append(backend, &constraints, &data)?;
        }
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建资源容量约束数据 / Build resource-capacity constraint data.
pub fn resource_capacity_constraints<B: CapacityConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let capacities = backend.attr(adapter, "resource_capacities")?;
    let constraints = backend.list()?;
    for capacity in backend.iter(&capacities)? {
        let capacity = capacity?;
        let resource_key = backend.attr(&capacity, "resource_key")?;
        let start = backend.attr(&capacity, "time_window_start")?;
        let end = backend.attr(&capacity, "time_window_end")?;
        let demands_in_window = backend.attr(adapter, "demands_in_window")?;
        let overlapping = backend.call(
            &demands_in_window,
            &[],
            &[
                ("resource_key", resource_key.clone()),
                ("window_start", start.clone()),
                ("window_end", end.clone()),
            ],
        )?;
        let used_capacity = sum_field(backend, namespace, &overlapping, "demand_amount")?;
        let resource_key = backend.attr(&capacity, "resource_key")?;
        let start = backend.attr(&capacity, "time_window_start")?;
        let end = backend.attr(&capacity, "time_window_end")?;
        let max_capacity = backend.attr(&capacity, "max_capacity")?;
        let data = construct(
            backend,
            namespace,
            "ResourceCapacityData",
            &[
                ("resource_key", resource_key),
                ("time_window_start", start),
                ("time_window_end", end),
                ("max_capacity", max_capacity),
                ("used_capacity", used_capacity),
            ],
        )?;
        append(backend, &constraints, &data)?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建时间容量约束数据 / Build time-capacity constraint data.
pub fn time_capacity_constraints<B: CapacityConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let windows = backend.attr(adapter, "time_windows")?;
    let constraints = backend.list()?;
    for window in backend.iter(&windows)? {
        let window = window?;
        let start = backend.attr(&window, "start")?;
        let end = backend.attr(&window, "end")?;
        let tasks_active_in_window = backend.attr(adapter, "tasks_active_in_window")?;
        let active = backend.call(&tasks_active_in_window, &[start.clone(), end.clone()], &[])?;
        let used_capacity = sum_field(backend, namespace, &active, "demand_amount")?;
        let start = backend.attr(&window, "start")?;
        let end = backend.attr(&window, "end")?;
        let max_capacity = backend.attr(&window, "max_capacity")?;
        let data = construct(
            backend,
            namespace,
            "TimeCapacityData",
            &[
                ("time_window_start", start),
                ("time_window_end", end),
                ("max_capacity", max_capacity),
                ("used_capacity", used_capacity),
            ],
        )?;
        append(backend, &constraints, &data)?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建批次容量约束数据 / Build batch-capacity constraint data.
pub fn batch_capacity_constraints<B: CapacityConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let capacities = backend.attr(adapter, "batch_capacities")?;
    let constraints = backend.list()?;
    for capacity in backend.iter(&capacities)? {
        let capacity = capacity?;
        let batch_key = backend.attr(&capacity, "batch_key")?;
        let total_load = backend.attr(adapter, "total_load_for_batch")?;
        let used_capacity = backend.call(&total_load, std::slice::from_ref(&batch_key), &[])?;
        let batch_key = backend.attr(&capacity, "batch_key")?;
        let start = backend.attr(&capacity, "time_window_start")?;
        let end = backend.attr(&capacity, "time_window_end")?;
        let max_capacity = backend.attr(&capacity, "max_capacity")?;
        let data = construct(
            backend,
            namespace,
            "BatchCapacityData",
            &[
                ("batch_key", batch_key),
                ("time_window_start", start),
                ("time_window_end", end),
                ("max_capacity", max_capacity),
                ("used_capacity", used_capacity),
            ],
        )?;
        append(backend, &constraints, &data)?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 筛选全部超容记录 / Filter all over-capacity records.
pub fn over_capacity_records<B: CapacityConstraintBackend>(
    backend: &B,
    records: &B::Object,
    tuple_function: &B::Object,
) -> Result<B::Object, B::Error> {
    let violations = backend.list()?;
    for record in backend.iter(records)? {
        let record = record?;
        let over = backend.attr(&record, "is_over_capacity")?;
        if backend.truth(&over)? {
            append(backend, &violations, &record)?;
        }
    }
    backend.call(tuple_function, std::slice::from_ref(&violations), &[])
}

/// 按顺序判断所有记录均未超容 / Check in order that no record exceeds capacity.
pub fn all_within_capacity<B: CapacityConstraintBackend>(
    backend: &B,
    records: &B::Object,
    all_function: &B::Object,
) -> Result<B::Object, B::Error> {
    backend.all_not_over_capacity(records, all_function)
}

/// 计算剩余容量 / Calculate remaining capacity.
pub fn remaining_capacity<B: CapacityConstraintBackend>(
    backend: &B,
    data: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let maximum = backend.global(namespace, "max")?;
    let max_capacity = backend.attr(data, "max_capacity")?;
    let used_capacity = backend.attr(data, "used_capacity")?;
    let difference = backend.subtract(&max_capacity, &used_capacity)?;
    backend.call(&maximum, &[zero.clone(), difference], &[])
}

/// 判断容量是否超出上限 / Check whether used capacity exceeds the maximum.
pub fn is_over_capacity<B: CapacityConstraintBackend>(
    backend: &B,
    data: &B::Object,
) -> Result<B::Object, B::Error> {
    let used_capacity = backend.attr(data, "used_capacity")?;
    let max_capacity = backend.attr(data, "max_capacity")?;
    backend.greater_value(&used_capacity, &max_capacity)
}

/// 计算资源利用率 / Calculate resource utilization.
pub fn utilization_ratio<B: CapacityConstraintBackend>(
    backend: &B,
    data: &B::Object,
    zero: &B::Object,
    one: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let max_capacity = backend.attr(data, "max_capacity")?;
    if backend.less_equal(&max_capacity, zero)? {
        return Ok(zero.clone());
    }
    let minimum = backend.global(namespace, "min")?;
    let used_capacity = backend.attr(data, "used_capacity")?;
    let max_capacity = backend.attr(data, "max_capacity")?;
    let ratio = backend.divide(&used_capacity, &max_capacity)?;
    backend.call(&minimum, &[one.clone(), ratio], &[])
}

/// 按原 f-string 协议生成约束名称 / Build a constraint name with the original f-string protocols.
pub fn constraint_name<B: CapacityConstraintBackend>(
    backend: &B,
    service: &B::Object,
    parts: &[B::Object],
) -> Result<B::Object, B::Error> {
    let prefix = backend.attr(service, "constraint_name_prefix")?;
    let mut pieces = vec![backend.format(&prefix)?];
    for part in parts {
        pieces.push(backend.text("_")?);
        pieces.push(backend.format(part)?);
    }
    backend.join(&pieces)
}
