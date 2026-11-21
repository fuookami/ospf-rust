//! 生产聚合键的惰性宿主协议。 / Lazy host protocol for produce aggregation keys.

/// 聚合键操作所需的宿主协议。 / Host operations required by aggregation key queries.
pub trait ProduceAggregationKeyHost {
    /// 原始分配集合。 / Original assignment collection.
    type Assignments;
    /// 原始分配记录。 / Original assignment record.
    type Assignment;
    /// 原始键对象。 / Original key object.
    type Key;
    /// 有序去重容器。 / Ordered uniqueness container.
    type Keys;
    /// 查询结果。 / Query result.
    type Output;
    /// 惰性记录迭代器。 / Lazy assignment iterator.
    type Iter: Iterator<Item = Result<Self::Assignment, Self::Error>>;
    /// 宿主错误。 / Host error.
    type Error;

    /// 获取原始记录的迭代器。 / Obtain an iterator over original records.
    fn assignments(&self, assignments: &Self::Assignments) -> Result<Self::Iter, Self::Error>;
    /// 创建有序去重容器。 / Create an ordered uniqueness container.
    fn empty_keys(&self) -> Result<Self::Keys, Self::Error>;
    /// 惰性读取目标字段；`empty_default` 选择缺失时的空字符串。 /
    /// Lazily read the target field; `empty_default` selects an empty-string default.
    fn key(
        &self,
        assignment: &Self::Assignment,
        empty_default: bool,
    ) -> Result<Self::Key, Self::Error>;
    /// 判断键是否为宿主的空值。 / Check whether a key is the host's null value.
    fn is_none(&self, key: &Self::Key) -> bool;
    /// 按宿主哈希和相等协议插入键。 / Insert a key using host hashing and equality.
    fn insert(&self, keys: &mut Self::Keys, key: &Self::Key) -> Result<(), Self::Error>;
    /// 按首次出现顺序返回原键对象。 / Return original keys in first-seen order.
    fn finish(&self, keys: Self::Keys) -> Result<Self::Output, Self::Error>;
    /// 映射生成器内部错误。 / Map errors from the generator body.
    fn generator_error(&self, error: Self::Error) -> Self::Error {
        error
    }
    /// 保留迭代器异常期间可见的宿主状态。 / Retain host state visible during an iterator error.
    fn retain_iterator_error(
        &self,
        error: Self::Error,
        previous: Option<Self::Assignment>,
        iterator: Self::Iter,
    ) -> Self::Error {
        drop(previous);
        drop(iterator);
        error
    }
    /// 是否先释放迭代器再释放最后一条记录。 / Whether the iterator is released before the last record.
    fn iterator_first(&self) -> bool;
    /// 插入失败时是否先释放迭代器。 / Whether the iterator is released first after an insertion error.
    fn error_iterator_first(&self) -> bool;
}

/// 按旧聚合语义惰性读取并去重指定键。 / Lazily read and deduplicate keys using the legacy aggregation semantics.
pub fn aggregation_keys<H: ProduceAggregationKeyHost>(
    host: &H,
    assignments: &H::Assignments,
) -> Result<H::Output, H::Error> {
    let mut iterator = host.assignments(assignments)?;
    let mut keys = host.empty_keys()?;
    let mut previous = None;
    while let Some(item) = iterator.next() {
        let assignment = match item {
            Ok(assignment) => {
                previous = Some(assignment);
                previous
                    .as_ref()
                    .expect("assignment was inserted immediately before use")
            }
            Err(error) => {
                let error = host.generator_error(error);
                return Err(host.retain_iterator_error(error, previous, iterator));
            }
        };
        let checked = host
            .key(assignment, false)
            .map_err(|error| host.generator_error(error))?;
        let absent = host.is_none(&checked);
        drop(checked);
        if !absent {
            let key = host
                .key(assignment, true)
                .map_err(|error| host.generator_error(error))?;
            let inserted = host.insert(&mut keys, &key);
            drop(key);
            if let Err(error) = inserted {
                if host.error_iterator_first() {
                    drop(iterator);
                    drop(previous);
                } else {
                    drop(previous);
                    drop(iterator);
                }
                return Err(error);
            }
        }
    }
    if host.iterator_first() {
        drop(iterator);
        drop(previous);
    } else {
        drop(previous);
        drop(iterator);
    }
    host.finish(keys)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashSet;

    use super::{ProduceAggregationKeyHost, aggregation_keys};

    struct Host {
        events: RefCell<Vec<String>>,
    }

    impl ProduceAggregationKeyHost for Host {
        type Assignments = Vec<Option<String>>;
        type Assignment = Option<String>;
        type Key = Option<String>;
        type Keys = RefCell<(HashSet<String>, Vec<String>)>;
        type Output = Vec<String>;
        type Iter = std::vec::IntoIter<Result<Self::Assignment, Self::Error>>;
        type Error = ();

        fn assignments(&self, assignments: &Self::Assignments) -> Result<Self::Iter, Self::Error> {
            Ok(assignments
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn empty_keys(&self) -> Result<Self::Keys, Self::Error> {
            Ok(RefCell::new((HashSet::new(), Vec::new())))
        }

        fn key(
            &self,
            assignment: &Self::Assignment,
            empty_default: bool,
        ) -> Result<Self::Key, Self::Error> {
            self.events
                .borrow_mut()
                .push(format!("read:{empty_default}"));
            Ok(assignment.clone())
        }

        fn is_none(&self, key: &Self::Key) -> bool {
            key.is_none()
        }

        fn insert(&self, keys: &mut Self::Keys, key: &Self::Key) -> Result<(), Self::Error> {
            let key = key.as_ref().unwrap();
            let mut keys = keys.borrow_mut();
            if keys.0.insert(key.clone()) {
                keys.1.push(key.clone());
            }
            Ok(())
        }

        fn finish(&self, keys: Self::Keys) -> Result<Self::Output, Self::Error> {
            Ok(keys.into_inner().1)
        }

        fn iterator_first(&self) -> bool {
            true
        }

        fn error_iterator_first(&self) -> bool {
            true
        }
    }

    #[test]
    fn reads_only_present_keys_twice_and_keeps_first_occurrence() {
        let host = Host {
            events: RefCell::new(Vec::new()),
        };
        let assignments = vec![Some("a".into()), None, Some("a".into()), Some("b".into())];
        assert_eq!(aggregation_keys(&host, &assignments).unwrap(), ["a", "b"]);
        assert_eq!(
            host.events.into_inner(),
            [
                "read:false",
                "read:true",
                "read:false",
                "read:false",
                "read:true",
                "read:false",
                "read:true",
            ]
        );
    }
}
