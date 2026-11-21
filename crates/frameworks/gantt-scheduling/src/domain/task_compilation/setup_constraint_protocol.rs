//! 任务编译换产与尾部分配约束的宿主对象协议。
//! Host-object protocols for task-compilation setup and tail-assignment limits.

use super::context_model::ContextModelBackend;

/// 换产与尾部分配约束所需的宿主数值、比较、真值和全量判定协议。
/// Host numeric, comparison, truth and aggregate protocols required by setup and tail limits.
pub trait SetupConstraintBackend: ContextModelBackend {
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

    /// 按宿主 rich comparison 协议返回大于等于比较结果。
    /// Return the raw greater-or-equal rich-comparison result.
    fn greater_equal_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 按宿主真值协议判断 / Evaluate truth using host protocols.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;

    /// 通过宿主模块级 `all` 和字段属性协议判断全部记录。
    /// Check all records through the host module-level `all` and field-attribute protocols.
    fn all_by_field(
        &self,
        records: &Self::Object,
        field_name: &str,
        all_function: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

fn append<B: SetupConstraintBackend>(
    backend: &B,
    values: &B::Object,
    value: &B::Object,
) -> Result<(), B::Error> {
    let append = backend.attr(values, "append")?;
    backend.call(&append, std::slice::from_ref(value), &[])?;
    Ok(())
}

fn tuple_from_values<B: SetupConstraintBackend>(
    backend: &B,
    namespace: &B::Object,
    values: &B::Object,
) -> Result<B::Object, B::Error> {
    let tuple = backend.global(namespace, "tuple")?;
    backend.call(&tuple, std::slice::from_ref(values), &[])
}

fn tolerance<B: SetupConstraintBackend>(backend: &B) -> Result<B::Object, B::Error> {
    backend.float(1e-9)
}

/// 构建固定换产时间约束数据 / Build fixed-setup constraint data.
pub fn setup_time_constraints<B: SetupConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let tasks = backend.attr(adapter, "tasks")?;
    let constraints = backend.list()?;
    for task in backend.iter(&tasks)? {
        let task = task?;

        let setup_duration = backend.attr(adapter, "setup_duration")?;
        let task_key = backend.attr(&task, "task_key")?;
        let setup = backend.call(&setup_duration, std::slice::from_ref(&task_key), &[])?;
        let zero = backend.float(0.0)?;
        let is_zero_or_negative = backend.less_equal_value(&setup, &zero)?;
        if backend.truth(&is_zero_or_negative)? {
            continue;
        }

        let task_start_time = backend.attr(adapter, "task_start_time")?;
        let task_key = backend.attr(&task, "task_key")?;
        let setup_end = backend.call(&task_start_time, std::slice::from_ref(&task_key), &[])?;
        let setup_start = backend.subtract(&setup_end, &setup)?;

        let earliest_available = backend.attr(adapter, "earliest_available")?;
        let task_key = backend.attr(&task, "task_key")?;
        let earliest = backend.call(&earliest_available, std::slice::from_ref(&task_key), &[])?;
        let is_satisfied = backend.greater_equal_value(&setup_start, &earliest)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, "SetupTimePair")?;
        let task_key = backend.attr(&task, "task_key")?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("task_key", task_key),
                ("setup_duration", setup),
                ("start_time", setup_start),
                ("end_time", setup_end),
                ("is_satisfied", is_satisfied),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建序列相关换产约束数据 / Build sequence-dependent setup constraint data.
pub fn sequence_dependent_setup_constraints<B: SetupConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let pairs = backend.attr(adapter, "adjacent_task_pairs")?;
    let constraints = backend.list()?;
    for pair in backend.iter(&pairs)? {
        let pair = pair?;

        let setup_time_between = backend.attr(adapter, "setup_time_between")?;
        let predecessor_key = backend.attr(&pair, "predecessor_key")?;
        let successor_key = backend.attr(&pair, "successor_key")?;
        let setup_time =
            backend.call(&setup_time_between, &[predecessor_key, successor_key], &[])?;

        let task_end_time = backend.attr(adapter, "task_end_time")?;
        let predecessor_key = backend.attr(&pair, "predecessor_key")?;
        let predecessor_end =
            backend.call(&task_end_time, std::slice::from_ref(&predecessor_key), &[])?;

        let task_start_time = backend.attr(adapter, "task_start_time")?;
        let successor_key = backend.attr(&pair, "successor_key")?;
        let successor_start =
            backend.call(&task_start_time, std::slice::from_ref(&successor_key), &[])?;

        let actual_gap = backend.subtract(&successor_start, &predecessor_end)?;
        let minimum_gap = backend.subtract(&setup_time, &tolerance(backend)?)?;
        let is_satisfied = backend.greater_equal_value(&actual_gap, &minimum_gap)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, "SetupTimeData")?;
        let predecessor_key = backend.attr(&pair, "predecessor_key")?;
        let successor_key = backend.attr(&pair, "successor_key")?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("predecessor_key", predecessor_key),
                ("successor_key", successor_key),
                ("required_setup", setup_time),
                ("actual_gap", actual_gap),
                ("is_satisfied", is_satisfied),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建任务尾部分配约束数据 / Build task-tail assignment constraint data.
pub fn task_tail_assignment_constraints<B: SetupConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let tasks = backend.attr(adapter, "tasks")?;
    let constraints = backend.list()?;
    for task in backend.iter(&tasks)? {
        let task = task?;

        let tail_resource = backend.attr(adapter, "tail_resource")?;
        let task_key = backend.attr(&task, "task_key")?;
        let tail_resource = backend.call(&tail_resource, std::slice::from_ref(&task_key), &[])?;
        if backend.is_none(&tail_resource) {
            continue;
        }

        let tail_required_amount = backend.attr(adapter, "tail_required_amount")?;
        let task_key = backend.attr(&task, "task_key")?;
        let required = backend.call(&tail_required_amount, std::slice::from_ref(&task_key), &[])?;

        let tail_assigned_amount = backend.attr(adapter, "tail_assigned_amount")?;
        let task_key = backend.attr(&task, "task_key")?;
        let assigned = backend.call(&tail_assigned_amount, std::slice::from_ref(&task_key), &[])?;

        let minimum_assigned = backend.subtract(&required, &tolerance(backend)?)?;
        let is_assigned = backend.greater_equal_value(&assigned, &minimum_assigned)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, "TailAssignmentData")?;
        let task_key = backend.attr(&task, "task_key")?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("task_key", task_key),
                ("tail_resource_key", tail_resource),
                ("is_assigned", is_assigned),
                ("assigned_amount", assigned),
                ("required_amount", required),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 按指定字段筛选未满足记录 / Filter unsatisfied records by the selected field.
pub fn unsatisfied_records<B: SetupConstraintBackend>(
    backend: &B,
    records: &B::Object,
    field_name: &str,
    tuple_function: &B::Object,
) -> Result<B::Object, B::Error> {
    let violations = backend.list()?;
    for record in backend.iter(records)? {
        let record = record?;
        let field_value = backend.attr(&record, field_name)?;
        if !backend.truth(&field_value)? {
            append(backend, &violations, &record)?;
        }
    }
    backend.call(tuple_function, std::slice::from_ref(&violations), &[])
}

/// 按指定字段检查全部记录 / Check all records through the selected field.
pub fn records_are_satisfied<B: SetupConstraintBackend>(
    backend: &B,
    records: &B::Object,
    field_name: &str,
    all_function: &B::Object,
) -> Result<B::Object, B::Error> {
    backend.all_by_field(records, field_name, all_function)
}

/// 按原 f-string 协议生成约束名称 / Build a constraint name with the original f-string protocols.
pub fn constraint_name<B: SetupConstraintBackend>(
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
