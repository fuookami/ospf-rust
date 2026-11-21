//! 任务资源需求的去重、匹配与筛选 / Deduplication, matching and selection of task resource demands.

use ospf_rust_framework::python_sum::{PythonSum, PythonSumBackend, PythonSumNanPolicy};

/// 资源记录和键比较的调用方协议 / Caller protocols for resource records and key comparison.
pub trait TaskResourceBackend {
    /// 资源与需求量记录 / Resource and demand record.
    type Pair;
    /// 资源键 / Resource key.
    type Key;
    /// 原需求量 / Original demand amount.
    type Amount;
    /// 键比较的原始结果 / Original result of key comparison.
    type Comparison;
    /// 保持首次出现顺序的键集合 / Key collection preserving first appearance.
    type Keys;
    /// 协议错误 / Protocol error.
    type Error;

    /// 读取资源键 / Read the resource key.
    fn key(&self, pair: &Self::Pair) -> Result<Self::Key, Self::Error>;
    /// 读取需求量 / Read the demand amount.
    fn amount(&self, pair: &Self::Pair) -> Result<Self::Amount, Self::Error>;
    /// 按调用方协议比较键 / Compare keys using the caller's protocol.
    fn compare(&self, left: &Self::Key, right: &Self::Key)
    -> Result<Self::Comparison, Self::Error>;
    /// 按调用方协议取真值 / Obtain a truth value using the caller's protocol.
    fn truth(&self, value: &Self::Comparison) -> Result<bool, Self::Error>;
    /// 新建有序键集合 / Create an ordered key collection.
    fn empty_keys(&self) -> Result<Self::Keys, Self::Error>;
    /// 加入资源键并保留首次出现的对象 / Insert a key while retaining its first instance.
    fn insert_key(&self, keys: &mut Self::Keys, key: &Self::Key) -> Result<(), Self::Error>;
    /// 映射生成器主体错误 / Map an error produced inside a generator body.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

/// 资源需求求和的调用方数值协议 / Caller numeric protocols for resource-demand summation.
pub trait TaskResourceSumBackend: TaskResourceBackend {
    /// 精确内建整数且适合平台 C long 时返回其值。 / Return an exact builtin integer fitting C long.
    fn exact_integer(&self, value: &Self::Amount) -> Result<Option<isize>, Self::Error>;
    /// 浮点累加状态下接受任意整数实例。 / Accept integer instances while accumulating a float.
    fn integer_for_float(&self, value: &Self::Amount) -> Result<Option<isize>, Self::Error>;
    /// 将整数实例转换为浮点数。 / Convert an integer instance to a float.
    fn integer_as_float(&self, value: &Self::Amount) -> Result<Option<f64>, Self::Error>;
    /// 读取精确内建浮点数。 / Read an exact builtin float.
    fn exact_float(&self, value: &Self::Amount) -> Result<Option<f64>, Self::Error>;
    /// 读取复数累加可接受的浮点实例。 / Read a float instance accepted by complex summation.
    fn float_for_complex(&self, value: &Self::Amount) -> Result<Option<f64>, Self::Error>;
    /// 读取精确内建复数。 / Read an exact builtin complex number.
    fn exact_complex(&self, value: &Self::Amount) -> Result<Option<(f64, f64)>, Self::Error>;
    /// 创建整数。 / Construct an integer.
    fn integer(&self, value: isize) -> Result<Self::Amount, Self::Error>;
    /// 创建浮点数。 / Construct a float.
    fn float(&self, value: f64) -> Result<Self::Amount, Self::Error>;
    /// 创建复数。 / Construct a complex number.
    fn complex(&self, real: f64, imag: f64) -> Result<Self::Amount, Self::Error>;
    /// 使用调用方加法协议。 / Add using the caller's protocol.
    fn add(&self, left: &Self::Amount, right: &Self::Amount) -> Result<Self::Amount, Self::Error>;
    /// 宿主是否使用 Python 3.14 起的混合数值求和。 /
    /// Whether the host uses Python 3.14-and-later mixed-numeric summation.
    fn modern_sum(&self) -> bool;
    /// 宿主内建求和的 NaN 载荷选择规则。 / NaN payload selection in the host builtin sum.
    fn nan_policy(&self) -> PythonSumNanPolicy;
}

struct ResourceSumAdapter<'a, B: TaskResourceSumBackend>(&'a B);

impl<B: TaskResourceSumBackend> PythonSumBackend<B::Amount, B::Error>
    for ResourceSumAdapter<'_, B>
{
    fn exact_integer(&self, value: &B::Amount) -> Result<Option<isize>, B::Error> {
        self.0.exact_integer(value)
    }

    fn integer_for_float(&self, value: &B::Amount) -> Result<Option<isize>, B::Error> {
        self.0.integer_for_float(value)
    }

    fn integer_as_float(&self, value: &B::Amount) -> Result<Option<f64>, B::Error> {
        self.0.integer_as_float(value)
    }

    fn exact_float(&self, value: &B::Amount) -> Result<Option<f64>, B::Error> {
        self.0.exact_float(value)
    }

    fn float_for_complex(&self, value: &B::Amount) -> Result<Option<f64>, B::Error> {
        self.0.float_for_complex(value)
    }

    fn exact_complex(&self, value: &B::Amount) -> Result<Option<(f64, f64)>, B::Error> {
        self.0.exact_complex(value)
    }

    fn integer(&self, value: isize) -> Result<B::Amount, B::Error> {
        self.0.integer(value)
    }

    fn float(&self, value: f64) -> Result<B::Amount, B::Error> {
        self.0.float(value)
    }

    fn complex(&self, real: f64, imag: f64) -> Result<B::Amount, B::Error> {
        self.0.complex(real, imag)
    }

    fn add(&self, left: &B::Amount, right: &B::Amount) -> Result<B::Amount, B::Error> {
        self.0.add(left, right)
    }
}

/// 取得按首次出现顺序去重的资源键 / Collect resource keys in first-appearance order.
pub fn resource_keys<B, I>(backend: &B, pairs: I) -> Result<B::Keys, B::Error>
where
    B: TaskResourceBackend,
    I: IntoIterator<Item = Result<B::Pair, B::Error>>,
{
    let mut keys = backend.empty_keys()?;
    for pair in pairs {
        let pair = pair?;
        let key = backend
            .key(&pair)
            .map_err(|error| backend.generator_body_error(error))?;
        backend.insert_key(&mut keys, &key)?;
    }
    Ok(keys)
}

/// 短路检查资源键；比较在生成器主体，真值检查由消费方执行。
/// Check resource membership with short-circuiting; comparison belongs to the generator,
/// while truth testing belongs to its consumer.
pub fn requires_resource<B, I>(backend: &B, pairs: I, wanted: &B::Key) -> Result<bool, B::Error>
where
    B: TaskResourceBackend,
    I: IntoIterator<Item = Result<B::Pair, B::Error>>,
{
    for pair in pairs {
        let pair = pair?;
        let key = backend
            .key(&pair)
            .map_err(|error| backend.generator_body_error(error))?;
        let comparison = backend
            .compare(&key, wanted)
            .map_err(|error| backend.generator_body_error(error))?;
        if backend.truth(&comparison)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 惰性取出下一个匹配需求量；累加由调用方的数值协议执行。
/// Lazily select the next matching amount; accumulation uses the caller's numeric protocol.
pub fn next_resource_demand<B, I>(
    backend: &B,
    pairs: &mut I,
    wanted: &B::Key,
) -> Result<Option<B::Amount>, B::Error>
where
    B: TaskResourceBackend,
    I: Iterator<Item = Result<B::Pair, B::Error>>,
{
    for pair in pairs {
        let pair = pair?;
        let key = backend
            .key(&pair)
            .map_err(|error| backend.generator_body_error(error))?;
        let comparison = backend
            .compare(&key, wanted)
            .map_err(|error| backend.generator_body_error(error))?;
        if backend
            .truth(&comparison)
            .map_err(|error| backend.generator_body_error(error))?
        {
            return backend
                .amount(&pair)
                .map(Some)
                .map_err(|error| backend.generator_body_error(error));
        }
    }
    Ok(None)
}

/// 惰性筛选并汇总匹配资源需求。 /
/// Lazily select and total matching resource demands.
pub fn resource_demand<B, I>(
    backend: &B,
    mut pairs: I,
    wanted: &B::Key,
) -> Result<B::Amount, B::Error>
where
    B: TaskResourceSumBackend,
    I: Iterator<Item = Result<B::Pair, B::Error>>,
{
    let adapter = ResourceSumAdapter(backend);
    let modern = backend.modern_sum();
    let nan_policy = backend.nan_policy();
    let mut sum = PythonSum::new();
    while let Some(amount) = next_resource_demand(backend, &mut pairs, wanted)? {
        sum = sum.add_with_nan_policy(&adapter, &amount, modern, nan_policy)?;
    }
    sum.finish(&adapter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;

    struct Backend;

    impl TaskResourceBackend for Backend {
        type Pair = (String, i32);
        type Key = String;
        type Amount = i32;
        type Comparison = bool;
        type Keys = Vec<String>;
        type Error = Infallible;

        fn key(&self, pair: &Self::Pair) -> Result<String, Infallible> {
            Ok(pair.0.clone())
        }
        fn amount(&self, pair: &Self::Pair) -> Result<i32, Infallible> {
            Ok(pair.1)
        }
        fn compare(&self, left: &String, right: &String) -> Result<bool, Infallible> {
            Ok(left == right)
        }
        fn truth(&self, value: &bool) -> Result<bool, Infallible> {
            Ok(*value)
        }
        fn empty_keys(&self) -> Result<Vec<String>, Infallible> {
            Ok(Vec::new())
        }
        fn insert_key(&self, keys: &mut Vec<String>, key: &String) -> Result<(), Infallible> {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
            Ok(())
        }
    }

    impl TaskResourceSumBackend for Backend {
        fn exact_integer(&self, value: &i32) -> Result<Option<isize>, Infallible> {
            Ok(Some(*value as isize))
        }

        fn integer_for_float(&self, value: &i32) -> Result<Option<isize>, Infallible> {
            Ok(Some(*value as isize))
        }

        fn integer_as_float(&self, value: &i32) -> Result<Option<f64>, Infallible> {
            Ok(Some(f64::from(*value)))
        }

        fn exact_float(&self, _: &i32) -> Result<Option<f64>, Infallible> {
            Ok(None)
        }

        fn float_for_complex(&self, _: &i32) -> Result<Option<f64>, Infallible> {
            Ok(None)
        }

        fn exact_complex(&self, _: &i32) -> Result<Option<(f64, f64)>, Infallible> {
            Ok(None)
        }

        fn integer(&self, value: isize) -> Result<i32, Infallible> {
            Ok(value as i32)
        }

        fn float(&self, _: f64) -> Result<i32, Infallible> {
            unreachable!()
        }

        fn complex(&self, _: f64, _: f64) -> Result<i32, Infallible> {
            unreachable!()
        }

        fn add(&self, left: &i32, right: &i32) -> Result<i32, Infallible> {
            Ok(left + right)
        }

        fn modern_sum(&self) -> bool {
            true
        }

        fn nan_policy(&self) -> PythonSumNanPolicy {
            PythonSumNanPolicy::default()
        }
    }

    struct FloatBackend;

    impl TaskResourceBackend for FloatBackend {
        type Pair = (String, f64);
        type Key = String;
        type Amount = f64;
        type Comparison = bool;
        type Keys = Vec<String>;
        type Error = Infallible;

        fn key(&self, pair: &Self::Pair) -> Result<String, Infallible> {
            Ok(pair.0.clone())
        }

        fn amount(&self, pair: &Self::Pair) -> Result<f64, Infallible> {
            Ok(pair.1)
        }

        fn compare(&self, left: &String, right: &String) -> Result<bool, Infallible> {
            Ok(left == right)
        }

        fn truth(&self, value: &bool) -> Result<bool, Infallible> {
            Ok(*value)
        }

        fn empty_keys(&self) -> Result<Vec<String>, Infallible> {
            Ok(Vec::new())
        }

        fn insert_key(&self, keys: &mut Vec<String>, key: &String) -> Result<(), Infallible> {
            keys.push(key.clone());
            Ok(())
        }
    }

    impl TaskResourceSumBackend for FloatBackend {
        fn exact_integer(&self, _: &f64) -> Result<Option<isize>, Infallible> {
            Ok(None)
        }

        fn integer_for_float(&self, _: &f64) -> Result<Option<isize>, Infallible> {
            Ok(None)
        }

        fn integer_as_float(&self, _: &f64) -> Result<Option<f64>, Infallible> {
            Ok(None)
        }

        fn exact_float(&self, value: &f64) -> Result<Option<f64>, Infallible> {
            Ok(Some(*value))
        }

        fn float_for_complex(&self, _: &f64) -> Result<Option<f64>, Infallible> {
            Ok(None)
        }

        fn exact_complex(&self, _: &f64) -> Result<Option<(f64, f64)>, Infallible> {
            Ok(None)
        }

        fn integer(&self, value: isize) -> Result<f64, Infallible> {
            Ok(value as f64)
        }

        fn float(&self, value: f64) -> Result<f64, Infallible> {
            Ok(value)
        }

        fn complex(&self, _: f64, _: f64) -> Result<f64, Infallible> {
            unreachable!()
        }

        fn add(&self, left: &f64, right: &f64) -> Result<f64, Infallible> {
            Ok(left + right)
        }

        fn modern_sum(&self) -> bool {
            true
        }

        fn nan_policy(&self) -> PythonSumNanPolicy {
            PythonSumNanPolicy::default()
        }
    }

    fn pairs() -> Vec<Result<(String, i32), Infallible>> {
        vec![
            Ok(("a".into(), 2)),
            Ok(("b".into(), 3)),
            Ok(("a".into(), 4)),
        ]
    }

    #[test]
    fn deduplicates_keys_and_selects_matching_amounts_in_order() {
        assert_eq!(resource_keys(&Backend, pairs()).unwrap(), vec!["a", "b"]);
        assert!(requires_resource(&Backend, pairs(), &"b".into()).unwrap());
        assert!(!requires_resource(&Backend, pairs(), &"c".into()).unwrap());
        let mut iter = pairs().into_iter();
        assert_eq!(
            next_resource_demand(&Backend, &mut iter, &"a".into()).unwrap(),
            Some(2)
        );
        assert_eq!(
            next_resource_demand(&Backend, &mut iter, &"a".into()).unwrap(),
            Some(4)
        );
        assert_eq!(
            next_resource_demand(&Backend, &mut iter, &"a".into()).unwrap(),
            None
        );
    }

    #[test]
    fn demand_uses_an_integer_identity_for_no_matches() {
        assert_eq!(
            resource_demand(&Backend, pairs().into_iter(), &"missing".into()).unwrap(),
            0
        );
    }

    #[test]
    fn demand_filters_and_preserves_compensated_float_order() {
        let pairs = vec![
            Ok(("a".into(), 1e16)),
            Ok(("b".into(), 1.0)),
            Ok(("a".into(), 1.0)),
            Ok(("a".into(), -1e16)),
        ];

        assert_eq!(
            resource_demand(&FloatBackend, pairs.into_iter(), &"a".into()).unwrap(),
            1.0
        );
    }
}
