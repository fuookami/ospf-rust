//! CPython 数值求和协议。 / CPython numeric summation protocols.

/// 宿主数值的检查、创建和加法协议。 / Host numeric inspection, construction, and addition.
pub trait PythonSumBackend<V, E> {
    /// 可放入平台 C long 的精确整数或布尔值。 / Exact integer or Boolean fitting C long.
    fn exact_integer(&self, value: &V) -> Result<Option<isize>, E>;
    /// 可放入平台 C long 的整数实例。 / Integer instance fitting C long.
    fn integer_for_float(&self, value: &V) -> Result<Option<isize>, E>;
    /// 将整数实例转换为浮点数。 / Convert an integer instance to float.
    fn integer_as_float(&self, value: &V) -> Result<Option<f64>, E>;
    /// 精确浮点数。 / Exact float.
    fn exact_float(&self, value: &V) -> Result<Option<f64>, E>;
    /// 复数求和支持的浮点实例。 / Float instance accepted by complex summation.
    fn float_for_complex(&self, value: &V) -> Result<Option<f64>, E>;
    /// 精确复数。 / Exact complex number.
    fn exact_complex(&self, value: &V) -> Result<Option<(f64, f64)>, E>;
    /// 创建整数。 / Construct an integer.
    fn integer(&self, value: isize) -> Result<V, E>;
    /// 创建浮点数。 / Construct a float.
    fn float(&self, value: f64) -> Result<V, E>;
    /// 创建复数。 / Construct a complex number.
    fn complex(&self, real: f64, imag: f64) -> Result<V, E>;
    /// 按宿主协议相加。 / Add with host protocols.
    fn add(&self, left: &V, right: &V) -> Result<V, E>;
}

/// 选择式求和所需的宿主迭代与 selector 协议。
/// Host iteration and selector protocol required by selected-value summation.
pub trait PythonSumByRuntime<Item, Value> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 读取下一项；流结束返回 `None`。
    /// Read the next item, returning `None` when the stream ends.
    fn next(&mut self) -> Result<Option<Item>, Self::Error>;

    /// 对当前项调用宿主 selector。
    /// Invoke the host selector for the current item.
    fn select(&mut self, item: &Item) -> Result<Value, Self::Error>;
}

/// CPython Neumaier 补偿累加状态。 / CPython Neumaier compensated accumulation.
#[derive(Clone, Copy)]
pub struct CompensatedSum {
    sum: f64,
    correction: f64,
}

impl CompensatedSum {
    /// 从指定浮点值开始。 / Start with the supplied float.
    pub fn new(sum: f64) -> Self {
        Self {
            sum,
            correction: 0.0,
        }
    }

    /// 按原顺序累加一个浮点值。 / Add one float in input order.
    pub fn add(&mut self, value: f64) {
        let next = self.sum + value;
        if self.sum.abs() >= value.abs() {
            self.correction += (self.sum - next) + value;
        } else {
            self.correction += (value - next) + self.sum;
        }
        self.sum = next;
    }

    fn add_with_nan_policy(&mut self, value: f64, input_wins: bool) {
        let both_nan = self.sum.is_nan() && value.is_nan();
        let previous = self.sum;
        self.add(value);
        if both_nan {
            // 宿主可能优先保留任一 NaN 载荷，按探测结果恢复正确来源。 /
            // Restore the probed NaN source because the host may prefer either payload.
            self.sum = if input_wins {
                f64::from_bits(value.to_bits() | 0x0008_0000_0000_0000)
            } else {
                previous
            };
        }
    }

    /// 保留非有限值和零符号的结果。 / Finish while retaining nonfinite values and zero signs.
    pub fn finish(self) -> f64 {
        if self.correction != 0.0 && self.correction.is_finite() {
            self.sum + self.correction
        } else {
            self.sum
        }
    }
}

enum SumState<V> {
    Integer(isize),
    Float(CompensatedSum),
    Complex {
        real: CompensatedSum,
        imag: CompensatedSum,
    },
    General(V),
}

/// 可惰性推进的宿主版本兼容求和。 / Incremental summation compatible with the host version.
pub struct PythonSum<V>(SumState<V>);

/// 宿主内建求和的 NaN 载荷选择规则。 / NaN payload selection in the host builtin sum.
#[derive(Clone, Copy, Default)]
pub struct PythonSumNanPolicy {
    /// 浮点累加优先使用新输入的 NaN。 / Float accumulation prefers the incoming NaN.
    pub float_input_wins: bool,
    /// 复数累加优先使用新输入的 NaN。 / Complex accumulation prefers the incoming NaN.
    pub complex_input_wins: bool,
}

impl<V> Default for PythonSum<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> PythonSum<V> {
    /// 从整数零开始。 / Start with integer zero.
    pub fn new() -> Self {
        Self(SumState::Integer(0))
    }

    fn complex(real: f64, imag: f64) -> SumState<V> {
        SumState::Complex {
            real: CompensatedSum::new(real),
            imag: CompensatedSum::new(imag),
        }
    }

    /// 按 CPython 3.13 或 3.14 起的规则消费一个对象。 /
    /// Consume one object with CPython 3.13 or 3.14-and-later rules.
    pub fn add<B, E>(self, backend: &B, value: &V, modern: bool) -> Result<Self, E>
    where
        B: PythonSumBackend<V, E>,
    {
        self.add_with_nan_policy(backend, value, modern, PythonSumNanPolicy::default())
    }

    /// 按宿主版本和 NaN 载荷选择规则消费对象。 /
    /// Consume an object using host-version and NaN payload-selection rules.
    pub fn add_with_nan_policy<B, E>(
        self,
        backend: &B,
        value: &V,
        modern: bool,
        nan_policy: PythonSumNanPolicy,
    ) -> Result<Self, E>
    where
        B: PythonSumBackend<V, E>,
    {
        let state = match self.0 {
            SumState::Integer(sum) => {
                if let Some(integer) = backend.exact_integer(value)?
                    && let Some(total) = sum.checked_add(integer)
                {
                    return Ok(Self(SumState::Integer(total)));
                }
                if let Some(float) = backend.exact_float(value)? {
                    return Ok(Self(SumState::Float(CompensatedSum::new(
                        sum as f64 + float,
                    ))));
                }
                let current = backend.add(&backend.integer(sum)?, value)?;
                if let Some(float) = backend.exact_float(&current)? {
                    SumState::Float(CompensatedSum::new(float))
                } else if modern && let Some((real, imag)) = backend.exact_complex(&current)? {
                    Self::complex(real, imag)
                } else {
                    SumState::General(current)
                }
            }
            SumState::Float(mut sum) => {
                if let Some(value) = backend.exact_float(value)? {
                    sum.add_with_nan_policy(value, nan_policy.float_input_wins);
                    SumState::Float(sum)
                } else if modern {
                    if let Some(integer) = backend.integer_as_float(value)? {
                        sum.add(integer);
                        SumState::Float(sum)
                    } else {
                        let current = backend.add(&backend.float(sum.finish())?, value)?;
                        if let Some((real, imag)) = backend.exact_complex(&current)? {
                            Self::complex(real, imag)
                        } else {
                            SumState::General(current)
                        }
                    }
                } else if let Some(integer) = backend.integer_for_float(value)? {
                    sum.sum += integer as f64;
                    SumState::Float(sum)
                } else {
                    SumState::General(backend.add(&backend.float(sum.finish())?, value)?)
                }
            }
            SumState::Complex { mut real, mut imag } => {
                if let Some((value_real, value_imag)) = backend.exact_complex(value)? {
                    real.add_with_nan_policy(value_real, nan_policy.complex_input_wins);
                    imag.add_with_nan_policy(value_imag, nan_policy.complex_input_wins);
                    SumState::Complex { real, imag }
                } else if let Some(value) = backend.integer_as_float(value)? {
                    real.add(value);
                    SumState::Complex { real, imag }
                } else if let Some(value) = backend.float_for_complex(value)? {
                    real.add_with_nan_policy(value, nan_policy.complex_input_wins);
                    SumState::Complex { real, imag }
                } else {
                    SumState::General(
                        backend.add(&backend.complex(real.finish(), imag.finish())?, value)?,
                    )
                }
            }
            SumState::General(current) => SumState::General(backend.add(&current, value)?),
        };
        Ok(Self(state))
    }

    /// 创建最终宿主数值。 / Construct the final host numeric value.
    pub fn finish<B, E>(self, backend: &B) -> Result<V, E>
    where
        B: PythonSumBackend<V, E>,
    {
        match self.0 {
            SumState::Integer(sum) => backend.integer(sum),
            SumState::Float(sum) => backend.float(sum.finish()),
            SumState::Complex { real, imag } => backend.complex(real.finish(), imag.finish()),
            SumState::General(value) => Ok(value),
        }
    }
}

/// 按宿主 `sum(selector(item) for item in items)` 顺序执行选择式求和。
/// Computes selected-value summation in the host's
/// `sum(selector(item) for item in items)` order.
pub fn sum_by<Item, Value, Runtime, Backend>(
    runtime: &mut Runtime,
    backend: &Backend,
    modern: bool,
) -> Result<Value, Runtime::Error>
where
    Runtime: PythonSumByRuntime<Item, Value>,
    Backend: PythonSumBackend<Value, Runtime::Error>,
{
    sum_by_with_nan_policy(runtime, backend, modern, PythonSumNanPolicy::default())
}

/// 按指定 NaN 载荷策略执行选择式求和。
/// Compute selected-value summation with the supplied NaN payload policy.
pub fn sum_by_with_nan_policy<Item, Value, Runtime, Backend>(
    runtime: &mut Runtime,
    backend: &Backend,
    modern: bool,
    nan_policy: PythonSumNanPolicy,
) -> Result<Value, Runtime::Error>
where
    Runtime: PythonSumByRuntime<Item, Value>,
    Backend: PythonSumBackend<Value, Runtime::Error>,
{
    let mut state = PythonSum::new();
    while let Some(item) = runtime.next()? {
        let value = runtime.select(&item)?;
        state = state.add_with_nan_policy(backend, &value, modern, nan_policy)?;
    }
    state.finish(backend)
}

#[cfg(test)]
mod tests {
    use super::{CompensatedSum, PythonSumBackend, PythonSumByRuntime, sum_by};

    struct FloatBackend;

    impl PythonSumBackend<f64, ()> for FloatBackend {
        fn exact_integer(&self, _: &f64) -> Result<Option<isize>, ()> {
            Ok(None)
        }

        fn integer_for_float(&self, _: &f64) -> Result<Option<isize>, ()> {
            Ok(None)
        }

        fn integer_as_float(&self, _: &f64) -> Result<Option<f64>, ()> {
            Ok(None)
        }

        fn exact_float(&self, value: &f64) -> Result<Option<f64>, ()> {
            Ok(Some(*value))
        }

        fn float_for_complex(&self, _: &f64) -> Result<Option<f64>, ()> {
            Ok(None)
        }

        fn exact_complex(&self, _: &f64) -> Result<Option<(f64, f64)>, ()> {
            Ok(None)
        }

        fn integer(&self, value: isize) -> Result<f64, ()> {
            Ok(value as f64)
        }

        fn float(&self, value: f64) -> Result<f64, ()> {
            Ok(value)
        }

        fn complex(&self, _: f64, _: f64) -> Result<f64, ()> {
            unreachable!()
        }

        fn add(&self, left: &f64, right: &f64) -> Result<f64, ()> {
            Ok(left + right)
        }
    }

    struct SelectedValues {
        items: std::vec::IntoIter<f64>,
        calls: Vec<String>,
        selector_failure: bool,
    }

    impl SelectedValues {
        fn new(items: Vec<f64>) -> Self {
            Self {
                items: items.into_iter(),
                calls: Vec::new(),
                selector_failure: false,
            }
        }
    }

    impl PythonSumByRuntime<f64, f64> for SelectedValues {
        type Error = ();

        fn next(&mut self) -> Result<Option<f64>, Self::Error> {
            self.calls.push("next".to_string());
            Ok(self.items.next())
        }

        fn select(&mut self, item: &f64) -> Result<f64, Self::Error> {
            self.calls.push(format!("select:{item}"));
            if std::mem::take(&mut self.selector_failure) {
                return Err(());
            }
            Ok(item * 2.0)
        }
    }

    #[test]
    fn compensated_sum_respects_nan_payload_policy() {
        let first = f64::from_bits(0xfff8_0000_0000_0001);
        let second = f64::from_bits(0x7ff0_0000_0000_0002);

        let mut existing_wins = CompensatedSum::new(first);
        existing_wins.add_with_nan_policy(second, false);
        assert_eq!(existing_wins.finish().to_bits(), 0xfff8_0000_0000_0001);

        let mut input_wins = CompensatedSum::new(first);
        input_wins.add_with_nan_policy(second, true);
        assert_eq!(input_wins.finish().to_bits(), 0x7ff8_0000_0000_0002);
    }

    #[test]
    fn selected_float_sum_preserves_host_compensation_and_order() {
        let values = [1e16, 1.0, -1e16];
        let mut runtime = SelectedValues::new(values.to_vec());

        let result = sum_by(&mut runtime, &FloatBackend, true).unwrap();

        assert_eq!(result, 2.0);
        assert_eq!(
            runtime.calls,
            [
                "next",
                "select:10000000000000000",
                "next",
                "select:1",
                "next",
                "select:-10000000000000000",
                "next",
            ]
        );
    }

    #[test]
    fn selected_sum_returns_identity_without_calling_selector() {
        let mut runtime = SelectedValues::new(Vec::new());

        let result = sum_by(&mut runtime, &FloatBackend, true).unwrap();

        assert_eq!(result, 0.0);
        assert_eq!(runtime.calls, ["next"]);
    }

    #[test]
    fn selector_failure_stops_before_later_values() {
        let mut runtime = SelectedValues::new(vec![1.0, 2.0]);
        runtime.selector_failure = true;

        assert_eq!(sum_by(&mut runtime, &FloatBackend, true), Err(()));
        assert_eq!(runtime.calls, ["next", "select:1"]);
    }
}
