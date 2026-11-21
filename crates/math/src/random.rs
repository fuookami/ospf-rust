//! 随机选择核心 / Random-selection core
//!
//! Python 宿主提供随机位和均匀单位数；范围、拒绝采样、索引提取与连续均匀公式由
//! Rust 决定。
//! The Python host supplies random bits and a uniform unit value; Rust owns range
//! validation, rejection sampling, index extraction, and the continuous uniform formula.

use num_bigint::BigInt;
use num_traits::Zero;

/// 整数随机选择错误 / Integer random-selection error
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UniformIntegerError<E> {
    /// 上界不是正数 / Upper bound is not positive
    InvalidRange,
    /// 熵源失败 / Entropy source failed
    Entropy(E),
}

/// 使用宿主随机位实现无偏 `[0, upper)` 拒绝采样 / Unbiased `[0, upper)` rejection sampling
///
/// `entropy(bit_count)` 必须返回 `[0, 2^bit_count)` 内的非负整数。
/// `entropy(bit_count)` must return a nonnegative integer in `[0, 2^bit_count)`.
pub fn randbelow_with<E, F>(
    upper: &BigInt,
    mut entropy: F,
) -> Result<BigInt, UniformIntegerError<E>>
where
    F: FnMut(u64) -> Result<BigInt, E>,
{
    if upper <= &BigInt::zero() {
        return Err(UniformIntegerError::InvalidRange);
    }
    let bit_count = upper.bits();
    loop {
        let candidate = entropy(bit_count).map_err(UniformIntegerError::Entropy)?;
        if candidate >= BigInt::zero() && &candidate < upper {
            return Ok(candidate);
        }
    }
}

/// 使用宿主随机位实现闭区间整数均匀选择 / Uniform inclusive integer selection through host bits
pub fn uniform_integer_with<E, F>(
    lower: &BigInt,
    upper: &BigInt,
    entropy: F,
) -> Result<BigInt, UniformIntegerError<E>>
where
    F: FnMut(u64) -> Result<BigInt, E>,
{
    if lower > upper {
        return Err(UniformIntegerError::InvalidRange);
    }
    let width = upper - lower + BigInt::from(1);
    randbelow_with(&width, entropy).map(|offset| lower + offset)
}

/// 使用一个宿主均匀单位数计算连续均匀值 / Compute a continuous uniform value from one host unit
///
/// 公式保持 Python `random.uniform` 的 `lower + (upper - lower) * unit` 顺序。
/// The formula preserves Python `random.uniform`'s `lower + (upper - lower) * unit` order.
pub fn uniform_float(lower: f64, upper: f64, unit: f64) -> f64 {
    lower + (upper - lower) * unit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_node_rejects_out_of_range_draws_without_bias() {
        let mut draws = [BigInt::from(7), BigInt::from(5), BigInt::from(4)].into_iter();
        let selected = uniform_integer_with(&BigInt::from(10), &BigInt::from(14), |bits| {
            assert_eq!(bits, 3);
            Ok::<BigInt, ()>(draws.next().unwrap())
        })
        .unwrap();
        assert_eq!(selected, BigInt::from(14));
    }

    #[test]
    fn integer_node_preserves_arbitrary_precision_negative_ranges() {
        let lower = BigInt::from(-1) << 200usize;
        let upper = BigInt::from(-1) << 199usize;
        let selected = uniform_integer_with(&lower, &upper, |bits| -> Result<BigInt, ()> {
            assert!(bits >= 199);
            Ok(BigInt::zero())
        })
        .unwrap();
        assert_eq!(selected, lower);
    }

    #[test]
    fn invalid_ranges_fail_before_requesting_entropy() {
        let result = uniform_integer_with::<(), _>(&BigInt::from(5), &BigInt::from(4), |_| {
            panic!("invalid range requested entropy")
        });
        assert!(matches!(result, Err(UniformIntegerError::InvalidRange)));
        assert!(matches!(
            randbelow_with(&BigInt::zero(), |_| Ok::<BigInt, ()>(BigInt::zero())),
            Err(UniformIntegerError::InvalidRange)
        ));
    }

    #[test]
    fn continuous_uniform_keeps_python_operation_order() {
        assert_eq!(uniform_float(2.0, 6.0, 0.25), 3.0);
        assert_eq!(uniform_float(6.0, 2.0, 0.25), 5.0);
        assert!(uniform_float(0.0, 1.0, f64::NAN).is_nan());
        assert_eq!(uniform_float(0.0, 1.0, 2.0), 2.0);
    }
}
