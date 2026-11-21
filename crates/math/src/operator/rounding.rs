//! Python-compatible decimal rounding.
//! 与 Python 兼容的十进制舍入。

use bigdecimal::{BigDecimal, RoundingMode};
use num_bigint::{BigInt, BigUint};
use num_traits::{FromPrimitive, One, Signed, ToPrimitive, Zero};

/// The maximum number of fractional decimal digits in a finite binary64 value.
/// 有限 binary64 值可能包含的最大十进制小数位数。
const BINARY64_MAX_FRACTIONAL_DIGITS: u32 = 1074;

/// Every finite binary64 value becomes zero below this decimal quantum.
/// 低于该十进制数量级时，所有有限 binary64 值都会舍入为零。
const BINARY64_MIN_ROUNDING_DIGITS: i64 = -308;

/// Errors produced by Python-compatible floating-point rounding.
/// Python 兼容浮点舍入产生的错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingError {
    /// The rounded decimal value is too large for binary64.
    /// 舍入后的十进制值超出 binary64 表示范围。
    Overflow,
    /// An internal exact-decimal conversion produced an invalid value.
    /// 内部精确十进制转换产生了非法值。
    InvalidDecimal,
}

/// Round a finite or non-finite binary64 value like Python `round(value, digits)`.
/// 按 Python `round(value, digits)` 对 binary64 值进行舍入。
///
/// The source binary64 bits are expanded to the exact decimal value represented
/// by the float, rounded half-to-even at the requested decimal quantum, and then
/// converted back to the nearest binary64 value. This preserves CPython behavior
/// for values such as `round(2.675, 2) == 2.67`, subnormal values, signed zero,
/// and multiplication that would round beyond the binary64 range.
///
/// 源 binary64 位会先展开为浮点实际表示的精确十进制值，再按目标十进制量子
/// 执行 half-to-even 舍入，最后转换为最近的 binary64。这样可保留 CPython 对
/// `round(2.675, 2) == 2.67`、子正规数、带符号零和超出 binary64 范围的舍入进位
/// 等行为。
pub fn round_to_f64(value: f64, digits: &BigInt) -> Result<f64, RoundingError> {
    if !value.is_finite() || value == 0.0 {
        return Ok(value);
    }

    if digits > &BigInt::from(BINARY64_MAX_FRACTIONAL_DIGITS) {
        return Ok(value);
    }
    if digits < &BigInt::from(BINARY64_MIN_ROUNDING_DIGITS) {
        return Ok(0.0_f64.copysign(value));
    }

    let digits = digits.to_i64().ok_or(RoundingError::InvalidDecimal)?;
    let decimal = BigDecimal::from_f64(value).ok_or(RoundingError::InvalidDecimal)?;
    let rounded = decimal.with_scale_round(digits, RoundingMode::HalfEven);
    let output = rounded
        .to_string()
        .parse::<f64>()
        .map_err(|_| RoundingError::InvalidDecimal)?;

    if output.is_infinite() {
        return Err(RoundingError::Overflow);
    }
    if output == 0.0 {
        Ok(0.0_f64.copysign(value))
    } else {
        Ok(output)
    }
}

/// Round an arbitrary-precision integer like Python `round(value, digits)`.
/// 按 Python `round(value, digits)` 对任意精度整数进行舍入。
///
/// Positive decimal precision leaves an integer unchanged. Negative precision
/// rounds to a multiple of the corresponding nonnegative power of ten and uses
/// half-to-even for exact ties.
///
/// 正十进制精度不会改变整数；负精度会舍入到对应的十的非负次幂倍数，精确中点
/// 使用 half-to-even。
pub fn round_to_bigint(value: &BigInt, digits: &BigInt) -> BigInt {
    if !digits.is_negative() || value.is_zero() {
        return value.clone();
    }

    let scale = -digits;
    let magnitude = value.abs();
    let decimal_digits = magnitude.to_str_radix(10).len();
    if scale > BigInt::from(decimal_digits) {
        return BigInt::zero();
    }

    let unit = ten_to_the(
        scale
            .to_biguint()
            .expect("a nonnegative BigInt always converts to BigUint"),
    );
    let quotient = value / &unit;
    let remainder = value % &unit;
    let adjustment = match (remainder.abs() * BigInt::from(2_u8)).cmp(&unit) {
        std::cmp::Ordering::Less => BigInt::zero(),
        std::cmp::Ordering::Greater => BigInt::from(if value.is_negative() { -1 } else { 1 }),
        std::cmp::Ordering::Equal if quotient.bit(0) => {
            BigInt::from(if value.is_negative() { -1 } else { 1 })
        }
        std::cmp::Ordering::Equal => BigInt::zero(),
    };
    (quotient + adjustment) * unit
}

fn ten_to_the(mut exponent: BigUint) -> BigInt {
    let mut result = BigInt::one();
    let mut factor = BigInt::from(10_u8);
    while !exponent.is_zero() {
        if exponent.bit(0) {
            result *= &factor;
        }
        exponent >>= 1_u8;
        if !exponent.is_zero() {
            factor = &factor * &factor;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{RoundingError, round_to_bigint, round_to_f64};
    use num_bigint::BigInt;
    use num_traits::One;

    fn rounded_float(value: f64, digits: i32) -> f64 {
        round_to_f64(value, &BigInt::from(digits)).expect("binary64 rounding")
    }

    #[test]
    fn float_rounding_preserves_cpython_decimal_and_tie_boundaries() {
        assert_eq!(rounded_float(2.675, 2).to_bits(), 2.67_f64.to_bits());
        assert_eq!(rounded_float(2.5, 0).to_bits(), 2.0_f64.to_bits());
        assert_eq!(rounded_float(3.5, 0).to_bits(), 4.0_f64.to_bits());
        assert_eq!(rounded_float(-2.5, 0).to_bits(), (-2.0_f64).to_bits());
        assert_eq!(rounded_float(-3.5, 0).to_bits(), (-4.0_f64).to_bits());
        assert_eq!(rounded_float(5e-324, 323).to_bits(), 0.0_f64.to_bits());
        assert_eq!(
            round_to_f64(1.0, &BigInt::from(10_u8).pow(400))
                .expect("large positive precision")
                .to_bits(),
            1.0_f64.to_bits()
        );
    }

    #[test]
    fn float_rounding_preserves_nonfinite_signed_zero_and_overflow() {
        assert!(rounded_float(f64::NAN, 2).is_nan());
        assert_eq!(rounded_float(f64::INFINITY, 2), f64::INFINITY);
        assert_eq!(rounded_float(-0.0, 2).to_bits(), (-0.0_f64).to_bits());
        assert_eq!(
            round_to_f64(-1.0, &(-BigInt::from(10_u8).pow(400)))
                .expect("large negative precision")
                .to_bits(),
            (-0.0_f64).to_bits()
        );
        assert_eq!(
            round_to_f64(f64::MAX, &BigInt::from(-308)),
            Err(RoundingError::Overflow)
        );
    }

    #[test]
    fn integer_rounding_uses_half_even_and_arbitrary_precision() {
        for (value, digits, expected) in [
            (15, -1, 20),
            (25, -1, 20),
            (-15, -1, -20),
            (-25, -1, -20),
            (35, -1, 40),
            (123, 2, 123),
            (123, -5, 0),
        ] {
            assert_eq!(
                round_to_bigint(&BigInt::from(value), &BigInt::from(digits)),
                BigInt::from(expected)
            );
        }

        let huge = BigInt::from(10_u8).pow(100);
        assert_eq!(
            round_to_bigint(&huge, &BigInt::from(-100)),
            BigInt::from(10_u8).pow(100)
        );
        assert_eq!(round_to_bigint(&huge, &BigInt::from(-101)), BigInt::from(0));
        assert_eq!(
            round_to_bigint(&BigInt::one(), &(-BigInt::from(10_u8).pow(400))),
            BigInt::from(0)
        );
    }
}
