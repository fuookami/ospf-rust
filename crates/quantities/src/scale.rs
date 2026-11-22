//! 比例尺 / Scale
//!
//! 保持 base^exponent 形式的符号运算，避免精度损失 / Maintains base^exponent form for symbolic computation, avoiding precision loss

use bigdecimal::{BigDecimal, FromPrimitive};
use num_bigint::BigInt;
use num_rational::BigRational;
use once_cell::sync::Lazy;
use ospf_rust_math::operator::reciprocal::Reciprocal;
use ospf_rust_math::ordinary;
use std::cmp::Ordering;
use std::ops::{Div, Mul};
use std::sync::OnceLock;

/// ScaleBase - 高精度数值基
/// ScaleBase - High-precision numeric base
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScaleBase {
    /// 任意精度十进制数
    /// Arbitrary precision decimal number
    Float(BigDecimal),

    /// 任意精度有理数
    /// Arbitrary precision rational number
    Rational(BigRational),
}

impl ScaleBase {
    /// 创建十进制基
    /// Create a decimal base
    pub fn float(value: BigDecimal) -> Self {
        ScaleBase::Float(value)
    }

    /// 创建有理数基
    /// Create a rational base
    pub fn rational(num: BigInt, den: BigInt) -> Self {
        ScaleBase::Rational(BigRational::new(num, den))
    }

    /// 转换为 BigDecimal
    /// Convert to BigDecimal
    pub fn to_big_decimal(&self) -> BigDecimal {
        match self {
            ScaleBase::Float(f) => f.clone(),
            ScaleBase::Rational(r) => {
                BigDecimal::from(r.numer().clone()) / BigDecimal::from(r.denom().clone())
            }
        }
    }
}

impl PartialOrd for ScaleBase {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScaleBase {
    fn cmp(&self, other: &Self) -> Ordering {
        self.to_big_decimal().cmp(&other.to_big_decimal())
    }
}

/// ScaleFactor - 比例因子: base^exponent
/// ScaleFactor - Scale factor: base^exponent
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleFactor {
    /// 底数 / Base
    pub base: ScaleBase,
    /// 指数 / Exponent
    pub exponent: BigDecimal,
}

impl ScaleFactor {
    /// 创建新的比例因子
    /// Create a new scale factor
    pub fn new(base: ScaleBase, exponent: BigDecimal) -> Self {
        Self { base, exponent }
    }

    /// 计算值: base^exponent
    /// Calculate value: base^exponent
    pub fn value(&self) -> BigDecimal {
        if self.exponent == BigDecimal::from(0) {
            return BigDecimal::from(1);
        }
        if self.exponent == BigDecimal::from(1) {
            // 指数 1 必须保持底数原精度；幂函数可能先按上下文舍入。
            // Exponent 1 must retain the exact base because the power routine may round first.
            return self.base.to_big_decimal();
        }
        match &self.base {
            ScaleBase::Float(f) => ordinary::pow(f, &self.exponent),
            ScaleBase::Rational(r) => {
                let f: BigDecimal =
                    BigDecimal::from(r.numer().clone()) / BigDecimal::from(r.denom().clone());
                ordinary::pow(&f, &self.exponent)
            }
        }
    }
}

impl Eq for ScaleFactor {}

/// 复用自有缓冲，移除零指数因子并排序。 / Reuse the owned buffer to remove zero exponents and sort.
fn tidy(mut scales: Vec<ScaleFactor>) -> Vec<ScaleFactor> {
    let zero = BigDecimal::from(0);
    scales.retain(|factor| factor.exponent != zero);
    scales.sort_by(|a, b| a.base.cmp(&b.base));
    scales
}

/// Scale - 比例尺
/// Scale - Unit scale
///
/// 保持符号形式的比例尺，支持精确运算
/// Scale maintaining symbolic form, supporting exact computation
///
/// # Example / 示例
/// ```
/// use ospf_rust_quantities::scale::{Scale, KILO, MILLI};
///
/// let product = KILO.clone() * MILLI.clone();  // 10^3 * 10^-3 = 1
/// ```
#[derive(Clone, Debug)]
pub struct Scale {
    /// 比例因子列表 / List of scale factors
    /// 最终值 = product of all factors / Final value = all factors multiplied
    scales: Vec<ScaleFactor>,
    /// 比例尺的值 / Value of the scale
    value: OnceLock<BigDecimal>,
}

impl Scale {
    /// 创建空比例尺 (值为1)
    /// Create empty scale (value = 1)
    pub fn new() -> Self {
        Self {
            scales: Vec::new(),
            value: OnceLock::new(),
        }
    }

    /// 从底数和指数创建比例尺
    /// Create scale from base and exponent
    pub fn from_base_exponent(base: ScaleBase, exponent: BigDecimal) -> Self {
        if exponent == BigDecimal::from(0) {
            Self::new()
        } else {
            Self {
                scales: vec![ScaleFactor::new(base, exponent)],
                value: OnceLock::new(),
            }
        }
    }

    /// 从整数创建比例尺: base^1
    /// Create scale from integer: base^1
    pub fn from_int(base: i64) -> Self {
        if base == 1 {
            Self::new()
        } else {
            Self::from_base_exponent(
                ScaleBase::float(BigDecimal::from(base)),
                BigDecimal::from(1),
            )
        }
    }

    /// 从浮点数创建比例尺
    /// Create scale from float
    pub fn from_f64(base: f64) -> Self {
        if base == 1.0 {
            Self::new()
        } else {
            Self::from_base_exponent(
                ScaleBase::float(
                    BigDecimal::from_f64(base).expect(
                        "无法从浮点数创建 BigDecimal / Failed to create BigDecimal from f64",
                    ),
                ),
                BigDecimal::from(1),
            )
        }
    }

    /// 从 BigDecimal 创建比例尺
    /// Create scale from BigDecimal
    pub fn from_big_decimal(base: BigDecimal) -> Self {
        if base == BigDecimal::from(1) {
            Self::new()
        } else {
            Self::from_base_exponent(ScaleBase::float(base), BigDecimal::from(1))
        }
    }

    /// 计算比例尺的值
    /// Calculate the value of the scale
    pub fn value(&self) -> &BigDecimal {
        self.value.get_or_init(|| {
            self.scales
                .iter()
                .fold(BigDecimal::from(1), |acc, factor| acc * factor.value())
        })
    }

    /// 幂运算
    /// Power operation
    pub fn pow(&self, exponent: &BigDecimal) -> Scale {
        let value = ordinary::pow(&self.value(), exponent);
        Scale::from_big_decimal(value)
    }
}

impl Default for Scale {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for Scale {
    fn eq(&self, other: &Self) -> bool {
        self.value() == other.value()
    }
}

impl Eq for Scale {}

// ============================================================================
// SI 前缀静态实例 / SI prefix static instances
// ============================================================================

/// 阿托 / atto: 10^-18
pub static ATTO: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(
        ScaleBase::float(BigDecimal::from(10)),
        BigDecimal::from(-18),
    )
});

/// 飞母托 / femto: 10^-15
pub static FEMTO: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(
        ScaleBase::float(BigDecimal::from(10)),
        BigDecimal::from(-15),
    )
});

/// 皮可 / pico: 10^-12
pub static PICO: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(
        ScaleBase::float(BigDecimal::from(10)),
        BigDecimal::from(-12),
    )
});

/// 纳诺 / nano: 10^-9
pub static NANO: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(-9))
});

/// 微 / micro: 10^-6
pub static MICRO: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(-6))
});

/// 毫 / milli: 10^-3
pub static MILLI: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(-3))
});

/// 厘 / centi: 10^-2
pub static CENTI: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(-2))
});

/// 分 / deci: 10^-1
pub static DECI: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(-1))
});

/// 十 / deca: 10^1
pub static DECA: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(1))
});

/// 百 / hecto: 10^2
pub static HECTO: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(2))
});

/// 千 / kilo: 10^3
pub static KILO: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(3))
});

/// 兆 / mega: 10^6
pub static MEGA: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(6))
});

/// 吉咖 / giga: 10^9
pub static GIGA: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(9))
});

/// 太拉 / tera: 10^12
pub static TERA: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(12))
});

/// 拍它 / peta: 10^15
pub static PETA: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(15))
});

/// 艾可萨 / exa: 10^18
pub static EXA: Lazy<Scale> = Lazy::new(|| {
    Scale::from_base_exponent(ScaleBase::float(BigDecimal::from(10)), BigDecimal::from(18))
});

// ============================================================================
// 进制 / Radix
// ============================================================================

/// 二进制 / Binary number
pub static BINARY: Lazy<Scale> = Lazy::new(|| Scale::from_int(2));

/// 八进制 / Octal number
pub static OCTAL: Lazy<Scale> = Lazy::new(|| Scale::from_int(8));

/// 六十进制数 / Sexagesimal number
pub static SEXAGESIMAL: Lazy<Scale> = Lazy::new(|| Scale::from_int(60));

// ============================================================================
// 运算符实现 / Operator implementations
// ============================================================================

impl Mul for Scale {
    type Output = Self;

    fn mul(mut self, rhs: Self) -> Self::Output {
        // 合并两个比例尺的因子
        // Merge factors from both scales
        for rhs_factor in rhs.scales {
            // 查找是否有相同底数的因子
            // Look for factor with same base
            if let Some(existing) = self.scales.iter_mut().find(|f| f.base == rhs_factor.base) {
                existing.exponent += rhs_factor.exponent;
            } else {
                self.scales.push(rhs_factor);
            }
        }
        Scale {
            scales: tidy(self.scales),
            value: OnceLock::new(),
        }
    }
}

impl Mul<&Scale> for Scale {
    type Output = Self;

    fn mul(mut self, rhs: &Scale) -> Self::Output {
        for rhs_factor in &rhs.scales {
            // 查找是否有相同底数的因子
            // Look for factor with same base
            if let Some(existing) = self.scales.iter_mut().find(|f| f.base == rhs_factor.base) {
                existing.exponent += &rhs_factor.exponent;
            } else {
                self.scales.push(rhs_factor.clone());
            }
        }
        Scale {
            scales: tidy(self.scales),
            value: OnceLock::new(),
        }
    }
}

impl Mul for &Scale {
    type Output = Scale;

    fn mul(self, rhs: Self) -> Self::Output {
        let mut result = self.scales.clone();
        for rhs_factor in &rhs.scales {
            // 查找是否有相同底数的因子
            // Look for factor with same base
            let base_to_remove = {
                if let Some(existing) = result.iter_mut().find(|f| f.base == rhs_factor.base) {
                    existing.exponent += &rhs_factor.exponent;
                    if existing.exponent == BigDecimal::from(0) {
                        Some(existing.base.clone())
                    } else {
                        None
                    }
                } else {
                    result.push(rhs_factor.clone());
                    None
                }
            };
            if let Some(base) = base_to_remove {
                result.retain(|f| f.base != base);
            }
        }
        Scale {
            scales: result,
            value: OnceLock::new(),
        }
    }
}

impl Div for Scale {
    type Output = Self;

    fn div(mut self, rhs: Self) -> Self::Output {
        // 将 rhs 的指数取反后合并
        // Negate rhs exponents and merge
        for rhs_factor in rhs.scales {
            if let Some(existing) = self.scales.iter_mut().find(|f| f.base == rhs_factor.base) {
                existing.exponent -= rhs_factor.exponent;
            } else {
                self.scales
                    .push(ScaleFactor::new(rhs_factor.base, -rhs_factor.exponent));
            }
        }
        Scale {
            scales: tidy(self.scales),
            value: OnceLock::new(),
        }
    }
}

impl Div<&Scale> for Scale {
    type Output = Self;

    fn div(mut self, rhs: &Scale) -> Self::Output {
        for rhs_factor in &rhs.scales {
            if let Some(existing) = self.scales.iter_mut().find(|f| f.base == rhs_factor.base) {
                existing.exponent -= &rhs_factor.exponent;
            } else {
                self.scales.push(ScaleFactor::new(
                    rhs_factor.base.clone(),
                    -&rhs_factor.exponent,
                ));
            }
        }
        Scale {
            scales: tidy(self.scales),
            value: OnceLock::new(),
        }
    }
}

impl Div for &Scale {
    type Output = Scale;

    fn div(self, rhs: Self) -> Self::Output {
        let mut result = self.scales.clone();
        for rhs_factor in &rhs.scales {
            // 查找是否有相同底数的因子
            // Look for factor with same base
            let base_to_remove = {
                if let Some(existing) = result.iter_mut().find(|f| f.base == rhs_factor.base) {
                    existing.exponent += -&rhs_factor.exponent;
                    if existing.exponent == BigDecimal::from(0) {
                        Some(existing.base.clone())
                    } else {
                        None
                    }
                } else {
                    result.push(ScaleFactor::new(
                        rhs_factor.base.clone(),
                        -&rhs_factor.exponent,
                    ));
                    None
                }
            };
            if let Some(base) = base_to_remove {
                result.retain(|f| f.base != base);
            }
        }
        Scale {
            scales: result,
            value: OnceLock::new(),
        }
    }
}

impl Mul<i64> for Scale {
    type Output = Self;

    fn mul(mut self, rhs: i64) -> Self::Output {
        for factor in self.scales.iter_mut() {
            factor.exponent *= rhs;
        }
        Scale {
            scales: self.scales,
            value: OnceLock::new(),
        }
    }
}

impl Mul<i64> for &Scale {
    type Output = Scale;

    fn mul(self, rhs: i64) -> Self::Output {
        Scale {
            scales: self
                .scales
                .iter()
                .map(|f| ScaleFactor {
                    base: f.base.clone(),
                    exponent: &f.exponent * BigDecimal::from(rhs),
                })
                .collect(),
            value: OnceLock::new(),
        }
    }
}

impl Div<i64> for Scale {
    type Output = Self;

    fn div(mut self, rhs: i64) -> Self::Output {
        for factor in self.scales.iter_mut() {
            factor.exponent -= rhs;
        }
        Scale {
            scales: self.scales,
            value: OnceLock::new(),
        }
    }
}

impl Div<i64> for &Scale {
    type Output = Scale;

    fn div(self, rhs: i64) -> Self::Output {
        Scale {
            scales: self
                .scales
                .iter()
                .map(|f| ScaleFactor {
                    base: f.base.clone(),
                    exponent: &f.exponent - BigDecimal::from(rhs),
                })
                .collect(),
            value: OnceLock::new(),
        }
    }
}

impl Mul<f64> for Scale {
    type Output = Self;

    fn mul(mut self, rhs: f64) -> Self::Output {
        for factor in self.scales.iter_mut() {
            factor.exponent += BigDecimal::from_f64(rhs)
                .expect("无法从浮点数创建 BigDecimal / Failed to create BigDecimal from f64")
        }
        Scale {
            scales: self.scales,
            value: OnceLock::new(),
        }
    }
}

impl Mul<f64> for &Scale {
    type Output = Scale;

    fn mul(self, rhs: f64) -> Self::Output {
        Scale {
            scales: self
                .scales
                .iter()
                .map(|f| ScaleFactor {
                    base: f.base.clone(),
                    exponent: &f.exponent
                        + BigDecimal::from_f64(rhs).expect(
                            "无法从浮点数创建 BigDecimal / Failed to create BigDecimal from f64",
                        ),
                })
                .collect(),
            value: OnceLock::new(),
        }
    }
}

impl Div<f64> for Scale {
    type Output = Self;

    fn div(mut self, rhs: f64) -> Self::Output {
        for factor in self.scales.iter_mut() {
            factor.exponent -= BigDecimal::from_f64(rhs)
                .expect("无法从浮点数创建 BigDecimal / Failed to create BigDecimal from f64");
        }
        Scale {
            scales: self.scales,
            value: OnceLock::new(),
        }
    }
}

impl Div<f64> for &Scale {
    type Output = Scale;

    fn div(self, rhs: f64) -> Self::Output {
        Scale {
            scales: self
                .scales
                .iter()
                .map(|f| ScaleFactor {
                    base: f.base.clone(),
                    exponent: &f.exponent
                        - BigDecimal::from_f64(rhs).expect(
                            "无法从浮点数创建 BigDecimal / Failed to create BigDecimal from f64",
                        ),
                })
                .collect(),
            value: OnceLock::new(),
        }
    }
}

impl Reciprocal for Scale {
    type Output = Self;

    fn reciprocal(self) -> Self {
        Scale {
            scales: self
                .scales
                .iter()
                .map(|f| ScaleFactor {
                    base: f.base.clone(),
                    exponent: -&f.exponent,
                })
                .collect(),
            value: OnceLock::new(),
        }
    }
}

impl Reciprocal for &Scale {
    type Output = Scale;

    fn reciprocal(self) -> Scale {
        Scale {
            scales: self
                .scales
                .iter()
                .map(|f| ScaleFactor {
                    base: f.base.clone(),
                    exponent: -&f.exponent,
                })
                .collect(),
            value: OnceLock::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bigdecimal::Num;

    #[test]
    fn test_scale_creation() {
        let one = Scale::new();
        assert_eq!(one.value(), &BigDecimal::from(1));

        assert!(
            (KILO.value() - BigDecimal::from(1000)).abs()
                < BigDecimal::from_str_radix("0.0001", 10).unwrap()
        );
    }

    #[test]
    fn test_scale_multiplication() {
        let product = KILO.clone() * MILLI.clone();
        assert!(
            (product.value() - BigDecimal::from(1)).abs()
                < BigDecimal::from_str_radix("0.0001", 10).unwrap()
        );
    }

    #[test]
    fn test_scale_division() {
        let result = KILO.clone() / KILO.clone();
        println!("{:?}", result.value());
        assert!(
            (result.value() - BigDecimal::from(1)).abs()
                < BigDecimal::from_str_radix("0.0001", 10).unwrap()
        );
    }

    #[test]
    fn test_scale_with_float() {
        let inch = Scale::from_f64(2.54);
        let val = inch.value();
        assert!(val > &BigDecimal::from(2) && val < &BigDecimal::from(3));
    }

    #[test]
    fn test_scale_factor_unit_exponent_preserves_exact_base() {
        let exact = BigDecimal::try_from(-4.608_638_510_677_939e226).unwrap();
        let factor = ScaleFactor::new(ScaleBase::float(exact.clone()), BigDecimal::from(1));
        assert_eq!(factor.value(), exact);
    }

    #[test]
    fn test_owned_scale_operators_reuse_buffer_and_reset_cache() {
        for divide in [false, true] {
            for borrowed_rhs in [false, true] {
                let mut scales = Vec::with_capacity(8);
                for base in [3, 2] {
                    scales.push(ScaleFactor::new(
                        ScaleBase::float(BigDecimal::from(base)),
                        BigDecimal::from(1),
                    ));
                }
                let lhs = Scale {
                    scales,
                    value: OnceLock::new(),
                };
                let rhs = Scale::from_int(2);
                let expected = if divide { &lhs / &rhs } else { &lhs * &rhs };
                let _ = lhs.value();
                assert!(lhs.value.get().is_some());
                let pointer = lhs.scales.as_ptr();
                let capacity = lhs.scales.capacity();

                let result = match (divide, borrowed_rhs) {
                    (false, false) => lhs * rhs.clone(),
                    (false, true) => lhs * &rhs,
                    (true, false) => lhs / rhs.clone(),
                    (true, true) => lhs / &rhs,
                };

                assert_eq!(result.scales.as_ptr(), pointer);
                assert_eq!(result.scales.capacity(), capacity);
                assert!(result.value.get().is_none());
                assert_eq!(result.value(), expected.value());
                assert_eq!(rhs.scales.len(), 1);
                assert_eq!(rhs.scales[0].exponent, BigDecimal::from(1));
                assert!(
                    result
                        .scales
                        .iter()
                        .all(|factor| factor.exponent != BigDecimal::from(0))
                );
                assert!(
                    result
                        .scales
                        .windows(2)
                        .all(|pair| pair[0].base <= pair[1].base)
                );
                assert_eq!(result.scales.len(), if divide { 1 } else { 2 });
            }
        }
    }

    #[test]
    fn test_owned_scale_cancellation_and_rational_factors() {
        let rational = Scale::from_base_exponent(
            ScaleBase::rational(BigInt::from(3), BigInt::from(2)),
            BigDecimal::from(1),
        );
        let inverse = Scale::from_base_exponent(
            ScaleBase::rational(BigInt::from(3), BigInt::from(2)),
            BigDecimal::from(-1),
        );
        for borrowed_rhs in [false, true] {
            let product = if borrowed_rhs {
                rational.clone() * &inverse
            } else {
                rational.clone() * inverse.clone()
            };
            let quotient = if borrowed_rhs {
                rational.clone() / &rational
            } else {
                rational.clone() / rational.clone()
            };
            assert!(product.scales.is_empty());
            assert!(quotient.scales.is_empty());
            assert_eq!(product.value(), &BigDecimal::from(1));
            assert_eq!(quotient.value(), &BigDecimal::from(1));
        }
    }
}
