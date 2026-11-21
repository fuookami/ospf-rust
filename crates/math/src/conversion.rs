//! Python 兼容数值转换 / Python-compatible numeric conversion
//!
//! 标准数值到整数、Float64 和精确有理数的转换在这里完成；Python 适配层只负责
//! 类型分派、对象身份和协议异常。
//! Standard numeric conversions to integers, Float64, and exact rationals live here;
//! the Python adapter only owns type dispatch, object identity, and protocol errors.

use std::fmt::{Display, Formatter};

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{FromPrimitive, ToPrimitive};

/// 数值转换错误 / Numeric conversion error
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversionError {
    /// 结果超出有限 Float64 范围 / Result exceeds the finite Float64 range
    Overflow,
    /// 输入不是有限浮点 / Input is not a finite float
    NonFinite,
}

impl Display for ConversionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Overflow => formatter.write_str("numeric value exceeds finite Float64 range"),
            Self::NonFinite => formatter.write_str("non-finite float has no finite exact rational"),
        }
    }
}

impl std::error::Error for ConversionError {}

/// 将任意精度整数转换为有限 Float64 / Convert an arbitrary-precision integer to finite Float64
///
/// 转换采用二进制最近偶数舍入；溢出返回 [`ConversionError::Overflow`]。
/// Conversion uses round-to-nearest, ties-to-even; overflow returns
/// [`ConversionError::Overflow`].
pub fn integer_to_float(value: &BigInt) -> Result<f64, ConversionError> {
    value
        .to_f64()
        .filter(|converted| converted.is_finite())
        .ok_or(ConversionError::Overflow)
}

/// 将精确有理数转换为有限 Float64 / Convert an exact rational to finite Float64
///
/// 很小但非零的值允许下溢为零，过大或非有限结果返回
/// [`ConversionError::Overflow`]。
/// A tiny nonzero value may underflow to zero; a value that is too large or produces
/// a non-finite result returns [`ConversionError::Overflow`].
pub fn rational_to_float(value: &BigRational) -> Result<f64, ConversionError> {
    value
        .to_f64()
        .filter(|converted| converted.is_finite())
        .ok_or(ConversionError::Overflow)
}

/// 将精确有理数向零截断为整数 / Truncate an exact rational toward zero
pub fn rational_to_integer(value: &BigRational) -> BigInt {
    value.numer() / value.denom()
}

/// 将有限浮点向零截断为任意精度整数 / Truncate a finite float toward zero
pub fn float_to_integer(value: f64) -> Result<BigInt, ConversionError> {
    if !value.is_finite() {
        return Err(ConversionError::NonFinite);
    }
    BigInt::from_f64(value.trunc()).ok_or(ConversionError::Overflow)
}

/// 将有限浮点按其 IEEE 二进制值转换为精确有理数 / Convert a finite float by its exact IEEE bits
pub fn float_to_rational(value: f64) -> Result<BigRational, ConversionError> {
    if !value.is_finite() {
        return Err(ConversionError::NonFinite);
    }
    BigRational::from_float(value).ok_or(ConversionError::NonFinite)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_and_rational_float_conversion_rounds_and_rejects_overflow() {
        assert_eq!(integer_to_float(&BigInt::from(42)), Ok(42.0));
        assert_eq!(
            rational_to_float(&BigRational::new(1.into(), 4.into())),
            Ok(0.25)
        );
        assert_eq!(
            integer_to_float(&(BigInt::from(1) << 2000)),
            Err(ConversionError::Overflow)
        );
    }

    #[test]
    fn rational_integer_conversion_truncates_toward_zero() {
        assert_eq!(
            rational_to_integer(&BigRational::new(7.into(), 2.into())),
            BigInt::from(3)
        );
        assert_eq!(
            rational_to_integer(&BigRational::new((-7).into(), 2.into())),
            BigInt::from(-3)
        );
    }

    #[test]
    fn float_integer_conversion_truncates_toward_zero() {
        assert_eq!(float_to_integer(3.7), Ok(BigInt::from(3)));
        assert_eq!(float_to_integer(-3.7), Ok(BigInt::from(-3)));
        assert_eq!(float_to_integer(f64::NAN), Err(ConversionError::NonFinite));
        assert_eq!(
            float_to_integer(f64::NEG_INFINITY),
            Err(ConversionError::NonFinite)
        );
    }

    #[test]
    fn float_conversion_preserves_exact_binary_and_signed_zero() {
        assert_eq!(
            float_to_rational(0.1),
            Ok(BigRational::from_float(0.1).unwrap())
        );
        assert_eq!(
            float_to_rational(-0.0),
            Ok(BigRational::new(0.into(), 1.into()))
        );
        assert_eq!(
            float_to_rational(f64::INFINITY),
            Err(ConversionError::NonFinite)
        );
        assert_eq!(float_to_rational(f64::NAN), Err(ConversionError::NonFinite));
    }
}
