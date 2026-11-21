//! Produce 约束结果的宿主协议。 / Host protocols for produce constraint results.

use num_bigint::BigInt;

/// 惰性结果的种类。 / Kind of lazy result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProduceLimitItems {
    /// 返回超容记录。 / Yield over-capacity records.
    OverCapacity,
    /// 比较容量字段后返回超容记录。 / Yield records whose capacity fields exceed the limit.
    OverCapacityFields,
    /// 返回未满足的排序记录。 / Yield unsatisfied order records.
    UnsatisfiedOrder,
    /// 返回未满足的需求记录。 / Yield unsatisfied demand records.
    UnsatisfiedDemand,
    /// 返回排序记录的原始满足值。 / Yield raw satisfaction values from order records.
    OrderSatisfaction,
}

/// 构建结果所需的宿主协议。 / Host protocols needed to build results.
pub trait ProduceLimitHost {
    /// 宿主对象。 / Host object.
    type Object: Clone;
    /// 宿主错误。 / Host error.
    type Error;

    /// 查找属性。 / Read an attribute.
    fn attr(&self, value: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 查找模块全局名称或内建名称。 / Resolve a module global or built-in name.
    fn global(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用宿主对象。 / Call a host object.
    fn call(
        &self,
        function: &Self::Object,
        argument: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 获取迭代器。 / Obtain an iterator.
    fn iter(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 判断宿主真值。 / Evaluate host truth.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 保留宿主相等比较的原始结果。 / Preserve the host equality comparison's original result.
    fn equal(&self, left: &Self::Object, right: &Self::Object)
    -> Result<Self::Object, Self::Error>;
    /// 包装惰性生成器。 / Wrap a lazy generator.
    fn generator(
        &self,
        iterator: &Self::Object,
        items: ProduceLimitItems,
    ) -> Result<Self::Object, Self::Error>;
}

/// 容量快照的数值协议。 / Numeric protocols for capacity snapshots.
pub trait ProduceCapacityMetricHost {
    /// 宿主对象。 / Host object.
    type Object;
    /// 宿主错误。 / Host error.
    type Error;

    /// 读取容量快照字段。 / Read a capacity snapshot field.
    fn attr(&self, value: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 读取精确内建整数。 / Read an exact built-in integer.
    fn exact_integer(&self, value: &Self::Object) -> Result<Option<BigInt>, Self::Error>;
    /// 读取精确内建浮点数。 / Read an exact built-in float.
    fn exact_float(&self, value: &Self::Object) -> Result<Option<f64>, Self::Error>;
    /// 构造宿主整数。 / Construct a host integer.
    fn integer(&self, value: &BigInt) -> Result<Self::Object, Self::Error>;
    /// 构造宿主浮点数。 / Construct a host float.
    fn float(&self, value: f64) -> Result<Self::Object, Self::Error>;
    /// 构造宿主布尔值。 / Construct a host Boolean.
    fn boolean(&self, value: bool) -> Result<Self::Object, Self::Error>;
    /// 按宿主规则执行减法。 / Subtract using the host's numeric protocol.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 保留宿主比较的原始结果。 / Preserve the host comparison's original result.
    fn greater(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 调用接受两个参数的宿主函数。 / Call a host function with two arguments.
    fn call_two(
        &self,
        function: &Self::Object,
        first: &Self::Object,
        second: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

fn capacity_difference<H: ProduceCapacityMetricHost>(
    host: &H,
    left: &H::Object,
    right: &H::Object,
) -> Result<H::Object, H::Error> {
    if let (Some(left), Some(right)) = (host.exact_integer(left)?, host.exact_integer(right)?) {
        return host.integer(&(left - right));
    }
    if let (Some(left), Some(right)) = (host.exact_float(left)?, host.exact_float(right)?) {
        return host.float(left - right);
    }
    host.subtract(left, right)
}

fn capacity_greater<H: ProduceCapacityMetricHost>(
    host: &H,
    left: &H::Object,
    right: &H::Object,
) -> Result<H::Object, H::Error> {
    if let (Some(left), Some(right)) = (host.exact_integer(left)?, host.exact_integer(right)?) {
        return host.boolean(left > right);
    }
    if let (Some(left), Some(right)) = (host.exact_float(left)?, host.exact_float(right)?) {
        return host.boolean(left > right);
    }
    host.greater(left, right)
}

/// 按原始字段顺序计算剩余容量。 / Compute remaining capacity in the original field order.
pub fn capacity_remaining<H: ProduceCapacityMetricHost>(
    host: &H,
    record: &H::Object,
    maximum: &H::Object,
    zero: &H::Object,
    left_first: bool,
) -> Result<H::Object, H::Error> {
    let capacity = host.attr(record, "max_capacity")?;
    let used = host.attr(record, "used_capacity")?;
    let difference = capacity_difference(host, &capacity, &used);
    if left_first {
        drop(capacity);
        drop(used);
    } else {
        drop(used);
        drop(capacity);
    }
    host.call_two(maximum, zero, &difference?)
}

/// 按原始字段顺序检查超容。 / Check over-capacity in the original field order.
pub fn capacity_over<H: ProduceCapacityMetricHost>(
    host: &H,
    record: &H::Object,
    left_first: bool,
) -> Result<H::Object, H::Error> {
    let used = host.attr(record, "used_capacity")?;
    let capacity = host.attr(record, "max_capacity")?;
    let comparison = capacity_greater(host, &used, &capacity);
    if left_first {
        drop(used);
        drop(capacity);
    } else {
        drop(capacity);
        drop(used);
    }
    comparison
}

fn records<H: ProduceLimitHost>(
    host: &H,
    service: &H::Object,
    aggregation: &H::Object,
) -> Result<H::Object, H::Error> {
    let build = host.attr(service, "build_constraints")?;
    let records = host.call(&build, aggregation)?;
    host.iter(&records)
}

/// 容量检查的结束方式。 / Completion mode of a capacity check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProduceCapacityFinish {
    /// 检查完成。 / Check completed.
    Success,
    /// 迭代器失败。 / Iterator failed.
    IteratorError,
    /// 记录读取失败。 / Record access failed.
    RecordError,
}

/// 容量检查的迭代状态。 / Iteration state for capacity checks.
pub trait ProduceCapacityState {
    /// 宿主对象。 / Host object.
    type Object;
    /// 宿主错误。 / Host error.
    type Error;

    /// 保存迭代器。 / Retain the iterator.
    fn set_iterator(&mut self, iterator: Self::Object) -> Result<(), Self::Error>;
    /// 读取并保留当前记录。 / Read and retain the current record.
    fn next_record(&mut self) -> Result<Option<Self::Object>, Self::Error>;
    /// 按结束方式释放或保留状态。 / Release or retain state according to the completion mode.
    fn finish(&mut self, outcome: ProduceCapacityFinish);
}

/// 按原顺序短路检查容量。 / Check capacity with ordered short-circuiting.
pub fn capacity_satisfied<H, S>(
    host: &H,
    state: &mut S,
    service: &H::Object,
    aggregation: &H::Object,
) -> Result<bool, H::Error>
where
    H: ProduceLimitHost,
    S: ProduceCapacityState<Object = H::Object, Error = H::Error>,
{
    capacity_satisfied_by(host, state, service, aggregation, |record| {
        host.attr(record, "is_over_capacity")
            .and_then(|value| host.truth(&value))
    })
}

/// 按记录字段检查容量并在首条违规时停止。 / Check capacity fields and stop at the first violation.
pub fn capacity_fields_satisfied<H, M, S>(
    host: &H,
    metric: &M,
    state: &mut S,
    service: &H::Object,
    aggregation: &H::Object,
    left_first: bool,
) -> Result<bool, H::Error>
where
    H: ProduceLimitHost,
    M: ProduceCapacityMetricHost<Object = H::Object, Error = H::Error>,
    S: ProduceCapacityState<Object = H::Object, Error = H::Error>,
{
    capacity_satisfied_by(host, state, service, aggregation, |record| {
        host.truth(&capacity_over(metric, record, left_first)?)
    })
}

fn capacity_satisfied_by<H, S, F>(
    host: &H,
    state: &mut S,
    service: &H::Object,
    aggregation: &H::Object,
    over_capacity: F,
) -> Result<bool, H::Error>
where
    H: ProduceLimitHost,
    S: ProduceCapacityState<Object = H::Object, Error = H::Error>,
    F: Fn(&H::Object) -> Result<bool, H::Error>,
{
    state.set_iterator(records(host, service, aggregation)?)?;
    loop {
        let next = match state.next_record() {
            Ok(value) => value,
            Err(error) => {
                state.finish(ProduceCapacityFinish::IteratorError);
                return Err(error);
            }
        };
        let Some(record) = next else {
            state.finish(ProduceCapacityFinish::Success);
            return Ok(true);
        };
        match over_capacity(&record) {
            Ok(true) => {
                state.finish(ProduceCapacityFinish::Success);
                return Ok(false);
            }
            Ok(false) => {}
            Err(error) => {
                state.finish(ProduceCapacityFinish::RecordError);
                return Err(error);
            }
        }
    }
}

/// 调用宿主 `all` 检查排序。 / Check order using the host `all` function.
pub fn order_satisfied<H: ProduceLimitHost>(
    host: &H,
    service: &H::Object,
    aggregation: &H::Object,
    namespace: &H::Object,
) -> Result<H::Object, H::Error> {
    let all = host.global(namespace, "all")?;
    let iterator = records(host, service, aggregation)?;
    let values = host.generator(&iterator, ProduceLimitItems::OrderSatisfaction)?;
    // 生成器接管迭代器生命周期。 / The generator owns the iterator lifetime.
    drop(iterator);
    host.call(&all, &values)
}

/// 以宿主 `tuple` 惰性筛选违规记录。 / Filter violations lazily through the host `tuple`.
pub fn violations<H: ProduceLimitHost>(
    host: &H,
    service: &H::Object,
    aggregation: &H::Object,
    namespace: &H::Object,
    items: ProduceLimitItems,
) -> Result<H::Object, H::Error> {
    let tuple = host.global(namespace, "tuple")?;
    let iterator = records(host, service, aggregation)?;
    let values = host.generator(&iterator, items)?;
    // 生成器接管迭代器生命周期。 / The generator owns the iterator lifetime.
    drop(iterator);
    host.call(&tuple, &values)
}

/// 按旧表达式 `len(self.unsatisfied_demands(aggregation)) == 0` 判断需求满足。 /
/// Evaluate demand satisfaction with the legacy expression
/// `len(self.unsatisfied_demands(aggregation)) == 0`.
pub fn length_is_zero<H: ProduceLimitHost>(
    host: &H,
    service: &H::Object,
    aggregation: &H::Object,
    namespace: &H::Object,
    zero: &H::Object,
) -> Result<H::Object, H::Error> {
    let length = host.global(namespace, "len")?;
    let unsatisfied = host.attr(service, "unsatisfied_demands")?;
    let records = host.call(&unsatisfied, aggregation)?;
    let value = host.call(&length, &records)?;
    host.equal(&value, zero)
}

/// 按迭代顺序保留当前记录所需的宿主协议。 / Host protocol retaining the current record in iteration order.
pub trait ProduceLimitIterator {
    /// 宿主对象。 / Host object.
    type Object;
    /// 宿主错误。 / Host error.
    type Error;

    /// 获取并持有下一条记录。 / Obtain and retain the next record.
    fn next_record(&mut self) -> Result<Option<Self::Object>, Self::Error>;
    /// 查找属性。 / Read an attribute.
    fn attr(&self, value: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 判断宿主真值。 / Evaluate host truth.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 按字段比较容量并检查真值。 / Compare capacity fields and evaluate truth.
    fn capacity_fields_over(&self, record: &Self::Object) -> Result<bool, Self::Error>;
}

/// 获取下一条惰性结果。 / Obtain the next lazy result.
pub fn next_limit_item<H: ProduceLimitIterator>(
    host: &mut H,
    items: ProduceLimitItems,
) -> Result<Option<H::Object>, H::Error> {
    while let Some(record) = host.next_record()? {
        match items {
            ProduceLimitItems::OrderSatisfaction => {
                return host.attr(&record, "is_satisfied").map(Some);
            }
            ProduceLimitItems::OverCapacity => {
                if host.truth(&host.attr(&record, "is_over_capacity")?)? {
                    return Ok(Some(record));
                }
            }
            ProduceLimitItems::OverCapacityFields => {
                if host.capacity_fields_over(&record)? {
                    return Ok(Some(record));
                }
            }
            ProduceLimitItems::UnsatisfiedOrder | ProduceLimitItems::UnsatisfiedDemand => {
                if !host.truth(&host.attr(&record, "is_satisfied")?)? {
                    return Ok(Some(record));
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum MetricValue {
        Record,
        Capacity,
        Used,
        Difference,
        Maximum,
        Zero,
        Remaining,
        Comparison,
    }

    #[derive(Clone, Copy, Default)]
    enum MetricNumbers {
        #[default]
        Objects,
        Integers,
        Floats,
    }

    #[derive(Default)]
    struct MetricHost {
        calls: RefCell<Vec<&'static str>>,
        failure: Option<&'static str>,
        numbers: MetricNumbers,
    }

    impl MetricHost {
        fn step(&self, name: &'static str) -> Result<(), &'static str> {
            self.calls.borrow_mut().push(name);
            if self.failure == Some(name) {
                Err(name)
            } else {
                Ok(())
            }
        }
    }

    impl ProduceCapacityMetricHost for MetricHost {
        type Object = MetricValue;
        type Error = &'static str;

        fn attr(&self, value: &MetricValue, name: &str) -> Result<MetricValue, Self::Error> {
            assert_eq!(*value, MetricValue::Record);
            match name {
                "max_capacity" => {
                    self.step("capacity")?;
                    Ok(MetricValue::Capacity)
                }
                "used_capacity" => {
                    self.step("used")?;
                    Ok(MetricValue::Used)
                }
                _ => panic!("unexpected attribute: {name}"),
            }
        }

        fn exact_integer(&self, value: &MetricValue) -> Result<Option<BigInt>, Self::Error> {
            if !matches!(self.numbers, MetricNumbers::Integers) {
                return Ok(None);
            }
            match value {
                MetricValue::Capacity => Ok(Some(BigInt::from(9_007_199_254_740_993_u64))),
                MetricValue::Used => Ok(Some(BigInt::from(9_007_199_254_740_992_u64))),
                _ => panic!("unexpected integer value"),
            }
        }

        fn exact_float(&self, value: &MetricValue) -> Result<Option<f64>, Self::Error> {
            if !matches!(self.numbers, MetricNumbers::Floats) {
                return Ok(None);
            }
            match value {
                MetricValue::Capacity => Ok(Some(8.0)),
                MetricValue::Used => Ok(Some(3.0)),
                _ => panic!("unexpected float value"),
            }
        }

        fn integer(&self, value: &BigInt) -> Result<MetricValue, Self::Error> {
            assert_eq!(*value, BigInt::from(1));
            Ok(MetricValue::Difference)
        }

        fn float(&self, value: f64) -> Result<MetricValue, Self::Error> {
            assert_eq!(value, 5.0);
            Ok(MetricValue::Difference)
        }

        fn boolean(&self, value: bool) -> Result<MetricValue, Self::Error> {
            assert!(!value);
            Ok(MetricValue::Comparison)
        }

        fn subtract(
            &self,
            left: &MetricValue,
            right: &MetricValue,
        ) -> Result<MetricValue, Self::Error> {
            self.step("subtract")?;
            assert_eq!((*left, *right), (MetricValue::Capacity, MetricValue::Used));
            Ok(MetricValue::Difference)
        }

        fn greater(
            &self,
            left: &MetricValue,
            right: &MetricValue,
        ) -> Result<MetricValue, Self::Error> {
            self.step("greater")?;
            assert_eq!((*left, *right), (MetricValue::Used, MetricValue::Capacity));
            Ok(MetricValue::Comparison)
        }

        fn call_two(
            &self,
            function: &MetricValue,
            first: &MetricValue,
            second: &MetricValue,
        ) -> Result<MetricValue, Self::Error> {
            self.step("maximum")?;
            assert_eq!(
                (*function, *first, *second),
                (
                    MetricValue::Maximum,
                    MetricValue::Zero,
                    MetricValue::Difference
                )
            );
            Ok(MetricValue::Remaining)
        }
    }

    #[test]
    fn capacity_metrics_use_independent_host_protocols_in_order() {
        let host = MetricHost::default();
        assert_eq!(
            capacity_remaining(
                &host,
                &MetricValue::Record,
                &MetricValue::Maximum,
                &MetricValue::Zero,
                true,
            ),
            Ok(MetricValue::Remaining)
        );
        assert_eq!(
            *host.calls.borrow(),
            ["capacity", "used", "subtract", "maximum"]
        );

        host.calls.borrow_mut().clear();
        assert_eq!(
            capacity_over(&host, &MetricValue::Record, true),
            Ok(MetricValue::Comparison)
        );
        assert_eq!(*host.calls.borrow(), ["used", "capacity", "greater"]);

        let failing = MetricHost {
            failure: Some("subtract"),
            ..MetricHost::default()
        };
        assert_eq!(
            capacity_remaining(
                &failing,
                &MetricValue::Record,
                &MetricValue::Maximum,
                &MetricValue::Zero,
                false,
            ),
            Err("subtract")
        );
        assert_eq!(*failing.calls.borrow(), ["capacity", "used", "subtract"]);
    }

    #[test]
    fn capacity_metrics_compute_builtin_numbers_in_rust() {
        for numbers in [MetricNumbers::Integers, MetricNumbers::Floats] {
            let host = MetricHost {
                numbers,
                ..MetricHost::default()
            };
            assert_eq!(
                capacity_remaining(
                    &host,
                    &MetricValue::Record,
                    &MetricValue::Maximum,
                    &MetricValue::Zero,
                    true,
                ),
                Ok(MetricValue::Remaining)
            );
            assert_eq!(*host.calls.borrow(), ["capacity", "used", "maximum"]);

            host.calls.borrow_mut().clear();
            assert_eq!(
                capacity_over(&host, &MetricValue::Record, false),
                Ok(MetricValue::Comparison)
            );
            assert_eq!(*host.calls.borrow(), ["used", "capacity"]);
        }
    }

    struct Records(VecDeque<i32>);

    struct CapacityHost;

    impl ProduceLimitHost for CapacityHost {
        type Object = i32;
        type Error = &'static str;

        fn attr(&self, value: &i32, name: &str) -> Result<i32, Self::Error> {
            if name == "is_over_capacity" && *value == -1 {
                Err("attribute")
            } else {
                Ok(*value)
            }
        }

        fn global(&self, value: &i32, _: &str) -> Result<i32, Self::Error> {
            Ok(*value)
        }

        fn call(&self, value: &i32, _: &i32) -> Result<i32, Self::Error> {
            Ok(*value)
        }

        fn iter(&self, value: &i32) -> Result<i32, Self::Error> {
            Ok(*value)
        }

        fn truth(&self, value: &i32) -> Result<bool, Self::Error> {
            Ok(*value != 0)
        }

        fn equal(&self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            Ok(i32::from(left == right))
        }

        fn generator(&self, value: &i32, _: ProduceLimitItems) -> Result<i32, Self::Error> {
            Ok(*value)
        }
    }

    impl ProduceCapacityMetricHost for CapacityHost {
        type Object = i32;
        type Error = &'static str;

        fn attr(&self, value: &i32, name: &str) -> Result<i32, Self::Error> {
            if name == "used_capacity" && *value == -1 {
                return Err("attribute");
            }
            match name {
                "used_capacity" => Ok(*value),
                "max_capacity" => Ok(0),
                _ => panic!("unexpected capacity field"),
            }
        }

        fn exact_integer(&self, _: &i32) -> Result<Option<BigInt>, Self::Error> {
            Ok(None)
        }

        fn exact_float(&self, _: &i32) -> Result<Option<f64>, Self::Error> {
            Ok(None)
        }

        fn integer(&self, _: &BigInt) -> Result<i32, Self::Error> {
            panic!("integer conversion is not expected")
        }

        fn float(&self, _: f64) -> Result<i32, Self::Error> {
            panic!("float conversion is not expected")
        }

        fn boolean(&self, value: bool) -> Result<i32, Self::Error> {
            Ok(i32::from(value))
        }

        fn subtract(&self, _: &i32, _: &i32) -> Result<i32, Self::Error> {
            panic!("subtraction is not expected")
        }

        fn greater(&self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            Ok(i32::from(left > right))
        }

        fn call_two(&self, _: &i32, _: &i32, _: &i32) -> Result<i32, Self::Error> {
            panic!("two-argument call is not expected")
        }
    }

    struct CapacityRecords {
        values: VecDeque<i32>,
        finished: Option<ProduceCapacityFinish>,
    }

    impl ProduceCapacityState for CapacityRecords {
        type Object = i32;
        type Error = &'static str;

        fn set_iterator(&mut self, _: i32) -> Result<(), Self::Error> {
            Ok(())
        }

        fn next_record(&mut self) -> Result<Option<i32>, Self::Error> {
            match self.values.pop_front() {
                Some(-2) => Err("iterator"),
                value => Ok(value),
            }
        }

        fn finish(&mut self, outcome: ProduceCapacityFinish) {
            self.finished = Some(outcome);
        }
    }

    #[test]
    fn capacity_short_circuits_and_finishes_on_errors() {
        let mut records = CapacityRecords {
            values: [0, 1, 42].into(),
            finished: None,
        };
        assert_eq!(
            capacity_satisfied(&CapacityHost, &mut records, &0, &0),
            Ok(false)
        );
        assert_eq!(records.values, [42]);
        assert_eq!(records.finished, Some(ProduceCapacityFinish::Success));

        for (failure, expected, outcome) in [
            (-1, "attribute", ProduceCapacityFinish::RecordError),
            (-2, "iterator", ProduceCapacityFinish::IteratorError),
        ] {
            let mut records = CapacityRecords {
                values: [0, failure].into(),
                finished: None,
            };
            assert_eq!(
                capacity_satisfied(&CapacityHost, &mut records, &0, &0),
                Err(expected)
            );
            assert_eq!(records.finished, Some(outcome));
        }
    }

    #[test]
    fn capacity_fields_short_circuit_and_preserve_record_errors() {
        let mut records = CapacityRecords {
            values: [0, 1, 42].into(),
            finished: None,
        };
        assert_eq!(
            capacity_fields_satisfied(&CapacityHost, &CapacityHost, &mut records, &0, &0, true),
            Ok(false)
        );
        assert_eq!(records.values, [42]);
        assert_eq!(records.finished, Some(ProduceCapacityFinish::Success));

        let mut failing = CapacityRecords {
            values: [-1].into(),
            finished: None,
        };
        assert_eq!(
            capacity_fields_satisfied(&CapacityHost, &CapacityHost, &mut failing, &0, &0, false),
            Err("attribute")
        );
        assert_eq!(failing.finished, Some(ProduceCapacityFinish::RecordError));
    }

    impl ProduceLimitIterator for Records {
        type Object = i32;
        type Error = ();

        fn next_record(&mut self) -> Result<Option<i32>, ()> {
            Ok(self.0.pop_front())
        }

        fn attr(&self, value: &i32, _: &str) -> Result<i32, ()> {
            Ok(*value)
        }

        fn truth(&self, value: &i32) -> Result<bool, ()> {
            Ok(*value != 0)
        }

        fn capacity_fields_over(&self, record: &i32) -> Result<bool, ()> {
            Ok(*record != 0)
        }
    }

    #[test]
    fn lazy_results_keep_order_and_return_raw_satisfaction() {
        let mut capacity = Records([0, 1, 2].into());
        assert_eq!(
            next_limit_item(&mut capacity, ProduceLimitItems::OverCapacity),
            Ok(Some(1))
        );
        assert_eq!(
            next_limit_item(&mut capacity, ProduceLimitItems::OverCapacity),
            Ok(Some(2))
        );
        assert_eq!(
            next_limit_item(&mut capacity, ProduceLimitItems::OverCapacity),
            Ok(None)
        );

        let mut capacity_fields = Records([0, 1, 2].into());
        assert_eq!(
            next_limit_item(&mut capacity_fields, ProduceLimitItems::OverCapacityFields),
            Ok(Some(1))
        );
        assert_eq!(
            next_limit_item(&mut capacity_fields, ProduceLimitItems::OverCapacityFields),
            Ok(Some(2))
        );
        assert_eq!(
            next_limit_item(&mut capacity_fields, ProduceLimitItems::OverCapacityFields),
            Ok(None)
        );

        let mut order = Records([1, 0, 2].into());
        assert_eq!(
            next_limit_item(&mut order, ProduceLimitItems::UnsatisfiedOrder),
            Ok(Some(0))
        );
        assert_eq!(
            next_limit_item(&mut order, ProduceLimitItems::OrderSatisfaction),
            Ok(Some(2))
        );

        let mut demand = Records([1, 0, 2].into());
        assert_eq!(
            next_limit_item(&mut demand, ProduceLimitItems::UnsatisfiedDemand),
            Ok(Some(0))
        );
    }

    #[derive(Default)]
    struct LengthHost {
        calls: RefCell<Vec<&'static str>>,
    }

    impl ProduceLimitHost for LengthHost {
        type Object = i32;
        type Error = &'static str;

        fn attr(&self, value: &i32, name: &str) -> Result<i32, Self::Error> {
            assert_eq!(*value, 1);
            assert_eq!(name, "unsatisfied_demands");
            self.calls.borrow_mut().push("attr");
            Ok(2)
        }

        fn global(&self, value: &i32, name: &str) -> Result<i32, Self::Error> {
            assert_eq!(*value, 3);
            assert_eq!(name, "len");
            self.calls.borrow_mut().push("global");
            Ok(4)
        }

        fn call(&self, function: &i32, argument: &i32) -> Result<i32, Self::Error> {
            match *function {
                2 => {
                    assert_eq!(*argument, 5);
                    self.calls.borrow_mut().push("method-call");
                    Ok(6)
                }
                4 => {
                    assert_eq!(*argument, 6);
                    self.calls.borrow_mut().push("len-call");
                    Ok(7)
                }
                _ => panic!("unexpected function: {function}"),
            }
        }

        fn iter(&self, _: &i32) -> Result<i32, Self::Error> {
            panic!("length check must not iterate directly")
        }

        fn truth(&self, value: &i32) -> Result<bool, Self::Error> {
            Ok(*value != 0)
        }

        fn equal(&self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            assert_eq!((*left, *right), (7, 8));
            self.calls.borrow_mut().push("equal");
            Ok(9)
        }

        fn generator(&self, _: &i32, _: ProduceLimitItems) -> Result<i32, Self::Error> {
            panic!("length check must not create a generator")
        }
    }

    #[test]
    fn demand_satisfaction_preserves_host_lookup_and_comparison_order() {
        let host = LengthHost::default();
        assert_eq!(length_is_zero(&host, &1, &5, &3, &8), Ok(9));
        assert_eq!(
            *host.calls.borrow(),
            ["global", "attr", "method-call", "len-call", "equal"]
        );
    }
}
