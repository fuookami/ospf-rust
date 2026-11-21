//! 任务影子价格消费的有序编排。 / Ordered task shadow-price consumption.

/// 消费入口的错误与任务数推断合同。 / Error and task-count inference contracts of the consumer entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskShadowConsumerKind {
    /// 公开元模型入口。 / Public meta-model entry.
    Public,
    /// 返回结构化结果的三元组入口。 / Triad entry returning a structured result.
    Triad,
}

/// 需要在宿主调用帧保留的局部值。 / Locals retained in the host call frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum TaskShadowConsumerLocal {
    /// 已收集的约束名。 / Collected constraint names.
    Names,
    /// 排序后的未知约束。 / Sorted unknown constraints.
    Unknown,
    /// 推断出的任务数。 / Inferred task count.
    InferredCount,
    /// 实际使用的任务数。 / Selected task count.
    Count,
    /// 已提取的价格。 / Extracted prices.
    Prices,
}

/// 任务影子价格消费使用的宿主对象和集合协议。 / Host object and collection protocols used by task shadow-price consumption.
pub trait TaskShadowConsumerRuntime {
    /// 宿主值。 / Host value.
    type Value: Clone;
    /// 宿主迭代器。 / Host iterator.
    type Iterator;
    /// 宿主错误。 / Host error.
    type Error;

    /// 保留已赋给宿主局部变量的值。 / Retain a value assigned to a host local.
    fn remember(
        &mut self,
        local: TaskShadowConsumerLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 迭代公开元模型的约束条目。 / Iterate public meta-model constraint items.
    fn public_items(&mut self, model: &Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 读取并按宿主协议解包下一个键值对。 / Read and unpack the next pair using host protocols.
    fn next_pair(
        &mut self,
        iterator: &mut Self::Iterator,
    ) -> Result<Option<(Self::Value, Self::Value)>, Self::Error>;
    /// 检查条目是否为宿主字典。 / Check whether an item is a host dictionary.
    fn is_constraint_dict(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 创建空的约束名列表。 / Create an empty constraint-name list.
    fn empty_names(&mut self) -> Result<Self::Value, Self::Error>;
    /// 追加约束名。 / Append a constraint name.
    fn append_name(&mut self, names: &Self::Value, name: &Self::Value) -> Result<(), Self::Error>;
    /// 按宿主列表协议读取三元组约束名。 / Read triad constraint names using the host list protocol.
    fn triad_names(&mut self, triad: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 取得宿主排序函数。 / Obtain the host sorting function.
    fn sorter(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主集合协议构造名称集合。 / Build a name set using host protocols.
    fn name_set(&mut self, names: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主减法协议计算名称差集。 / Subtract name sets using host protocols.
    fn subtract_names(
        &mut self,
        dual_names: &Self::Value,
        constraint_names: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主排序协议排序。 / Sort using the host protocol.
    fn sort(
        &mut self,
        sorter: &Self::Value,
        values: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主真值协议判断。 / Check truth using the host protocol.
    fn truth(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 返回未知约束失败。 / Return an unknown-constraint failure.
    fn unknown_result(
        &mut self,
        kind: TaskShadowConsumerKind,
        names: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 返回缺失对偶失败。 / Return a missing-duals failure.
    fn missing_result(&mut self, kind: TaskShadowConsumerKind) -> Result<Self::Value, Self::Error>;
    /// 根据约束名称推断任务数。 / Infer the task count from constraint names.
    fn infer_count(&mut self, names: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 取得价格提取函数。 / Obtain the price extraction callable.
    fn extractor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主枚举协议迭代行位置和名称。 / Iterate row positions and names using host enumeration.
    fn indexed_names(&mut self, names: &Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 创建空映射。 / Create an empty mapping.
    fn empty_map(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主映射协议插入条目。 / Insert an entry using the host mapping protocol.
    fn insert(
        &mut self,
        mapping: &Self::Value,
        key: &Self::Value,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 调用价格提取函数。 / Invoke the price extraction callable.
    fn extract(
        &mut self,
        extractor: &Self::Value,
        count: &Self::Value,
        duals: &Self::Value,
        indices: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 将三元组入口内的指定提取错误映射为失败。 / Map designated triad extraction errors to failures.
    fn map_extraction_error(&mut self, error: Self::Error) -> Result<Self::Value, Self::Error>;
    /// 取得结构化成功结果的构造器。 / Obtain the structured success constructor.
    fn success_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 读取并迭代已排序的价格条目。 / Read and iterate sorted price items.
    fn sorted_price_items(&mut self, prices: &Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 按宿主格式化协议构造任务行名称。 / Format a task-row name using the host protocol.
    fn task_name(&mut self, index: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 包装结构化成功结果。 / Wrap a structured success result.
    fn success(
        &mut self,
        constructor: &Self::Value,
        prices: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

// 失败时按宿主推导式的清理顺序释放迭代器和局部值。 /
// On failure, drop the iterator and locals in host-comprehension cleanup order.
struct PairIteration<I, V> {
    iterator: I,
    second: Option<V>,
    first: Option<V>,
}

/// 通过上游领域编排消费真实对偶，同时保留两个入口原有的调用顺序。
/// Consume real duals through upstream domain orchestration, retaining each entry's original call order.
pub fn consume_task_shadow_prices<R: TaskShadowConsumerRuntime>(
    runtime: &mut R,
    kind: TaskShadowConsumerKind,
    model: &R::Value,
    duals: Option<&R::Value>,
    requested_count: Option<&R::Value>,
) -> Result<R::Value, R::Error> {
    use TaskShadowConsumerKind as Kind;
    use TaskShadowConsumerLocal as Local;

    let names = match kind {
        Kind::Public => {
            let mut items = PairIteration {
                iterator: runtime.public_items(model)?,
                second: None,
                first: None,
            };
            let names = runtime.empty_names()?;
            while let Some((name, data)) = runtime.next_pair(&mut items.iterator)? {
                let name = items.first.insert(name);
                let data = items.second.insert(data);
                if runtime.is_constraint_dict(&data)? {
                    runtime.append_name(&names, &name)?;
                }
            }
            let PairIteration {
                iterator,
                second,
                first,
            } = items;
            drop(iterator);
            drop(first);
            drop(second);
            names
        }
        Kind::Triad => runtime.triad_names(model)?,
    };
    runtime.remember(Local::Names, &names)?;
    let Some(duals) = duals else {
        return runtime.missing_result(kind);
    };

    let sorter = runtime.sorter()?;
    let dual_names = runtime.name_set(duals)?;
    let constraint_names = runtime.name_set(&names)?;
    let difference = runtime.subtract_names(&dual_names, &constraint_names)?;
    drop(constraint_names);
    drop(dual_names);
    let unknown = runtime.sort(&sorter, &difference)?;
    drop(difference);
    drop(sorter);
    runtime.remember(Local::Unknown, &unknown)?;
    if runtime.truth(&unknown)? {
        return runtime.unknown_result(kind, &unknown);
    }

    let count = match (kind, requested_count) {
        (Kind::Triad, Some(count)) => count.clone(),
        (_, requested) => {
            let inferred = runtime.infer_count(&names)?;
            runtime.remember(Local::InferredCount, &inferred)?;
            requested.cloned().unwrap_or(inferred)
        }
    };
    runtime.remember(Local::Count, &count)?;

    let extracted = (|| {
        let extractor = runtime.extractor()?;
        let mut rows = PairIteration {
            iterator: runtime.indexed_names(&names)?,
            second: None,
            first: None,
        };
        let indices = runtime.empty_map()?;
        while let Some((index, name)) = runtime.next_pair(&mut rows.iterator)? {
            let index = rows.first.insert(index);
            let name = rows.second.insert(name);
            runtime.insert(&indices, &name, &index)?;
        }
        let PairIteration {
            iterator,
            second,
            first,
        } = rows;
        drop(iterator);
        drop(second);
        drop(first);
        runtime.extract(&extractor, &count, duals, &indices)
    })();
    let prices = match extracted {
        Ok(prices) => prices,
        Err(error) if kind == Kind::Triad => return runtime.map_extraction_error(error),
        Err(error) => return Err(error),
    };
    runtime.remember(Local::Prices, &prices)?;
    let constructor = if kind == Kind::Triad {
        Some(runtime.success_constructor()?)
    } else {
        None
    };
    let mut items = PairIteration {
        iterator: runtime.sorted_price_items(&prices)?,
        second: None,
        first: None,
    };
    let result = runtime.empty_map()?;
    while let Some((index, price)) = runtime.next_pair(&mut items.iterator)? {
        let index = items.first.insert(index);
        let price = items.second.insert(price);
        let name = runtime.task_name(&index)?;
        runtime.insert(&result, &name, &price)?;
    }
    let PairIteration {
        iterator,
        second,
        first,
    } = items;
    drop(iterator);
    drop(second);
    drop(first);
    match constructor {
        Some(constructor) => runtime.success(&constructor, &result),
        None => Ok(result),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        events: Vec<&'static str>,
        unknown: bool,
        extraction_fails: bool,
    }

    impl TaskShadowConsumerRuntime for Host {
        type Value = &'static str;
        type Iterator = std::vec::IntoIter<(&'static str, &'static str)>;
        type Error = &'static str;

        fn remember(&mut self, _: TaskShadowConsumerLocal, _: &&str) -> Result<(), Self::Error> {
            Ok(())
        }
        fn public_items(&mut self, _: &&str) -> Result<Self::Iterator, Self::Error> {
            self.events.push("public-items");
            Ok(vec![("row", "dict"), ("ignored", "other")].into_iter())
        }
        fn next_pair(
            &mut self,
            iter: &mut Self::Iterator,
        ) -> Result<Option<(&'static str, &'static str)>, Self::Error> {
            Ok(iter.next())
        }
        fn is_constraint_dict(&mut self, value: &&str) -> Result<bool, Self::Error> {
            Ok(*value == "dict")
        }
        fn empty_names(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("names")
        }
        fn append_name(&mut self, _: &&str, name: &&str) -> Result<(), Self::Error> {
            assert_eq!(*name, "row");
            Ok(())
        }
        fn triad_names(&mut self, _: &&str) -> Result<Self::Value, Self::Error> {
            self.events.push("triad-names");
            Ok("names")
        }
        fn sorter(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("sorter")
        }
        fn name_set(&mut self, _: &&str) -> Result<Self::Value, Self::Error> {
            Ok("set")
        }
        fn subtract_names(&mut self, _: &&str, _: &&str) -> Result<Self::Value, Self::Error> {
            Ok("difference")
        }
        fn sort(&mut self, _: &&str, _: &&str) -> Result<Self::Value, Self::Error> {
            Ok("unknown")
        }
        fn truth(&mut self, _: &&str) -> Result<bool, Self::Error> {
            Ok(self.unknown)
        }
        fn unknown_result(
            &mut self,
            _: TaskShadowConsumerKind,
            _: &&str,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("unknown");
            Ok("unknown-result")
        }
        fn missing_result(
            &mut self,
            _: TaskShadowConsumerKind,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("missing");
            Ok("missing-result")
        }
        fn infer_count(&mut self, _: &&str) -> Result<Self::Value, Self::Error> {
            self.events.push("infer");
            Ok("inferred")
        }
        fn extractor(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("extractor");
            Ok("extractor")
        }
        fn indexed_names(&mut self, _: &&str) -> Result<Self::Iterator, Self::Error> {
            self.events.push("indexed-names");
            Ok(vec![("index", "row")].into_iter())
        }
        fn empty_map(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("map")
        }
        fn insert(&mut self, _: &&str, key: &&str, value: &&str) -> Result<(), Self::Error> {
            self.events.push(if *key == "row" && *value == "index" {
                "insert-index"
            } else {
                "insert-price"
            });
            Ok(())
        }
        fn extract(
            &mut self,
            _: &&str,
            count: &&str,
            _: &&str,
            _: &&str,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push(if *count == "explicit" {
                "explicit"
            } else {
                "inferred"
            });
            if self.extraction_fails {
                Err("failed")
            } else {
                Ok("prices")
            }
        }
        fn map_extraction_error(&mut self, error: Self::Error) -> Result<Self::Value, Self::Error> {
            assert_eq!(error, "failed");
            self.events.push("mapped");
            Ok("mapped-result")
        }
        fn success_constructor(&mut self) -> Result<Self::Value, Self::Error> {
            self.events.push("success-constructor");
            Ok("success")
        }
        fn sorted_price_items(&mut self, _: &&str) -> Result<Self::Iterator, Self::Error> {
            self.events.push("sorted-prices");
            Ok(vec![("index", "price")].into_iter())
        }
        fn task_name(&mut self, _: &&str) -> Result<Self::Value, Self::Error> {
            Ok("task-name")
        }
        fn success(&mut self, _: &&str, _: &&str) -> Result<Self::Value, Self::Error> {
            Ok("success-result")
        }
    }

    #[test]
    fn public_infers_even_with_an_explicit_count_but_triad_does_not() {
        let mut public = Host::default();
        assert_eq!(
            consume_task_shadow_prices(
                &mut public,
                TaskShadowConsumerKind::Public,
                &"model",
                Some(&"duals"),
                Some(&"explicit")
            ),
            Ok("map")
        );
        assert_eq!(
            public.events,
            [
                "public-items",
                "infer",
                "extractor",
                "indexed-names",
                "insert-index",
                "explicit",
                "sorted-prices",
                "insert-price"
            ]
        );
        let mut triad = Host::default();
        assert_eq!(
            consume_task_shadow_prices(
                &mut triad,
                TaskShadowConsumerKind::Triad,
                &"model",
                Some(&"duals"),
                Some(&"explicit")
            ),
            Ok("success-result")
        );
        assert_eq!(
            triad.events,
            [
                "triad-names",
                "extractor",
                "indexed-names",
                "insert-index",
                "explicit",
                "success-constructor",
                "sorted-prices",
                "insert-price"
            ]
        );
    }

    #[test]
    fn failures_stop_before_later_callbacks_and_only_triad_maps_extraction_errors() {
        let mut missing = Host::default();
        assert_eq!(
            consume_task_shadow_prices(
                &mut missing,
                TaskShadowConsumerKind::Triad,
                &"model",
                None,
                None
            ),
            Ok("missing-result")
        );
        assert_eq!(missing.events, ["triad-names", "missing"]);
        let mut unknown = Host {
            unknown: true,
            ..Host::default()
        };
        assert_eq!(
            consume_task_shadow_prices(
                &mut unknown,
                TaskShadowConsumerKind::Public,
                &"model",
                Some(&"duals"),
                None
            ),
            Ok("unknown-result")
        );
        assert_eq!(unknown.events, ["public-items", "unknown"]);
        let mut failed = Host {
            extraction_fails: true,
            ..Host::default()
        };
        assert_eq!(
            consume_task_shadow_prices(
                &mut failed,
                TaskShadowConsumerKind::Triad,
                &"model",
                Some(&"duals"),
                None
            ),
            Ok("mapped-result")
        );
        assert!(failed.events.ends_with(&["inferred", "mapped"]));
        let mut public_failed = Host {
            extraction_fails: true,
            ..Host::default()
        };
        assert_eq!(
            consume_task_shadow_prices(
                &mut public_failed,
                TaskShadowConsumerKind::Public,
                &"model",
                Some(&"duals"),
                None
            ),
            Err("failed")
        );
    }
}
