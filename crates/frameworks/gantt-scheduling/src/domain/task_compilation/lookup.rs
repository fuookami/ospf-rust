//! 任务编译聚合查询 / Task-compilation aggregation queries.

/// 查询使用的字段 / Fields used by aggregation queries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LookupField {
    /// 任务键 / Task key.
    TaskKey,
    /// 资源键 / Resource key.
    ResourceKey,
    /// 窗口起点 / Window start.
    WindowStart,
    /// 窗口终点 / Window end.
    WindowEnd,
}

/// 字段、比较与迭代协议由调用边界提供。 /
/// The calling boundary supplies field, comparison and iteration protocols.
pub trait LookupBackend {
    /// 输入集合 / Input collection.
    type Sequence;
    /// 原始记录 / Original record.
    type Item: Clone;
    /// 原始字段值 / Original field value.
    type Value;
    /// 原始比较结果 / Original comparison result.
    type Comparison;
    /// 保持惰性的记录迭代器 / Lazy iterator over records.
    type Iter: Iterator<Item = Result<Self::Item, Self::Error>>;
    /// 调用方错误 / Caller error.
    type Error;

    /// 按输入顺序读取记录 / Iterate over records in input order.
    fn items(&self, items: &Self::Sequence) -> Result<Self::Iter, Self::Error>;
    /// 读取字段；缺失时使用调用方的空值。 / Read a field, using the caller's null for a missing field.
    fn field(&self, item: &Self::Item, field: LookupField) -> Result<Self::Value, Self::Error>;
    /// 读取匹配任务的优先级 / Read the priority of a matching task.
    fn priority(&self, task: &Self::Item) -> Result<Self::Value, Self::Error>;
    /// 保留原始相等比较结果 / Compare for equality without coercing the result.
    fn equal(
        &self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Comparison, Self::Error>;
    /// 按调用方协议计算真值 / Evaluate truth using the caller's protocol.
    fn truth(&self, comparison: &Self::Comparison) -> Result<bool, Self::Error>;
    /// 映射生成器主体错误 / Map errors originating inside a generator body.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

fn matches<B: LookupBackend>(
    backend: &B,
    item: &B::Item,
    field: LookupField,
    expected: &B::Value,
) -> Result<bool, B::Error> {
    let actual = backend.field(item, field)?;
    let comparison = backend.equal(&actual, expected)?;
    drop(actual);
    let matched = backend.truth(&comparison)?;
    drop(comparison);
    Ok(matched)
}

/// 按键返回首个原始记录 / Return the first original record matching a key.
pub fn find_by_key<B: LookupBackend>(
    backend: &B,
    items: &B::Sequence,
    field: LookupField,
    key: &B::Value,
) -> Result<Option<B::Item>, B::Error> {
    let mut previous = None;
    for item in backend.items(items)? {
        let item = previous.insert(item?);
        if matches(backend, item, field, key)? {
            return Ok(Some(item.clone()));
        }
    }
    Ok(None)
}

/// 按键筛选原始记录，保留顺序和重复项。 /
/// Filter original records by key, retaining order and duplicates.
pub fn filter_by_key<B: LookupBackend>(
    backend: &B,
    items: &B::Sequence,
    field: LookupField,
    key: &B::Value,
) -> Result<Vec<B::Item>, B::Error> {
    let mut result = Vec::new();
    let mut previous = None;
    for item in backend.items(items)? {
        let item = previous.insert(item.map_err(|error| backend.generator_body_error(error))?);
        if matches(backend, item, field, key)
            .map_err(|error| backend.generator_body_error(error))?
        {
            result.push(item.clone());
        }
    }
    Ok(result)
}

/// 读取首个匹配任务的优先级 / Read the priority of the first matching task.
pub fn task_priority<B: LookupBackend>(
    backend: &B,
    tasks: &B::Sequence,
    key: &B::Value,
) -> Result<Option<B::Value>, B::Error> {
    match find_by_key(backend, tasks, LookupField::TaskKey, key)? {
        Some(task) => backend.priority(&task).map(Some),
        None => Ok(None),
    }
}

/// 按资源及窗口返回首个容量记录 / Return the first capacity matching resource and window.
pub fn find_capacity<B: LookupBackend>(
    backend: &B,
    capacities: &B::Sequence,
    resource: &B::Value,
    start: &B::Value,
    end: &B::Value,
) -> Result<Option<B::Item>, B::Error> {
    let mut previous = None;
    for capacity in backend.items(capacities)? {
        let capacity = previous.insert(capacity?);
        if matches(backend, capacity, LookupField::ResourceKey, resource)?
            && matches(backend, capacity, LookupField::WindowStart, start)?
            && matches(backend, capacity, LookupField::WindowEnd, end)?
        {
            return Ok(Some(capacity.clone()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct Record {
        id: usize,
        task: Option<&'static str>,
        resource: Option<&'static str>,
        start: Option<&'static str>,
        end: Option<&'static str>,
        priority: Option<&'static str>,
    }

    struct Backend;

    impl LookupBackend for Backend {
        type Sequence = Vec<Record>;
        type Item = Record;
        type Value = Option<&'static str>;
        type Comparison = bool;
        type Iter = std::vec::IntoIter<Result<Record, Infallible>>;
        type Error = Infallible;

        fn items(&self, items: &Self::Sequence) -> Result<Self::Iter, Self::Error> {
            Ok(items
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn field(&self, item: &Record, field: LookupField) -> Result<Self::Value, Self::Error> {
            Ok(match field {
                LookupField::TaskKey => item.task,
                LookupField::ResourceKey => item.resource,
                LookupField::WindowStart => item.start,
                LookupField::WindowEnd => item.end,
            })
        }

        fn priority(&self, task: &Record) -> Result<Self::Value, Self::Error> {
            Ok(task.priority)
        }

        fn equal(&self, left: &Self::Value, right: &Self::Value) -> Result<bool, Self::Error> {
            Ok(left == right)
        }

        fn truth(&self, comparison: &bool) -> Result<bool, Self::Error> {
            Ok(*comparison)
        }
    }

    fn record(id: usize, task: Option<&'static str>, resource: Option<&'static str>) -> Record {
        Record {
            id,
            task,
            resource,
            start: Some("start"),
            end: Some("end"),
            priority: Some(if id == 1 { "first" } else { "later" }),
        }
    }

    #[test]
    fn keeps_first_match_filter_order_and_missing_keys() {
        let records = vec![
            record(1, Some("task"), None),
            record(2, Some("task"), Some("resource")),
            record(3, None, Some("resource")),
        ];
        assert_eq!(
            find_by_key(&Backend, &records, LookupField::TaskKey, &Some("task"))
                .unwrap()
                .unwrap()
                .id,
            1
        );
        assert_eq!(
            task_priority(&Backend, &records, &Some("task")).unwrap(),
            Some(Some("first"))
        );
        let filtered = filter_by_key(
            &Backend,
            &records,
            LookupField::ResourceKey,
            &Some("resource"),
        )
        .unwrap();
        assert_eq!(
            filtered.iter().map(|record| record.id).collect::<Vec<_>>(),
            [2, 3]
        );
        assert_eq!(
            find_by_key(&Backend, &records, LookupField::TaskKey, &None)
                .unwrap()
                .unwrap()
                .id,
            3
        );
    }

    #[test]
    fn finds_first_exact_capacity() {
        let records = vec![
            record(1, None, Some("other")),
            record(2, None, Some("resource")),
            record(3, None, Some("resource")),
        ];
        assert_eq!(
            find_capacity(
                &Backend,
                &records,
                &Some("resource"),
                &Some("start"),
                &Some("end"),
            )
            .unwrap()
            .unwrap()
            .id,
            2
        );
        assert!(
            find_capacity(
                &Backend,
                &records,
                &Some("resource"),
                &Some("start"),
                &Some("missing"),
            )
            .unwrap()
            .is_none()
        );
    }
}
