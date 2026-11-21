//! # 最大公约数算法 / Greatest Common Divisor Algorithm
//!
//! 提供计算最大公约数（GCD）的功能。
//! Provides functionality to calculate the Greatest Common Divisor (GCD).

use num_bigint::BigInt;
use num_traits::{Signed, Zero};

/// 计算两个数的最大公约数（欧几里得算法）
/// Calculate GCD of two numbers (Euclidean algorithm)
///
/// # 参数 / Parameters
///
/// * `x` - 第一个非负整数 / First non-negative integer
/// * `y` - 第二个非负整数 / Second non-negative integer
///
/// # 返回值 / Returns
///
/// 最大公约数 / Greatest common divisor
///
/// # 示例 / Example
///
/// ```
/// use ospf_rust_math::ordinary::gcd;
///
/// assert_eq!(gcd(12, 8), 4);
/// assert_eq!(gcd(17, 13), 1);
/// ```
pub fn gcd(x: usize, y: usize) -> usize {
    if x == 0 {
        return y;
    }
    if y == 0 {
        return x;
    }

    let mut a = x;
    let mut b = y;
    while b != 0 {
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        b -= a;
    }
    a
}

/// 使用取模优化的 GCD 算法
/// GCD algorithm optimized with modulo
///
/// # 参数 / Parameters
///
/// * `x` - 第一个非负整数 / First non-negative integer
/// * `y` - 第二个非负整数 / Second non-negative integer
///
/// # 返回值 / Returns
///
/// 最大公约数 / Greatest common divisor
///
/// # 示例 / Example
///
/// ```
/// use ospf_rust_math::ordinary::gcd_mod;
///
/// assert_eq!(gcd_mod(12, 8), 4);
/// assert_eq!(gcd_mod(17, 13), 1);
/// ```
pub fn gcd_mod(x: usize, y: usize) -> usize {
    if x == 0 {
        return y;
    }
    if y == 0 {
        return x;
    }

    let mut a = x;
    let mut b = y;
    while b != 0 {
        let temp = b;
        b = a % b;
        a = temp;
    }
    a
}

/// 计算多个数的最大公约数
/// Calculate GCD of multiple numbers
///
/// # 参数 / Parameters
///
/// * `numbers` - 数的迭代器 / Iterator of numbers
///
/// # 返回值 / Returns
///
/// 最大公约数 / Greatest common divisor
///
/// # 示例 / Example
///
/// ```
/// use ospf_rust_math::ordinary::gcd_many;
///
/// assert_eq!(gcd_many(vec![12, 8, 4]), 4);
/// assert_eq!(gcd_many(vec![17, 13, 11]), 1);
/// ```
pub fn gcd_many<I>(numbers: I) -> usize
where
    I: IntoIterator<Item = usize>,
{
    let mut iter = numbers.into_iter();
    let first = match iter.next() {
        Some(n) => n,
        None => return 1, // 空集合返回 1
    };

    iter.fold(first, |acc, x| gcd_mod(acc, x))
}

/// 计算两个 i64 数的最大公约数
/// Calculate GCD of two i64 numbers
///
/// # 参数 / Parameters
///
/// * `x` - 第一个整数 / First integer
/// * `y` - 第二个整数 / Second integer
///
/// # 返回值 / Returns
///
/// 最大公约数 / Greatest common divisor
pub fn gcd_i64(x: i64, y: i64) -> i64 {
    let x = x.abs();
    let y = y.abs();
    gcd_mod(x as usize, y as usize) as i64
}

/// 计算两个任意精度整数的最大公约数。
/// Calculate the greatest common divisor of two arbitrary-precision integers.
///
/// 结果非负；零与零的最大公约数为零。
/// The result is nonnegative; the greatest common divisor of two zeros is zero.
pub fn gcd_bigint(x: &BigInt, y: &BigInt) -> BigInt {
    let mut a = x.abs();
    let mut b = y.abs();
    while !b.is_zero() {
        let remainder = &a % &b;
        a = b;
        b = remainder;
    }
    a
}

/// 计算两个 u64 数的最大公约数
/// Calculate GCD of two u64 numbers
///
/// # 参数 / Parameters
///
/// * `x` - 第一个非负整数 / First non-negative integer
/// * `y` - 第二个非负整数 / Second non-negative integer
///
/// # 返回值 / Returns
///
/// 最大公约数 / Greatest common divisor
pub fn gcd_u64(x: u64, y: u64) -> u64 {
    if x == 0 {
        return y;
    }
    if y == 0 {
        return x;
    }

    let mut a = x;
    let mut b = y;
    while b != 0 {
        let temp = b;
        b = a % b;
        a = temp;
    }
    a
}

/// 扩展欧几里得算法
/// Extended Euclidean Algorithm
///
/// 计算 gcd(a, b) 以及满足 ax + by = gcd(a, b) 的系数 x, y。
/// Calculates gcd(a, b) and coefficients x, y such that ax + by = gcd(a, b).
///
/// # 参数 / Parameters
///
/// * `a` - 第一个整数 / First integer
/// * `b` - 第二个整数 / Second integer
///
/// # 返回值 / Returns
///
/// (gcd, x, y) 元组，其中 ax + by = gcd
/// (gcd, x, y) tuple where ax + by = gcd
///
/// # 示例 / Example
///
/// ```
/// use ospf_rust_math::ordinary::extended_gcd;
///
/// let (g, x, y) = extended_gcd(12, 8);
/// assert_eq!(g, 4);
/// assert_eq!(12 * x + 8 * y, 4);
/// ```
pub fn extended_gcd(a: i64, b: i64) -> (i64, i64, i64) {
    if b == 0 {
        (a.abs(), if a >= 0 { 1 } else { -1 }, 0)
    } else {
        let (g, x, y) = extended_gcd(b, a % b);
        (g, y, x - (a / b) * y)
    }
}

/// 计算任意精度整数的 Bézout 系数。
/// Calculate Bézout coefficients for arbitrary-precision integers.
///
/// 返回值 `(g, x, y)` 满足 `a*x + b*y = g`。为兼容既有 Python 入口，
/// 当 `b` 为零时 `g` 保留 `a` 的符号；一般递归路径也保留该入口的符号行为。
/// The returned `(g, x, y)` satisfies `a*x + b*y = g`. For compatibility
/// with the existing Python entry, `g` retains the sign of `a` when `b` is
/// zero, and the general recursive path preserves that entry's sign behavior.
pub fn extended_gcd_bigint(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    if b.is_zero() {
        return (a.clone(), BigInt::from(1), BigInt::zero());
    }
    let (g, x, y) = extended_gcd_bigint(b, &(a % b));
    (g, y.clone(), x - (a / b) * y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gcd() {
        assert_eq!(gcd(0, 5), 5);
        assert_eq!(gcd(5, 0), 5);
        assert_eq!(gcd(12, 8), 4);
        assert_eq!(gcd(17, 13), 1);
        assert_eq!(gcd(100, 50), 50);
        assert_eq!(gcd(48, 18), 6);
    }

    #[test]
    fn test_gcd_mod() {
        assert_eq!(gcd_mod(0, 5), 5);
        assert_eq!(gcd_mod(5, 0), 5);
        assert_eq!(gcd_mod(12, 8), 4);
        assert_eq!(gcd_mod(17, 13), 1);
        assert_eq!(gcd_mod(100, 50), 50);
        assert_eq!(gcd_mod(48, 18), 6);
    }

    #[test]
    fn test_gcd_many() {
        assert_eq!(gcd_many(vec![12, 8, 4]), 4);
        assert_eq!(gcd_many(vec![17, 13, 11]), 1);
        assert_eq!(gcd_many(vec![100, 50, 25]), 25);
        assert_eq!(gcd_many(vec![]), 1);
        assert_eq!(gcd_many(vec![7]), 7);
    }

    #[test]
    fn test_gcd_i64() {
        assert_eq!(gcd_i64(-12, 8), 4);
        assert_eq!(gcd_i64(12, -8), 4);
        assert_eq!(gcd_i64(-12, -8), 4);
    }

    #[test]
    fn arbitrary_precision_gcd_preserves_sign_and_width() {
        let huge = BigInt::from(2_u8).pow(4096);
        assert_eq!(gcd_bigint(&huge, &-&huge), huge);
        assert_eq!(
            gcd_bigint(&(BigInt::from(12) * &huge), &(BigInt::from(8) * &huge)),
            BigInt::from(4) * huge
        );
        assert_eq!(gcd_bigint(&BigInt::zero(), &BigInt::zero()), BigInt::zero());
        assert_eq!(gcd_bigint(&BigInt::from(-12), &BigInt::from(8)), 4.into());
    }

    #[test]
    fn test_extended_gcd() {
        let (g, x, y) = extended_gcd(12, 8);
        assert_eq!(g, 4);
        assert_eq!(12 * x + 8 * y, 4);

        let (g, x, y) = extended_gcd(17, 13);
        assert_eq!(g, 1);
        assert_eq!(17 * x + 13 * y, 1);

        let (g, x, y) = extended_gcd(48, 18);
        assert_eq!(g, 6);
        assert_eq!(48 * x + 18 * y, 6);
    }

    #[test]
    fn arbitrary_precision_extended_gcd_preserves_existing_signed_behavior() {
        let cases = [
            (BigInt::from(0), BigInt::from(0)),
            (BigInt::from(-5), BigInt::from(0)),
            (BigInt::from(-5), BigInt::from(3)),
            (BigInt::from(5), BigInt::from(-3)),
            (BigInt::from(-12), BigInt::from(-8)),
            (
                (BigInt::from(1) << 2048_u32) + BigInt::from(3),
                -((BigInt::from(1) << 1024_u32) + BigInt::from(1)),
            ),
        ];
        for (a, b) in cases {
            let (g, x, y) = extended_gcd_bigint(&a, &b);
            assert_eq!(&a * &x + &b * &y, g);
        }
        assert_eq!(
            extended_gcd_bigint(&BigInt::from(-5), &BigInt::zero()),
            (BigInt::from(-5), BigInt::from(1), BigInt::zero())
        );
    }
}
