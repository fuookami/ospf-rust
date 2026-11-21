//! 任务编译顺序约束的宿主对象协议 / Host-object protocols for task-compilation order limits.

use super::context_model::ContextModelBackend;

/// 顺序约束所需的宿主数值、比较、真值、长度和索引协议。
/// Host numeric, comparison, truth, length and indexing protocols required by order limits.
pub trait OrderConstraintBackend: ContextModelBackend {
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

    /// 通过宿主提供的 `len` 回调取得长度。
    /// Get length through the host-provided `len` callback.
    fn call_len(
        &self,
        value: &Self::Object,
        len_function: &Self::Object,
    ) -> Result<usize, Self::Error>;

    /// 按宿主索引协议读取元素 / Read an item through the host indexing protocol.
    fn get_item(&self, value: &Self::Object, index: usize) -> Result<Self::Object, Self::Error>;

    /// 通过宿主 `all` 与属性协议判断全部记录。
    /// Check all records through host `all` and attribute protocols.
    fn all_satisfied(
        &self,
        records: &Self::Object,
        all_function: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

fn append<B: OrderConstraintBackend>(
    backend: &B,
    values: &B::Object,
    value: &B::Object,
) -> Result<(), B::Error> {
    let append = backend.attr(values, "append")?;
    backend.call(&append, std::slice::from_ref(value), &[])?;
    Ok(())
}

fn tuple_from_values<B: OrderConstraintBackend>(
    backend: &B,
    namespace: &B::Object,
    values: &B::Object,
) -> Result<B::Object, B::Error> {
    let tuple = backend.global(namespace, "tuple")?;
    backend.call(&tuple, std::slice::from_ref(values), &[])
}

fn tolerance<B: OrderConstraintBackend>(backend: &B) -> Result<B::Object, B::Error> {
    backend.float(1e-9)
}

/// 构建前置约束数据 / Build precedence constraint data.
pub fn precedence_constraints<B: OrderConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let pairs = backend.attr(adapter, "precedence_pairs")?;
    let constraints = backend.list()?;
    for pair in backend.iter(&pairs)? {
        let pair = pair?;

        let task_end_time = backend.attr(adapter, "task_end_time")?;
        let predecessor_key = backend.attr(&pair, "predecessor_key")?;
        let predecessor_end =
            backend.call(&task_end_time, std::slice::from_ref(&predecessor_key), &[])?;

        let task_start_time = backend.attr(adapter, "task_start_time")?;
        let successor_key = backend.attr(&pair, "successor_key")?;
        let successor_start =
            backend.call(&task_start_time, std::slice::from_ref(&successor_key), &[])?;

        let actual_lag = backend.subtract(&successor_start, &predecessor_end)?;
        let minimum_lag = backend.attr(&pair, "min_lag")?;
        let minimum_lag = backend.subtract(&minimum_lag, &tolerance(backend)?)?;
        let is_satisfied = backend.greater_equal_value(&actual_lag, &minimum_lag)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, "PrecedencePair")?;
        let predecessor_key = backend.attr(&pair, "predecessor_key")?;
        let successor_key = backend.attr(&pair, "successor_key")?;
        let minimum_lag = backend.attr(&pair, "min_lag")?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("predecessor_key", predecessor_key),
                ("successor_key", successor_key),
                ("min_lag", minimum_lag),
                ("is_satisfied", is_satisfied),
                ("actual_lag", actual_lag),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

fn ordered_pair_constraints<B: OrderConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
    pair_attribute: &str,
    end_method: &str,
    start_method: &str,
    class_name: &str,
) -> Result<B::Object, B::Error> {
    let pairs = backend.attr(adapter, pair_attribute)?;
    let constraints = backend.list()?;
    for pair in backend.iter(&pairs)? {
        let pair = pair?;

        let end_time = backend.attr(adapter, end_method)?;
        let predecessor_key = backend.attr(&pair, "predecessor_key")?;
        let predecessor_end =
            backend.call(&end_time, std::slice::from_ref(&predecessor_key), &[])?;

        let start_time = backend.attr(adapter, start_method)?;
        let successor_key = backend.attr(&pair, "successor_key")?;
        let successor_start =
            backend.call(&start_time, std::slice::from_ref(&successor_key), &[])?;

        let shifted_start = backend.add(&successor_start, &tolerance(backend)?)?;
        let is_satisfied = backend.less_equal_value(&predecessor_end, &shifted_start)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, class_name)?;
        let predecessor_key = backend.attr(&pair, "predecessor_key")?;
        let successor_key = backend.attr(&pair, "successor_key")?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("predecessor_key", predecessor_key),
                ("successor_key", successor_key),
                ("is_satisfied", is_satisfied),
                ("predecessor_end", predecessor_end),
                ("successor_start", successor_start),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 构建批次排序约束数据 / Build batch-order constraint data.
pub fn batch_order_constraints<B: OrderConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    ordered_pair_constraints(
        backend,
        adapter,
        namespace,
        "batch_order_pairs",
        "batch_end_time",
        "batch_start_time",
        "BatchOrderPair",
    )
}

/// 构建任务编组排序约束数据 / Build task-compilation order constraint data.
pub fn task_order_constraints<B: OrderConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    ordered_pair_constraints(
        backend,
        adapter,
        namespace,
        "order_pairs",
        "task_end_time",
        "task_start_time",
        "TaskOrderPair",
    )
}

/// 构建时间排序约束数据 / Build time-order constraint data.
pub fn time_order_constraints<B: OrderConstraintBackend>(
    backend: &B,
    adapter: &B::Object,
    namespace: &B::Object,
    len_function: &B::Object,
) -> Result<B::Object, B::Error> {
    let windows = backend.attr(adapter, "time_windows")?;
    let constraints = backend.list()?;
    let count = backend.call_len(&windows, len_function)?;
    for index in 0..count.saturating_sub(1) {
        let current = backend.get_item(&windows, index)?;
        let successor = backend.get_item(&windows, index + 1)?;

        let current_end = backend.attr(&current, "end")?;
        let successor_start = backend.attr(&successor, "start")?;
        let shifted_start = backend.add(&successor_start, &tolerance(backend)?)?;
        let is_satisfied = backend.less_equal_value(&current_end, &shifted_start)?;

        let append = backend.attr(&constraints, "append")?;
        let constructor = backend.global(namespace, "TimeOrderPair")?;
        let predecessor_start = backend.attr(&current, "start")?;
        let predecessor_end = backend.attr(&current, "end")?;
        let successor_start = backend.attr(&successor, "start")?;
        let successor_end = backend.attr(&successor, "end")?;
        let record = backend.call(
            &constructor,
            &[],
            &[
                ("predecessor_window_start", predecessor_start),
                ("predecessor_window_end", predecessor_end),
                ("successor_window_start", successor_start),
                ("successor_window_end", successor_end),
                ("is_satisfied", is_satisfied),
            ],
        )?;
        backend.call(&append, std::slice::from_ref(&record), &[])?;
    }
    tuple_from_values(backend, namespace, &constraints)
}

/// 筛选未满足的顺序记录 / Filter unsatisfied order records.
pub fn unsatisfied_records<B: OrderConstraintBackend>(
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

/// 按宿主的 `all` 与字段属性协议判断顺序是否满足。
/// Check order satisfaction through host `all` and field-attribute protocols.
pub fn records_are_satisfied<B: OrderConstraintBackend>(
    backend: &B,
    records: &B::Object,
    all_function: &B::Object,
) -> Result<B::Object, B::Error> {
    backend.all_satisfied(records, all_function)
}

/// 按原 f-string 协议生成约束名称 / Build a constraint name with the original f-string protocols.
pub fn constraint_name<B: OrderConstraintBackend>(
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
