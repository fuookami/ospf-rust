//! 可恢复资源失败的任意精度无符号整数。 / Arbitrary-precision unsigned integers with recoverable resource failures.
//!
//! 该类型只服务于无需稠密分配的宿主形状元数据。所有可能增长的分配都使用
//! `try_reserve`，不把普通 `num-bigint` 的不可恢复分配带入低内存路径。
//! This type serves host shape metadata that does not require dense allocation. Every
//! growth allocation uses `try_reserve`, so the infallible allocation behavior of
//! ordinary `num-bigint` never enters the low-memory path.

use std::cmp::Ordering;

/// 任意精度整数容量不足。 / Arbitrary-precision integer capacity is unavailable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FallibleBigUintCapacityError;

impl std::fmt::Display for FallibleBigUintCapacityError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("arbitrary-precision integer capacity is unavailable")
    }
}

impl std::error::Error for FallibleBigUintCapacityError {}

/// 小端 32 位 limb 组成的非负任意精度整数。 / Nonnegative arbitrary-precision integer stored as little-endian 32-bit limbs.
///
/// 空 limb 向量表示零，最高 limb 始终非零。公开方法不暴露 limb 表示，
/// 避免调用方依赖宿主字宽或绕过容量检查。
/// An empty limb vector represents zero and the highest limb is always nonzero.
/// Public methods hide the limb representation so callers cannot depend on the host
/// word size or bypass capacity checks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FallibleBigUint {
    limbs: Vec<u32>,
}

impl FallibleBigUint {
    /// 构造零。 / Construct zero.
    pub const fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    /// 尝试构造一。 / Try to construct one.
    pub fn try_one() -> Result<Self, FallibleBigUintCapacityError> {
        Self::try_from_u64(1)
    }

    /// 从小端字节构造并复制到 limb 存储。 / Copy little-endian bytes into limb storage.
    pub fn try_from_le_bytes(bytes: &[u8]) -> Result<Self, FallibleBigUintCapacityError> {
        let Some(last_nonzero) = bytes.iter().rposition(|byte| *byte != 0) else {
            return Ok(Self::zero());
        };
        let significant = last_nonzero
            .checked_add(1)
            .ok_or(FallibleBigUintCapacityError)?;
        let limb_count = significant
            .checked_add(3)
            .ok_or(FallibleBigUintCapacityError)?
            / 4;
        let mut limbs = Vec::new();
        limbs
            .try_reserve_exact(limb_count)
            .map_err(|_| FallibleBigUintCapacityError)?;
        let mut offset = 0usize;
        while offset < significant {
            let remaining = significant - offset;
            let width = remaining.min(4);
            let mut limb = 0u32;
            let mut byte_index = 0usize;
            while byte_index < width {
                limb |= u32::from(bytes[offset + byte_index]) << (byte_index * 8);
                byte_index += 1;
            }
            limbs.push(limb);
            offset += width;
        }
        Ok(Self { limbs })
    }

    /// 尝试从机器整数构造。 / Try to construct from a machine integer.
    pub fn try_from_u64(value: u64) -> Result<Self, FallibleBigUintCapacityError> {
        if value == 0 {
            return Ok(Self::zero());
        }
        let count = if value <= u64::from(u32::MAX) { 1 } else { 2 };
        let mut limbs = Vec::new();
        limbs
            .try_reserve_exact(count)
            .map_err(|_| FallibleBigUintCapacityError)?;
        limbs.push(value as u32);
        if value > u64::from(u32::MAX) {
            limbs.push((value >> 32) as u32);
        }
        Ok(Self { limbs })
    }

    /// 是否为零。 / Whether the value is zero.
    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// 是否为一。 / Whether the value is one.
    pub fn is_one(&self) -> bool {
        self.limbs.as_slice() == [1]
    }

    /// 尝试转换为宿主 `usize`；超过地址容量时返回 `None`。
    /// Try converting to host `usize`; return `None` when it exceeds address capacity.
    pub fn try_to_usize(&self) -> Option<usize> {
        let limb_count = usize::BITS.div_ceil(32) as usize;
        if self.limbs.len() > limb_count {
            return None;
        }
        let mut value = 0usize;
        for (index, limb) in self.limbs.iter().copied().enumerate() {
            let shift = (index * 32) as u32;
            value |= usize::try_from(limb).ok()?.checked_shl(shift)?;
        }
        Some(value)
    }

    /// 尝试复制，包含独立且可恢复的 limb 分配。 / Try to clone with independent, fallible limb allocation.
    pub fn try_clone(&self) -> Result<Self, FallibleBigUintCapacityError> {
        let mut limbs = Vec::new();
        limbs
            .try_reserve_exact(self.limbs.len())
            .map_err(|_| FallibleBigUintCapacityError)?;
        limbs.extend_from_slice(&self.limbs);
        Ok(Self { limbs })
    }

    /// 原地乘以另一个任意精度整数。 / Multiply in place by another arbitrary-precision integer.
    pub fn try_mul_assign(&mut self, right: &Self) -> Result<(), FallibleBigUintCapacityError> {
        if self.is_zero() || right.is_one() {
            return Ok(());
        }
        if right.is_zero() {
            self.limbs.clear();
            return Ok(());
        }
        if self.is_one() {
            *self = right.try_clone()?;
            return Ok(());
        }
        self.limbs = multiply(&self.limbs, &right.limbs)?;
        Ok(())
    }

    fn try_add_assign(&mut self, right: &Self) -> Result<(), FallibleBigUintCapacityError> {
        if right.is_zero() {
            return Ok(());
        }
        if self.is_zero() {
            *self = right.try_clone()?;
            return Ok(());
        }

        let output_len = self
            .limbs
            .len()
            .max(right.limbs.len())
            .checked_add(1)
            .ok_or(FallibleBigUintCapacityError)?;
        let mut output = Vec::new();
        output
            .try_reserve_exact(output_len)
            .map_err(|_| FallibleBigUintCapacityError)?;
        let mut carry = 0u64;
        for index in 0..self.limbs.len().max(right.limbs.len()) {
            let sum = u64::from(*self.limbs.get(index).unwrap_or(&0))
                + u64::from(*right.limbs.get(index).unwrap_or(&0))
                + carry;
            output.push(sum as u32);
            carry = sum >> 32;
        }
        if carry != 0 {
            output.push(carry as u32);
        }
        self.limbs = output;
        Ok(())
    }

    pub fn try_sub_assign(&mut self, right: &Self) -> Result<(), FallibleBigUintCapacityError> {
        if right.is_zero() {
            return Ok(());
        }
        if self.compare(right) != Ordering::Greater && self.compare(right) != Ordering::Equal {
            return Err(FallibleBigUintCapacityError);
        }

        let mut output = Vec::new();
        output
            .try_reserve_exact(self.limbs.len())
            .map_err(|_| FallibleBigUintCapacityError)?;
        let mut borrow = false;
        for index in 0..self.limbs.len() {
            let right_limb = *right.limbs.get(index).unwrap_or(&0);
            let (difference, first_borrow) = self.limbs[index].overflowing_sub(right_limb);
            let (difference, second_borrow) = difference.overflowing_sub(u32::from(borrow));
            output.push(difference);
            borrow = first_borrow || second_borrow;
        }
        debug_assert!(!borrow);
        trim(&mut output);
        self.limbs = output;
        Ok(())
    }

    fn compare(&self, right: &Self) -> Ordering {
        match self.limbs.len().cmp(&right.limbs.len()) {
            Ordering::Equal => self.limbs.iter().rev().cmp(right.limbs.iter().rev()),
            ordering => ordering,
        }
    }

    /// 转换为带显式符号的最小宽松小端二补码。 / Convert to permissive little-endian two's-complement bytes with an explicit sign.
    ///
    /// 正数总保留一个零符号字节，负数总保留一个 `0xff` 符号字节。调用方将这些
    /// 字节解释为有符号整数时不需要再次推导位宽。
    /// Positive values retain a zero sign byte and negative values retain a `0xff`
    /// sign byte. A caller interpreting these bytes as a signed integer need not
    /// rediscover the width.
    pub fn try_to_signed_le_bytes(
        &self,
        negative: bool,
    ) -> Result<Vec<u8>, FallibleBigUintCapacityError> {
        if self.is_zero() {
            let mut output = Vec::new();
            output
                .try_reserve_exact(1)
                .map_err(|_| FallibleBigUintCapacityError)?;
            output.push(0);
            return Ok(output);
        }

        let last = *self.limbs.last().ok_or(FallibleBigUintCapacityError)?;
        let last_bytes = last.to_le_bytes();
        let last_len = last_bytes
            .iter()
            .rposition(|byte| *byte != 0)
            .ok_or(FallibleBigUintCapacityError)?
            .checked_add(1)
            .ok_or(FallibleBigUintCapacityError)?;
        let magnitude_len = self
            .limbs
            .len()
            .checked_sub(1)
            .and_then(|limbs| limbs.checked_mul(4))
            .and_then(|bytes| bytes.checked_add(last_len))
            .ok_or(FallibleBigUintCapacityError)?;
        let output_len = magnitude_len
            .checked_add(1)
            .ok_or(FallibleBigUintCapacityError)?;
        let mut output = Vec::new();
        output
            .try_reserve_exact(output_len)
            .map_err(|_| FallibleBigUintCapacityError)?;
        for limb in &self.limbs[..self.limbs.len() - 1] {
            output.push(*limb as u8);
            output.push((*limb >> 8) as u8);
            output.push((*limb >> 16) as u8);
            output.push((*limb >> 24) as u8);
        }
        for byte in &last_bytes[..last_len] {
            output.push(*byte);
        }

        if negative {
            let mut carry = true;
            for byte in &mut output {
                let (inverted, overflow) = (!*byte).overflowing_add(u8::from(carry));
                *byte = inverted;
                carry = overflow;
            }
            if output.last().is_some_and(|byte| byte & 0x80 == 0) {
                output.push(0xff);
            }
        } else if output.last().is_some_and(|byte| byte & 0x80 != 0) {
            output.push(0);
        }
        Ok(output)
    }
}

/// 支持可恢复分配和带符号加乘的任意精度整数。
/// Arbitrary-precision integer with recoverable allocation and signed addition/multiplication.
///
/// 零永远使用非负符号；所有构造和运算都保持这一不变量。
/// Zero always has a nonnegative sign; every constructor and operation preserves this invariant.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FallibleBigInt {
    negative: bool,
    magnitude: FallibleBigUint,
}

impl FallibleBigInt {
    /// 构造零。 / Construct zero.
    pub const fn zero() -> Self {
        Self {
            negative: false,
            magnitude: FallibleBigUint::zero(),
        }
    }

    /// 尝试构造一。 / Try to construct one.
    pub fn try_one() -> Result<Self, FallibleBigUintCapacityError> {
        Self::try_from_u64(1)
    }

    /// 尝试从机器整数构造。 / Try to construct from a machine integer.
    pub fn try_from_u64(value: u64) -> Result<Self, FallibleBigUintCapacityError> {
        Ok(Self {
            negative: false,
            magnitude: FallibleBigUint::try_from_u64(value)?,
        })
    }

    /// 从符号和幅值构造，并规范化零。 / Construct from sign and magnitude, normalizing zero.
    pub fn from_sign_magnitude(negative: bool, magnitude: FallibleBigUint) -> Self {
        Self {
            negative: negative && !magnitude.is_zero(),
            magnitude,
        }
    }

    /// 是否为零。 / Whether the value is zero.
    pub fn is_zero(&self) -> bool {
        self.magnitude.is_zero()
    }

    /// 是否为负。 / Whether the value is negative.
    pub fn is_negative(&self) -> bool {
        self.negative
    }

    /// 是否为正。 / Whether the value is positive.
    pub fn is_positive(&self) -> bool {
        !self.negative && !self.is_zero()
    }

    /// 严格比较，不通过宿主窄整数截断。 / Compare strictly without narrowing through a host integer.
    pub fn is_less_than(&self, right: &Self) -> bool {
        match (self.negative, right.negative) {
            (true, false) => !self.is_zero() || !right.is_zero(),
            (false, true) => false,
            (false, false) => self.magnitude.compare(&right.magnitude).is_lt(),
            (true, true) => self.magnitude.compare(&right.magnitude).is_gt(),
        }
    }

    /// 尝试复制，包含独立且可恢复的 limb 分配。
    /// Try to clone with independent, fallible limb allocation.
    pub fn try_clone(&self) -> Result<Self, FallibleBigUintCapacityError> {
        Ok(Self {
            negative: self.negative,
            magnitude: self.magnitude.try_clone()?,
        })
    }

    /// 原地乘以另一个带符号任意精度整数。
    /// Multiply in place by another signed arbitrary-precision integer.
    pub fn try_mul_assign(&mut self, right: &Self) -> Result<(), FallibleBigUintCapacityError> {
        if self.is_zero() || right.magnitude.is_one() {
            if right.negative {
                self.negative = !self.negative && !self.is_zero();
            }
            return Ok(());
        }
        if right.is_zero() {
            *self = Self::zero();
            return Ok(());
        }
        if self.magnitude.is_one() {
            let negative = self.negative ^ right.negative;
            *self = right.try_clone()?;
            self.negative = negative && !self.is_zero();
            return Ok(());
        }
        self.magnitude.try_mul_assign(&right.magnitude)?;
        self.negative ^= right.negative;
        Ok(())
    }

    /// 原地加上另一个带符号任意精度整数。
    /// Add another signed arbitrary-precision integer in place.
    pub fn try_add_assign(&mut self, right: &Self) -> Result<(), FallibleBigUintCapacityError> {
        if right.is_zero() {
            return Ok(());
        }
        if self.is_zero() {
            *self = right.try_clone()?;
            return Ok(());
        }
        if self.negative == right.negative {
            self.magnitude.try_add_assign(&right.magnitude)?;
            return Ok(());
        }

        match self.magnitude.compare(&right.magnitude) {
            Ordering::Greater => {
                self.magnitude.try_sub_assign(&right.magnitude)?;
                if self.magnitude.is_zero() {
                    self.negative = false;
                }
            }
            Ordering::Equal => {
                *self = Self::zero();
            }
            Ordering::Less => {
                let mut magnitude = right.magnitude.try_clone()?;
                magnitude.try_sub_assign(&self.magnitude)?;
                *self = Self {
                    negative: right.negative && !magnitude.is_zero(),
                    magnitude,
                };
            }
        }
        Ok(())
    }

    /// 原地减去另一个带符号任意精度整数。
    /// Subtract another signed arbitrary-precision integer in place.
    pub fn try_sub_assign(&mut self, right: &Self) -> Result<(), FallibleBigUintCapacityError> {
        if right.is_zero() {
            return Ok(());
        }
        if self.is_zero() {
            let mut magnitude = right.magnitude.try_clone()?;
            *self = Self {
                negative: !right.negative && !magnitude.is_zero(),
                magnitude,
            };
            return Ok(());
        }
        if self.negative != right.negative {
            self.magnitude.try_add_assign(&right.magnitude)?;
            return Ok(());
        }

        match self.magnitude.compare(&right.magnitude) {
            Ordering::Greater => {
                self.magnitude.try_sub_assign(&right.magnitude)?;
                if self.magnitude.is_zero() {
                    self.negative = false;
                }
            }
            Ordering::Equal => {
                *self = Self::zero();
            }
            Ordering::Less => {
                let mut magnitude = right.magnitude.try_clone()?;
                magnitude.try_sub_assign(&self.magnitude)?;
                *self = Self {
                    negative: !self.negative && !magnitude.is_zero(),
                    magnitude,
                };
            }
        }
        Ok(())
    }

    /// 尝试转换为非负宿主 `usize`。 / Try converting to a nonnegative host `usize`.
    pub fn try_to_usize(&self) -> Option<usize> {
        (!self.negative)
            .then(|| self.magnitude.try_to_usize())
            .flatten()
    }

    /// 转换为带显式符号的最小宽松小端二补码。
    /// Convert to permissive little-endian two's-complement bytes with an explicit sign.
    pub fn try_to_signed_le_bytes(&self) -> Result<Vec<u8>, FallibleBigUintCapacityError> {
        self.magnitude.try_to_signed_le_bytes(self.negative)
    }
}

fn trim(limbs: &mut Vec<u32>) {
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
}

fn multiply(left: &[u32], right: &[u32]) -> Result<Vec<u32>, FallibleBigUintCapacityError> {
    if left.is_empty() || right.is_empty() {
        return Ok(Vec::new());
    }
    if right.len() == 1 {
        return multiply_limb(left, right[0]);
    }
    if left.len() == 1 {
        return multiply_limb(right, left[0]);
    }

    let output_len = left
        .len()
        .checked_add(right.len())
        .ok_or(FallibleBigUintCapacityError)?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(output_len)
        .map_err(|_| FallibleBigUintCapacityError)?;
    output.resize(output_len, 0);

    for (right_index, right_limb) in right.iter().copied().enumerate() {
        let mut carry = 0u64;
        for (left_index, left_limb) in left.iter().copied().enumerate() {
            let output_index = right_index + left_index;
            let product = u64::from(left_limb) * u64::from(right_limb)
                + u64::from(output[output_index])
                + carry;
            output[output_index] = product as u32;
            carry = product >> 32;
        }
        output[right_index + left.len()] = carry as u32;
    }
    trim(&mut output);
    Ok(output)
}

fn multiply_limb(value: &[u32], factor: u32) -> Result<Vec<u32>, FallibleBigUintCapacityError> {
    if factor == 0 || value.is_empty() {
        return Ok(Vec::new());
    }
    let output_len = value
        .len()
        .checked_add(1)
        .ok_or(FallibleBigUintCapacityError)?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(output_len)
        .map_err(|_| FallibleBigUintCapacityError)?;
    let mut carry = 0u64;
    for limb in value {
        let product = u64::from(*limb) * u64::from(factor) + carry;
        output.push(product as u32);
        carry = product >> 32;
    }
    if carry != 0 {
        output.push(carry as u32);
    }
    trim(&mut output);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use num_bigint::{BigInt, BigUint};

    use super::*;

    fn reference(value: &FallibleBigUint) -> BigUint {
        let bytes = value.try_to_signed_le_bytes(false).unwrap();
        BigUint::from_bytes_le(&bytes)
    }

    #[test]
    fn byte_round_trip_preserves_boundaries_and_wide_values() {
        let cases = [
            Vec::new(),
            vec![0],
            vec![1],
            vec![0xff],
            vec![0, 1],
            vec![0xff; 4],
            vec![0, 0, 0, 0, 1],
            (0..257).map(|index| index as u8).collect(),
        ];
        for bytes in cases {
            let value = FallibleBigUint::try_from_le_bytes(&bytes).unwrap();
            let expected = BigUint::from_bytes_le(&bytes);
            assert_eq!(reference(&value), expected);
            let negative = value.try_to_signed_le_bytes(true).unwrap();
            assert_eq!(
                BigInt::from_signed_bytes_le(&negative),
                -BigInt::from(expected)
            );
        }
    }

    #[test]
    fn signed_export_matches_two_complement_at_sign_boundaries() {
        let cases = [
            (vec![0x7f], false, vec![0x7f]),
            (vec![0x80], false, vec![0x80, 0x00]),
            (vec![0x7f], true, vec![0x81]),
            (vec![0x80], true, vec![0x80]),
            (vec![0xff, 0xff], true, vec![0x01, 0x00, 0xff]),
        ];
        for (magnitude, negative, expected) in cases {
            let value = FallibleBigUint::try_from_le_bytes(&magnitude).unwrap();
            assert_eq!(value.try_to_signed_le_bytes(negative).unwrap(), expected);
        }
    }

    #[test]
    fn multiplication_matches_num_bigint_across_widths() {
        let values = [
            BigUint::from(0u8),
            BigUint::from(1u8),
            BigUint::from(u32::MAX),
            BigUint::from(u64::MAX),
            (BigUint::from(1u8) << 64) - BigUint::from(1u8),
            (BigUint::from(1u8) << 127) + BigUint::from(17u8),
            (BigUint::from(1u8) << 521) + BigUint::from(12345u16),
        ];
        for left in &values {
            for right in &values {
                let mut actual = FallibleBigUint::try_from_le_bytes(&left.to_bytes_le()).unwrap();
                let right_magnitude =
                    FallibleBigUint::try_from_le_bytes(&right.to_bytes_le()).unwrap();
                actual.try_mul_assign(&right_magnitude).unwrap();
                assert_eq!(reference(&actual), left * right);
            }
        }
    }

    #[test]
    fn identity_and_zero_do_not_require_a_product_buffer() {
        let mut value = FallibleBigUint::try_from_u64(u64::MAX).unwrap();
        let before = value.clone();
        value
            .try_mul_assign(&FallibleBigUint::try_one().unwrap())
            .unwrap();
        assert_eq!(value, before);
        value.try_mul_assign(&FallibleBigUint::zero()).unwrap();
        assert!(value.is_zero());
        assert_eq!(value.try_to_signed_le_bytes(true).unwrap(), [0]);
    }

    #[test]
    fn host_conversion_and_signed_comparison_preserve_boundaries() {
        let cases = [
            (0u64, 0usize),
            (1, 1),
            (u32::MAX as u64, u32::MAX as usize),
            (usize::MAX as u64, usize::MAX),
        ];
        for (input, expected) in cases {
            let value = FallibleBigUint::try_from_u64(input).unwrap();
            assert_eq!(value.try_to_usize(), Some(expected));
        }
        let overflow = (BigUint::from(1u8) << (usize::BITS as usize)) + BigUint::from(1u8);
        let overflow = FallibleBigUint::try_from_le_bytes(&overflow.to_bytes_le()).unwrap();
        assert_eq!(overflow.try_to_usize(), None);

        let values = [
            BigInt::from(-100),
            BigInt::from(-1),
            BigInt::from(0),
            BigInt::from(1),
            BigInt::from(100),
            (BigInt::from(1u8) << 200usize) + BigInt::from(1),
        ];
        let fallible: Vec<_> = values
            .iter()
            .map(|value| {
                let negative = value.sign() == num_bigint::Sign::Minus;
                FallibleBigInt::from_sign_magnitude(
                    negative,
                    FallibleBigUint::try_from_le_bytes(&value.magnitude().to_bytes_le()).unwrap(),
                )
            })
            .collect();
        for (left_index, left) in values.iter().enumerate() {
            for (right_index, right) in values.iter().enumerate() {
                assert_eq!(
                    fallible[left_index].is_less_than(&fallible[right_index]),
                    left < right
                );
            }
        }
    }

    #[test]
    fn signed_subtraction_matches_num_bigint() {
        let values = [
            BigInt::from(-100),
            BigInt::from(-1),
            BigInt::from(0),
            BigInt::from(1),
            BigInt::from(100),
            (BigInt::from(1u8) << 200usize) + BigInt::from(1),
        ];
        for left in &values {
            for right in &values {
                let negative = left.sign() == num_bigint::Sign::Minus;
                let mut actual = FallibleBigInt::from_sign_magnitude(
                    negative,
                    FallibleBigUint::try_from_le_bytes(&left.magnitude().to_bytes_le()).unwrap(),
                );
                let right_negative = right.sign() == num_bigint::Sign::Minus;
                let right_value = FallibleBigInt::from_sign_magnitude(
                    right_negative,
                    FallibleBigUint::try_from_le_bytes(&right.magnitude().to_bytes_le()).unwrap(),
                );
                actual.try_sub_assign(&right_value).unwrap();
                assert_eq!(
                    BigInt::from_signed_bytes_le(&actual.try_to_signed_le_bytes().unwrap()),
                    left - right
                );
            }
        }
    }

    #[test]
    fn signed_addition_and_multiplication_match_num_bigint() {
        let values = [
            BigInt::from(0),
            BigInt::from(1),
            BigInt::from(-1),
            BigInt::from(u64::MAX),
            -BigInt::from(u64::MAX),
            (BigInt::from(1) << 521) + BigInt::from(17),
            -((BigInt::from(1u8) << 521usize) + BigInt::from(17u8)),
        ];
        for left in &values {
            let left_negative = left.sign() == num_bigint::Sign::Minus;
            let left_magnitude =
                FallibleBigUint::try_from_le_bytes(&left.magnitude().to_bytes_le()).unwrap();
            for right in &values {
                let right_negative = right.sign() == num_bigint::Sign::Minus;
                let right_magnitude =
                    FallibleBigUint::try_from_le_bytes(&right.magnitude().to_bytes_le()).unwrap();
                let right_value =
                    FallibleBigInt::from_sign_magnitude(right_negative, right_magnitude);

                let mut sum =
                    FallibleBigInt::from_sign_magnitude(left_negative, left_magnitude.clone());
                sum.try_add_assign(&right_value).unwrap();
                assert_eq!(
                    BigInt::from_signed_bytes_le(&sum.try_to_signed_le_bytes().unwrap()),
                    left + right
                );

                let mut product =
                    FallibleBigInt::from_sign_magnitude(left_negative, left_magnitude.clone());
                product.try_mul_assign(&right_value).unwrap();
                assert_eq!(
                    BigInt::from_signed_bytes_le(&product.try_to_signed_le_bytes().unwrap()),
                    left * right
                );
            }
        }
    }
}
