//! 整数步进范围算法 / Integer step-range algorithms.
//!
//! 本模块只定义宿主无关的范围语义；对象创建和数值运算由协议后端提供。
//! This module defines host-independent range semantics; object creation and
//! numeric operations are supplied by the protocol backend.

/// 宿主无关整数范围协议 / Host-independent integer-range protocol.
pub trait BareIntegerRangeProtocol {
    /// 宿主对象 / Host object.
    type Object;
    /// 协议错误 / Protocol error.
    type Error;

    /// 复制对象引用 / Copy an object reference.
    fn clone_object(&self, value: &Self::Object) -> Self::Object;
    /// 构造宿主整数 / Construct a host integer.
    fn integer(&self, value: i64) -> Result<Self::Object, Self::Error>;
    /// 比较相等 / Compare equality.
    fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 比较小于 / Compare less-than.
    fn less_than(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 比较小于等于 / Compare less-than-or-equal.
    fn less_than_or_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<bool, Self::Error>;
    /// 比较大于 / Compare greater-than.
    fn greater_than(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 比较大于等于 / Compare greater-than-or-equal.
    fn greater_than_or_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<bool, Self::Error>;
    /// 执行加法 / Perform addition.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 执行原位加法 / Perform in-place addition.
    fn inplace_add(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 执行减法 / Perform subtraction.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 执行取模 / Perform modulo.
    fn modulo(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 执行向下取整除法 / Perform floor division.
    fn floor_divide(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 执行一元负号 / Apply unary negation.
    fn negative(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
}

/// 规范化后的整数范围 / Normalized integer range.
#[derive(Debug)]
pub struct BareIntegerRange<O> {
    /// 包含起始值 / Inclusive start.
    pub start: O,
    /// 不包含结束值 / Exclusive end.
    pub end: O,
    /// 步长 / Step.
    pub step: O,
    /// 零步长是否被重置 / Whether zero step was reset.
    pub step_reset: bool,
}

/// 无符号起点规范化结果 / Normalized unsigned-start result.
#[derive(Debug)]
pub struct BareUnsignedIntegerRangeStart<O> {
    /// 规范化起点 / Normalized start.
    pub start: O,
    /// 起点是否被截断 / Whether start was clamped.
    pub start_clamped: bool,
}

/// 规范化整数范围 / Normalize an integer range.
pub fn complete_bare_integer_range_with<P>(
    backend: &P,
    start: P::Object,
    end: P::Object,
    step: P::Object,
) -> Result<BareIntegerRange<P::Object>, P::Error>
where
    P: BareIntegerRangeProtocol,
{
    let zero = backend.integer(0)?;
    let step_reset = backend.equal(&step, &zero)?;
    let step = if step_reset {
        backend.integer(1)?
    } else {
        step
    };
    Ok(BareIntegerRange {
        start,
        end,
        step,
        step_reset,
    })
}

/// 将无符号范围负数起点截断为零 / Clamp a negative unsigned-range start to zero.
pub fn clamp_bare_unsigned_integer_range_start_with<P>(
    backend: &P,
    start: P::Object,
) -> Result<BareUnsignedIntegerRangeStart<P::Object>, P::Error>
where
    P: BareIntegerRangeProtocol,
{
    let zero = backend.integer(0)?;
    let start_clamped = backend.less_than(&start, &zero)?;
    let start = if start_clamped { zero } else { start };
    Ok(BareUnsignedIntegerRangeStart {
        start,
        start_clamped,
    })
}

/// 判断值是否属于整数范围 / Check whether a value belongs to an integer range.
pub fn bare_integer_range_contains_with<P>(
    backend: &P,
    start: &P::Object,
    end: &P::Object,
    step: &P::Object,
    value: &P::Object,
) -> Result<bool, P::Error>
where
    P: BareIntegerRangeProtocol,
{
    let zero = backend.integer(0)?;
    if backend.greater_than(step, &zero)? {
        if !backend.greater_than_or_equal(value, start)? {
            return Ok(false);
        }
        if !backend.less_than(value, end)? {
            return Ok(false);
        }
        let difference = backend.subtract(value, start)?;
        let remainder = backend.modulo(&difference, step)?;
        return backend.equal(&remainder, &zero);
    }

    if !backend.less_than_or_equal(value, start)? {
        return Ok(false);
    }
    if !backend.greater_than(value, end)? {
        return Ok(false);
    }
    let difference = backend.subtract(start, value)?;
    let positive_step = backend.negative(step)?;
    let remainder = backend.modulo(&difference, &positive_step)?;
    backend.equal(&remainder, &zero)
}

/// 计算 Python 兼容的整数范围长度 / Compute a Python-compatible range length.
pub fn bare_integer_range_length_with<P>(
    backend: &P,
    start: &P::Object,
    end: &P::Object,
    step: &P::Object,
) -> Result<P::Object, P::Error>
where
    P: BareIntegerRangeProtocol,
{
    let zero = backend.integer(0)?;
    let one = backend.integer(1)?;
    if backend.greater_than(step, &zero)? {
        if !backend.less_than(start, end)? {
            return Ok(zero);
        }
        let difference = backend.subtract(end, start)?;
        let with_step = backend.add(&difference, step)?;
        let adjusted = backend.subtract(&with_step, &one)?;
        return backend.floor_divide(&adjusted, step);
    }

    if !backend.greater_than(start, end)? {
        return Ok(zero);
    }
    let difference = backend.subtract(start, end)?;
    let with_step = backend.subtract(&difference, step)?;
    let adjusted = backend.subtract(&with_step, &one)?;
    let positive_step = backend.negative(step)?;
    backend.floor_divide(&adjusted, &positive_step)
}

/// Rust 持有的惰性整数范围迭代状态 / Rust-owned lazy integer-range cursor state.
#[derive(Debug)]
pub struct BareIntegerRangeCursor<O> {
    current: Option<O>,
    end: Option<O>,
    step: Option<O>,
    increasing: Option<bool>,
    advance_pending: bool,
    finished: bool,
}

impl<O> BareIntegerRangeCursor<O> {
    /// 创建迭代状态 / Create cursor state.
    pub fn new(current: O, end: O, step: O) -> Self {
        Self {
            current: Some(current),
            end: Some(end),
            step: Some(step),
            increasing: None,
            advance_pending: false,
            finished: false,
        }
    }

    /// 返回仍需遍历的宿主对象 / Return host objects retained for traversal.
    pub fn objects(&self) -> [Option<&O>; 3] {
        [self.current.as_ref(), self.end.as_ref(), self.step.as_ref()]
    }

    /// 清理宿主对象 / Clear retained host objects.
    pub fn clear(&mut self) {
        self.current = None;
        self.end = None;
        self.step = None;
    }

    /// 关闭迭代状态 / Close cursor state.
    pub fn close(&mut self) {
        self.finished = true;
        self.clear();
    }

    /// 生成下一项并更新 Rust 持有的状态 / Produce the next item and update Rust-owned state.
    pub fn next_with<P>(&mut self, backend: &P) -> Result<Option<O>, P::Error>
    where
        P: BareIntegerRangeProtocol<Object = O>,
    {
        let result = self.next_item(backend);
        if !matches!(&result, Ok(Some(_))) {
            self.close();
        }
        result
    }

    fn next_item<P>(&mut self, backend: &P) -> Result<Option<O>, P::Error>
    where
        P: BareIntegerRangeProtocol<Object = O>,
    {
        if self.finished {
            return Ok(None);
        }

        let increasing = match self.increasing {
            Some(increasing) => increasing,
            None => {
                let zero = backend.integer(0)?;
                let increasing =
                    backend.greater_than(self.step.as_ref().expect("step is present"), &zero)?;
                self.increasing = Some(increasing);
                increasing
            }
        };

        if self.advance_pending {
            let advanced = backend.inplace_add(
                self.current.as_ref().expect("current is present"),
                self.step.as_ref().expect("step is present"),
            )?;
            self.current = Some(advanced);
            self.advance_pending = false;
        }

        let current = self.current.as_ref().expect("current is present");
        let in_range = if increasing {
            backend.less_than(current, self.end.as_ref().expect("end is present"))?
        } else {
            backend.greater_than(current, self.end.as_ref().expect("end is present"))?
        };
        if !in_range {
            return Ok(None);
        }

        let item = backend.clone_object(current);
        self.advance_pending = true;
        Ok(Some(item))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BareIntegerRangeCursor, BareIntegerRangeProtocol, bare_integer_range_contains_with,
        bare_integer_range_length_with, clamp_bare_unsigned_integer_range_start_with,
        complete_bare_integer_range_with,
    };
    use std::cell::RefCell;

    #[derive(Default)]
    struct ProtocolBackend {
        events: RefCell<Vec<&'static str>>,
        fail_on: Option<&'static str>,
    }

    impl ProtocolBackend {
        fn record(&self, event: &'static str) -> Result<(), &'static str> {
            self.events.borrow_mut().push(event);
            if self.fail_on == Some(event) {
                return Err("operation failed");
            }
            Ok(())
        }
    }

    impl BareIntegerRangeProtocol for ProtocolBackend {
        type Object = i64;
        type Error = &'static str;

        fn clone_object(&self, value: &Self::Object) -> Self::Object {
            *value
        }

        fn integer(&self, value: i64) -> Result<Self::Object, Self::Error> {
            self.record("integer")?;
            Ok(value)
        }

        fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error> {
            self.record("equal")?;
            Ok(left == right)
        }

        fn less_than(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<bool, Self::Error> {
            self.record("less_than")?;
            Ok(left < right)
        }

        fn less_than_or_equal(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<bool, Self::Error> {
            self.record("less_than_or_equal")?;
            Ok(left <= right)
        }

        fn greater_than(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<bool, Self::Error> {
            self.record("greater_than")?;
            Ok(left > right)
        }

        fn greater_than_or_equal(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<bool, Self::Error> {
            self.record("greater_than_or_equal")?;
            Ok(left >= right)
        }

        fn add(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.record("add")?;
            Ok(left + right)
        }

        fn inplace_add(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.record("inplace_add")?;
            Ok(left + right)
        }

        fn subtract(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.record("subtract")?;
            Ok(left - right)
        }

        fn modulo(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.record("modulo")?;
            Ok(left % right)
        }

        fn floor_divide(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.record("floor_divide")?;
            Ok(left / right)
        }

        fn negative(&self, value: &Self::Object) -> Result<Self::Object, Self::Error> {
            self.record("negative")?;
            Ok(-value)
        }
    }

    #[test]
    fn normalization_resets_zero_and_clamps_unsigned_start() {
        let backend = ProtocolBackend::default();
        let range = complete_bare_integer_range_with(&backend, 2, 8, 0).unwrap();
        assert_eq!((range.start, range.end, range.step), (2, 8, 1));
        assert!(range.step_reset);
        assert_eq!(
            backend.events.borrow().as_slice(),
            ["integer", "equal", "integer"]
        );

        backend.events.borrow_mut().clear();
        let start = clamp_bare_unsigned_integer_range_start_with(&backend, -3).unwrap();
        assert_eq!(start.start, 0);
        assert!(start.start_clamped);
        assert_eq!(backend.events.borrow().as_slice(), ["integer", "less_than"]);
    }

    #[test]
    fn membership_preserves_python_short_circuit_and_operation_order() {
        let backend = ProtocolBackend::default();
        assert!(bare_integer_range_contains_with(&backend, &0, &10, &2, &4).unwrap());
        assert_eq!(
            backend.events.borrow().as_slice(),
            [
                "integer",
                "greater_than",
                "greater_than_or_equal",
                "less_than",
                "subtract",
                "modulo",
                "equal",
            ]
        );

        backend.events.borrow_mut().clear();
        assert!(!bare_integer_range_contains_with(&backend, &0, &10, &2, &11).unwrap());
        assert_eq!(
            backend.events.borrow().as_slice(),
            [
                "integer",
                "greater_than",
                "greater_than_or_equal",
                "less_than",
            ]
        );
    }

    #[test]
    fn length_formula_preserves_operation_order() {
        let backend = ProtocolBackend::default();
        assert_eq!(
            bare_integer_range_length_with(&backend, &0, &10, &2).unwrap(),
            5
        );
        assert_eq!(
            backend.events.borrow().as_slice(),
            [
                "integer",
                "integer",
                "greater_than",
                "less_than",
                "subtract",
                "add",
                "subtract",
                "floor_divide",
            ]
        );
    }

    #[test]
    fn cursor_advances_lazily_after_yielding() {
        let backend = ProtocolBackend::default();
        let mut cursor = BareIntegerRangeCursor::new(0, 4, 2);

        assert_eq!(cursor.next_with(&backend).unwrap(), Some(0));
        assert_eq!(
            backend.events.borrow().as_slice(),
            ["integer", "greater_than", "less_than"]
        );

        backend.events.borrow_mut().clear();
        assert_eq!(cursor.next_with(&backend).unwrap(), Some(2));
        assert_eq!(
            backend.events.borrow().as_slice(),
            ["inplace_add", "less_than"]
        );

        backend.events.borrow_mut().clear();
        assert_eq!(cursor.next_with(&backend).unwrap(), None);
        assert_eq!(
            backend.events.borrow().as_slice(),
            ["inplace_add", "less_than"]
        );
        assert!(cursor.objects().into_iter().all(|value| value.is_none()));

        backend.events.borrow_mut().clear();
        assert_eq!(cursor.next_with(&backend).unwrap(), None);
        assert!(backend.events.borrow().is_empty());
    }

    #[test]
    fn cursor_failure_closes_without_repeating_protocol_calls() {
        let backend = ProtocolBackend {
            fail_on: Some("inplace_add"),
            ..ProtocolBackend::default()
        };
        let mut cursor = BareIntegerRangeCursor::new(0, 4, 2);

        assert_eq!(cursor.next_with(&backend).unwrap(), Some(0));
        assert_eq!(cursor.next_with(&backend), Err("operation failed"));
        backend.events.borrow_mut().clear();
        assert_eq!(cursor.next_with(&backend).unwrap(), None);
        assert!(backend.events.borrow().is_empty());
    }
}
