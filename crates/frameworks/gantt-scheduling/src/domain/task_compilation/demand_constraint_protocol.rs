//! 任务编译需求约束的宿主对象协议 / Host-object protocols for task-compilation demand limits.

use super::context_model::ContextModelBackend;

/// 需求约束所需的宿主迭代、解包、数值和真值协议。
/// Host iteration, unpacking, numeric and truth protocols required by demand limits.
pub trait DemandConstraintBackend: ContextModelBackend {
    /// 按宿主规则解包二元组 / Unpack a pair using host rules.
    fn unpack_pair(&self, value: &Self::Object) -> Result<[Self::Object; 2], Self::Error>;

    /// 按宿主协议减法 / Subtract using host protocols.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主 rich comparison 协议返回小于等于比较结果。
    /// Return the raw less-or-equal rich-comparison result.
    fn less_equal_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主 rich comparison 协议返回相等比较结果。
    /// Return the raw equality rich-comparison result.
    fn equal_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主真值协议判断 / Evaluate truth using host protocols.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
}

fn tuple_from_values<B: DemandConstraintBackend>(
    backend: &B,
    namespace: &B::Object,
    values: &B::Object,
) -> Result<B::Object, B::Error> {
    let tuple = backend.global(namespace, "tuple")?;
    backend.call(&tuple, std::slice::from_ref(values), &[])
}

fn append<B: DemandConstraintBackend>(
    backend: &B,
    values: &B::Object,
    value: &B::Object,
) -> Result<(), B::Error> {
    let append = backend.attr(values, "append")?;
    backend.call(&append, std::slice::from_ref(value), &[])?;
    Ok(())
}

fn shortfall<B: DemandConstraintBackend>(
    backend: &B,
    namespace: &B::Object,
    required: &B::Object,
    assigned: &B::Object,
) -> Result<B::Object, B::Error> {
    let maximum = backend.global(namespace, "max")?;
    let zero = backend.float(0.0)?;
    let difference = backend.subtract(required, assigned)?;
    backend.call(&maximum, &[zero, difference], &[])
}

fn satisfaction<B: DemandConstraintBackend>(
    backend: &B,
    shortfall: &B::Object,
) -> Result<B::Object, B::Error> {
    let tolerance = backend.float(1e-9)?;
    backend.less_equal_value(shortfall, &tolerance)
}

/// 构建任务需求约束数据 / Build task-demand constraint data.
pub fn task_demand_constraints<B: DemandConstraintBackend>(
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
            let [resource_key, required] = backend.unpack_pair(&requirement?)?;
            let assigned_amount = backend.attr(adapter, "assigned_amount")?;
            let task_key = backend.attr(&task, "task_key")?;
            let assigned =
                backend.call(&assigned_amount, &[task_key, resource_key.clone()], &[])?;
            let shortfall = shortfall(backend, namespace, &required, &assigned)?;

            let append = backend.attr(&constraints, "append")?;
            let constructor = backend.global(namespace, "TaskDemandSatisfaction")?;
            let task_key = backend.attr(&task, "task_key")?;
            let is_satisfied = satisfaction(backend, &shortfall)?;
            let record = backend.call(
                &constructor,
                &[],
                &[
                    ("task_key", task_key),
                    ("resource_key", resource_key),
                    ("is_satisfied", is_satisfied),
                    ("required_amount", required),
                    ("assigned_amount", assigned),
                    ("shortfall", shortfall),
                ],
            )?;
            backend.call(&append, std::slice::from_ref(&record), &[])?;
        }
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建资源需求约束数据 / Build resource-demand constraint data.
pub fn resource_demand_constraints<B: DemandConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let resources = backend.attr(adapter, "resource_keys")?;
    let constraints = backend.list()?;
    for resource in backend.iter(&resources)? {
        let resource_key = resource?;
        let total_required = backend.attr(adapter, "total_required")?;
        let required = backend.call(&total_required, std::slice::from_ref(&resource_key), &[])?;
        let total_assigned = backend.attr(adapter, "total_assigned")?;
        let assigned = backend.call(&total_assigned, std::slice::from_ref(&resource_key), &[])?;
        let shortfall = shortfall(backend, namespace, &required, &assigned)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, "ResourceDemandSatisfaction")?;
        let is_satisfied = satisfaction(backend, &shortfall)?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("resource_key", resource_key),
                ("is_satisfied", is_satisfied),
                ("required_amount", required),
                ("assigned_amount", assigned),
                ("shortfall", shortfall),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建时间需求约束数据 / Build time-demand constraint data.
pub fn time_demand_constraints<B: DemandConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let windows = backend.attr(adapter, "time_windows")?;
    let constraints = backend.list()?;
    for window in backend.iter(&windows)? {
        let window = window?;
        let demand_required = backend.attr(adapter, "demand_required_in_window")?;
        let start = backend.attr(&window, "start")?;
        let end = backend.attr(&window, "end")?;
        let required = backend.call(&demand_required, &[start, end], &[])?;

        let demand_assigned = backend.attr(adapter, "demand_assigned_in_window")?;
        let start = backend.attr(&window, "start")?;
        let end = backend.attr(&window, "end")?;
        let assigned = backend.call(&demand_assigned, &[start, end], &[])?;
        let shortfall = shortfall(backend, namespace, &required, &assigned)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, "TimeDemandSatisfaction")?;
        let start = backend.attr(&window, "start")?;
        let end = backend.attr(&window, "end")?;
        let is_satisfied = satisfaction(backend, &shortfall)?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("time_window_start", start),
                ("time_window_end", end),
                ("is_satisfied", is_satisfied),
                ("required_amount", required),
                ("assigned_amount", assigned),
                ("shortfall", shortfall),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建批次需求约束数据 / Build batch-demand constraint data.
pub fn batch_demand_constraints<B: DemandConstraintBackend>(
    backend: &B,
    service: &B::Object,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let batches = backend.attr(adapter, "batch_keys")?;
    let constraints = backend.list()?;
    for batch in backend.iter(&batches)? {
        let batch_key = batch?;
        let total_assigned = backend.attr(adapter, "total_assigned_for_batch")?;
        let assigned = backend.call(&total_assigned, std::slice::from_ref(&batch_key), &[])?;

        let zero = backend.float(0.0)?;
        let configured_required = backend.attr(service, "required_amount")?;
        let required = if backend.greater(&configured_required, &zero)? {
            backend.attr(service, "required_amount")?
        } else {
            assigned.clone()
        };
        let shortfall = shortfall(backend, namespace, &required, &assigned)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, "BatchDemandSatisfaction")?;
        let is_satisfied = satisfaction(backend, &shortfall)?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("batch_key", batch_key),
                ("is_satisfied", is_satisfied),
                ("assigned_amount", assigned),
                ("shortfall", shortfall),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 筛选未满足的需求记录 / Filter unsatisfied demand records.
pub fn unsatisfied_demands<B: DemandConstraintBackend>(
    backend: &B,
    records: &B::Object,
    tuple_function: &B::Object,
) -> Result<B::Object, B::Error> {
    let violations = backend.list()?;
    for record in backend.iter(records)? {
        let record = record?;
        let is_satisfied = backend.attr(&record, "is_satisfied")?;
        if !backend.truth(&is_satisfied)? {
            append(backend, &violations, &record)?;
        }
    }
    backend.call(tuple_function, std::slice::from_ref(&violations), &[])
}

/// 按原 `len(records) == 0` 协议判断需求是否满足。
/// Check demand satisfaction through the original `len(records) == 0` protocols.
pub fn demands_are_satisfied<B: DemandConstraintBackend>(
    backend: &B,
    records: &B::Object,
    len_function: &B::Object,
) -> Result<B::Object, B::Error> {
    let count = backend.call(len_function, std::slice::from_ref(records), &[])?;
    let zero = backend.integer(&num_bigint::BigInt::from(0))?;
    backend.equal_value(&count, &zero)
}

/// 按原 f-string 协议生成约束名称 / Build a constraint name with the original f-string protocols.
pub fn constraint_name<B: DemandConstraintBackend>(
    backend: &B,
    service: &B::Object,
    parts: &[B::Object],
) -> Result<B::Object, B::Error> {
    let prefix = backend.attr(service, "constraint_name_prefix")?;
    let formatted_prefix = backend.format(&prefix)?;
    drop(prefix);
    let mut pieces = vec![formatted_prefix];
    for part in parts {
        pieces.push(backend.text("_")?);
        pieces.push(backend.format(part)?);
    }
    backend.join(&pieces)
}
