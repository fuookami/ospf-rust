//! 符号索引计数器 / Symbol index counter
//!
//! 计数器保存任意精度下一索引；宿主适配层决定何时在符号工厂成功返回后推进。
//! The counter stores the arbitrary-precision next index; the host adapter decides when
//! to advance it after a symbol factory returns successfully.

use num_bigint::BigInt;
use num_traits::Zero;

/// 任意精度符号索引计数器 / Arbitrary-precision symbol index counter
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolIndexCounter {
    next: BigInt,
}

impl Default for SymbolIndexCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolIndexCounter {
    /// 从零创建计数器 / Create a counter starting at zero
    pub fn new() -> Self {
        Self {
            next: BigInt::zero(),
        }
    }

    /// 读取下一符号索引 / Read the next symbol index
    pub fn current(&self) -> &BigInt {
        &self.next
    }

    /// 推进到下一索引 / Advance to the next index
    pub fn advance(&mut self) {
        self.next += BigInt::from(1);
    }

    /// 将下一索引恢复为零 / Restore the next index to zero
    pub fn reset(&mut self) {
        self.next = BigInt::zero();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_starts_at_zero_and_advances_without_overflow() {
        let mut counter = SymbolIndexCounter::default();
        assert_eq!(counter.current(), &BigInt::zero());

        counter.advance();
        assert_eq!(counter.current(), &BigInt::from(1));

        counter.next = BigInt::from(1) << 300usize;
        counter.advance();
        assert_eq!(
            counter.current(),
            &((BigInt::from(1) << 300usize) + BigInt::from(1))
        );
    }

    #[test]
    fn reset_restores_zero() {
        let mut counter = SymbolIndexCounter::default();
        counter.advance();
        counter.reset();
        assert_eq!(counter.current(), &BigInt::zero());
    }
}
