//! 宿主集合聚合协议。
//! Host collection aggregation protocol.
//!
//! Rust 拥有迭代和乘积折叠顺序；宿主提供源迭代器、单位元和数值乘法协议。
//! Rust owns iteration and product-fold order; the host provides the source iterator,
//! identity value, and numeric multiplication protocol.

/// 左侧乘积折叠所需的宿主协议。
/// Host protocol required for a left-associative product fold.
pub trait ProductRuntime<Item, Value> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 读取下一项；流结束返回 `None`。
    /// Read the next item, returning `None` when the stream ends.
    fn next(&mut self) -> Result<Option<Item>, Self::Error>;

    /// 创建既有 `reduce` 调用使用的 `1.0` 初值。
    /// Create the `1.0` initial value used by the established `reduce` call.
    fn identity(&mut self) -> Result<Value, Self::Error>;

    /// 按既有 `accumulator * item` 顺序执行乘法。
    /// Multiply in the established `accumulator * item` order.
    fn multiply(&mut self, accumulator: &Value, item: &Item) -> Result<Value, Self::Error>;
}

/// 以初值开始对宿主序列执行一次左侧乘积折叠。
/// Compute one left-associative product fold over a host sequence starting at its
/// identity.
///
/// 空序列返回单位元；每次循环先读取下一项，再以 `accumulator * item` 调用宿主数值
/// 协议。读取、乘法和错误传播保持既有 `functools.reduce` 顺序。
/// An empty sequence returns the identity. Each iteration reads the next item before
/// invoking the host numeric protocol as `accumulator * item`. Reads, multiplication,
/// and error propagation preserve the established `functools.reduce` order.
pub fn left_product<Item, Value, Runtime>(runtime: &mut Runtime) -> Result<Value, Runtime::Error>
where
    Runtime: ProductRuntime<Item, Value>,
{
    let mut accumulator = runtime.identity()?;
    while let Some(item) = runtime.next()? {
        accumulator = runtime.multiply(&accumulator, &item)?;
    }
    Ok(accumulator)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Runtime {
        items: std::vec::IntoIter<i32>,
        calls: Vec<String>,
        fail_next: bool,
    }

    impl Runtime {
        fn new(items: Vec<i32>) -> Self {
            Self {
                items: items.into_iter(),
                calls: Vec::new(),
                fail_next: false,
            }
        }
    }

    impl ProductRuntime<i32, f64> for Runtime {
        type Error = ();

        fn next(&mut self) -> Result<Option<i32>, Self::Error> {
            self.calls.push("next".to_string());
            if self.fail_next {
                return Err(());
            }
            Ok(self.items.next())
        }

        fn identity(&mut self) -> Result<f64, Self::Error> {
            self.calls.push("identity".to_string());
            Ok(1.0)
        }

        fn multiply(&mut self, accumulator: &f64, item: &i32) -> Result<f64, Self::Error> {
            self.calls.push(format!("multiply:{accumulator}:{item}"));
            Ok(accumulator * f64::from(*item))
        }
    }

    #[test]
    fn empty_product_returns_identity_after_one_next_call() {
        let mut runtime = Runtime::new(Vec::new());

        let result = left_product(&mut runtime).unwrap();

        assert_eq!(result, 1.0);
        assert_eq!(runtime.calls, ["identity", "next"]);
    }

    #[test]
    fn product_preserves_left_fold_and_original_item_order() {
        let mut runtime = Runtime::new(vec![2, 3, 4]);

        let result = left_product(&mut runtime).unwrap();

        assert_eq!(result, 24.0);
        assert_eq!(
            runtime.calls,
            [
                "identity",
                "next",
                "multiply:1:2",
                "next",
                "multiply:2:3",
                "next",
                "multiply:6:4",
                "next",
            ]
        );
    }

    #[test]
    fn iterator_failure_stops_before_multiplication() {
        let mut runtime = Runtime::new(vec![2]);
        runtime.fail_next = true;

        assert_eq!(left_product(&mut runtime), Err(()));
        assert_eq!(runtime.calls, ["identity", "next"]);
    }
}
