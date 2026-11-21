//! 任务影子价格输入的宿主协议与有序准备。 / Host protocols and ordered preparation of task shadow-price inputs.

/// 输入准备所需的宿主数值、集合和回调协议。 / Host numeric, collection and callback protocols for input preparation.
pub trait TaskShadowInputRuntime {
    /// 宿主对象。 / Host value.
    type Value;
    /// 宿主迭代器。 / Host iterator.
    type Iterator;
    /// 宿主错误。 / Host error.
    type Error;

    /// 构造整数零。 / Construct integer zero.
    fn zero(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主协议比较两个对象。 / Compare two values using the host protocol.
    fn less_than(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 检查宿主真值。 / Check the host truth value.
    fn truth(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 复制约束索引映射。 / Copy the constraint-index mapping.
    fn copy_indices(&mut self, indices: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 在宿主帧中保留索引映射。 / Retain the index mapping in the host frame.
    fn retain_indices(&mut self, indices: &Self::Value) -> Result<(), Self::Error>;
    /// 使用宿主惰性回调检查索引。 / Check indices with the host's lazy callback.
    fn any_negative_index(&mut self, indices: &Self::Value) -> Result<bool, Self::Error>;
    /// 创建约束名迭代器。 / Create the constraint-name iterator.
    fn names(&mut self, indices: &Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 获取下一个约束名。 / Obtain the next constraint name.
    fn next_name(
        &mut self,
        iterator: &mut Self::Iterator,
    ) -> Result<Option<Self::Value>, Self::Error>;
    /// 创建空对偶向量。 / Create an empty dual vector.
    fn empty_vector(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按名称读取并转换对偶值。 / Read and convert the dual value for a name.
    fn dual_value(
        &mut self,
        duals: &Self::Value,
        name: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 向对偶向量追加值。 / Append a value to the dual vector.
    fn append(&mut self, vector: &Self::Value, value: &Self::Value) -> Result<(), Self::Error>;
}

/// 输入准备错误。 / Task shadow-price input preparation errors.
#[derive(Debug, PartialEq, Eq)]
pub enum TaskShadowInputError<E> {
    /// 任务数为负。 / The task count is negative.
    NegativeTaskCount,
    /// 约束索引为负。 / A constraint index is negative.
    NegativeIndex,
    /// 宿主协议失败。 / A host protocol failed.
    Host(E),
}

// 字段析构顺序对应宿主列表推导式的异常清理顺序。 /
// Field drop order follows the host list-comprehension cleanup order on error.
struct DualPreparation<I, V> {
    names: I,
    vector: V,
    current_name: Option<V>,
}

/// 返回原始比较对象，供宿主惰性回调消费。 / Return the raw comparison for the host's lazy callback.
pub fn task_shadow_less_than_zero<R: TaskShadowInputRuntime>(
    runtime: &mut R,
    value: &R::Value,
) -> Result<R::Value, R::Error> {
    let zero = runtime.zero()?;
    runtime.less_than(value, &zero)
}

/// 依次校验任务数和索引，再按源行顺序准备对偶向量。 /
/// Validate task count and indices in order, then prepare duals in source-row order.
pub fn prepare_task_shadow_input<R: TaskShadowInputRuntime>(
    runtime: &mut R,
    task_count: &R::Value,
    duals: &R::Value,
    source_indices: &R::Value,
) -> Result<(R::Value, R::Value), TaskShadowInputError<R::Error>> {
    let comparison =
        task_shadow_less_than_zero(runtime, task_count).map_err(TaskShadowInputError::Host)?;
    let negative = runtime
        .truth(&comparison)
        .map_err(TaskShadowInputError::Host)?;
    drop(comparison);
    if negative {
        return Err(TaskShadowInputError::NegativeTaskCount);
    }

    let indices = runtime
        .copy_indices(source_indices)
        .map_err(TaskShadowInputError::Host)?;
    runtime
        .retain_indices(&indices)
        .map_err(TaskShadowInputError::Host)?;
    if runtime
        .any_negative_index(&indices)
        .map_err(TaskShadowInputError::Host)?
    {
        return Err(TaskShadowInputError::NegativeIndex);
    }

    let mut preparation = DualPreparation {
        names: runtime
            .names(&indices)
            .map_err(TaskShadowInputError::Host)?,
        vector: runtime.empty_vector().map_err(TaskShadowInputError::Host)?,
        current_name: None,
    };
    while let Some(name) = runtime
        .next_name(&mut preparation.names)
        .map_err(TaskShadowInputError::Host)?
    {
        let name = preparation.current_name.insert(name);
        let value = runtime
            .dual_value(duals, name)
            .map_err(TaskShadowInputError::Host)?;
        runtime
            .append(&preparation.vector, &value)
            .map_err(TaskShadowInputError::Host)?;
    }
    let DualPreparation {
        names,
        vector,
        current_name,
    } = preparation;
    drop(names);
    drop(current_name);
    Ok((indices, vector))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    enum Value {
        Count(i32),
        Zero,
        Comparison(bool),
        Indices,
        Duals,
        Name(usize),
        Vector,
        Dual(usize),
    }

    struct Runtime {
        events: Vec<String>,
        negative_index: bool,
        fail_dual: bool,
    }

    impl TaskShadowInputRuntime for Runtime {
        type Value = Value;
        type Iterator = std::ops::Range<usize>;
        type Error = &'static str;

        fn zero(&mut self) -> Result<Value, Self::Error> {
            self.events.push("zero".into());
            Ok(Value::Zero)
        }
        fn less_than(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.events.push("compare".into());
            assert_eq!(*right, Value::Zero);
            let Value::Count(count) = left else {
                panic!("expected count")
            };
            Ok(Value::Comparison(*count < 0))
        }
        fn truth(&mut self, value: &Value) -> Result<bool, Self::Error> {
            self.events.push("truth".into());
            let Value::Comparison(value) = value else {
                panic!("expected comparison")
            };
            Ok(*value)
        }
        fn copy_indices(&mut self, _: &Value) -> Result<Value, Self::Error> {
            self.events.push("copy".into());
            Ok(Value::Indices)
        }
        fn retain_indices(&mut self, _: &Value) -> Result<(), Self::Error> {
            self.events.push("retain".into());
            Ok(())
        }
        fn any_negative_index(&mut self, _: &Value) -> Result<bool, Self::Error> {
            self.events.push("any".into());
            Ok(self.negative_index)
        }
        fn names(&mut self, _: &Value) -> Result<Self::Iterator, Self::Error> {
            self.events.push("names".into());
            Ok(0..2)
        }
        fn next_name(
            &mut self,
            iterator: &mut Self::Iterator,
        ) -> Result<Option<Value>, Self::Error> {
            Ok(iterator.next().map(Value::Name))
        }
        fn empty_vector(&mut self) -> Result<Value, Self::Error> {
            self.events.push("vector".into());
            Ok(Value::Vector)
        }
        fn dual_value(&mut self, _: &Value, name: &Value) -> Result<Value, Self::Error> {
            let Value::Name(index) = name else {
                panic!("expected name")
            };
            self.events.push(format!("dual:{index}"));
            if self.fail_dual {
                Err("dual failed")
            } else {
                Ok(Value::Dual(*index))
            }
        }
        fn append(&mut self, _: &Value, value: &Value) -> Result<(), Self::Error> {
            let Value::Dual(index) = value else {
                panic!("expected dual")
            };
            self.events.push(format!("append:{index}"));
            Ok(())
        }
    }

    fn runtime() -> Runtime {
        Runtime {
            events: Vec::new(),
            negative_index: false,
            fail_dual: false,
        }
    }

    #[test]
    fn prepares_duals_in_row_order() {
        let mut host = runtime();
        assert_eq!(
            prepare_task_shadow_input(&mut host, &Value::Count(2), &Value::Duals, &Value::Indices),
            Ok((Value::Indices, Value::Vector))
        );
        assert_eq!(
            host.events,
            [
                "zero", "compare", "truth", "copy", "retain", "any", "names", "vector", "dual:0",
                "append:0", "dual:1", "append:1"
            ]
        );
    }

    #[test]
    fn negative_inputs_stop_before_later_callbacks() {
        let mut host = runtime();
        assert_eq!(
            prepare_task_shadow_input(&mut host, &Value::Count(-1), &Value::Duals, &Value::Indices),
            Err(TaskShadowInputError::NegativeTaskCount)
        );
        assert_eq!(host.events, ["zero", "compare", "truth"]);

        let mut host = runtime();
        host.negative_index = true;
        assert_eq!(
            prepare_task_shadow_input(&mut host, &Value::Count(0), &Value::Duals, &Value::Indices),
            Err(TaskShadowInputError::NegativeIndex)
        );
        assert_eq!(
            host.events,
            ["zero", "compare", "truth", "copy", "retain", "any"]
        );
    }

    #[test]
    fn host_errors_stop_the_vector_and_are_preserved() {
        let mut host = runtime();
        host.fail_dual = true;
        assert_eq!(
            prepare_task_shadow_input(&mut host, &Value::Count(1), &Value::Duals, &Value::Indices),
            Err(TaskShadowInputError::Host("dual failed"))
        );
        assert_eq!(host.events.last().map(String::as_str), Some("dual:0"));
    }
}
