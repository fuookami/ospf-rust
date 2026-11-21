//! 整数范围构造。
//! Integer range construction.

use num_bigint::BigInt;
use std::ops::Range;

/// 构造从 `start`（含）到 `end`（不含）的整数范围。
/// Construct an integer range from `start` (inclusive) to `end` (exclusive).
pub fn range_to(start: BigInt, end: BigInt) -> Range<BigInt> {
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_traits::One;

    #[test]
    fn range_to_preserves_forward_empty_and_reversed_endpoints() {
        assert_eq!(
            range_to(BigInt::from(-2), BigInt::from(3)),
            BigInt::from(-2)..BigInt::from(3)
        );
        assert_eq!(
            range_to(BigInt::from(4), BigInt::from(4)),
            BigInt::from(4)..BigInt::from(4)
        );
        assert_eq!(
            range_to(BigInt::from(9), BigInt::from(-1)),
            BigInt::from(9)..BigInt::from(-1)
        );
    }

    #[test]
    fn range_to_preserves_arbitrary_precision_endpoints() {
        let start = BigInt::one() << 4096usize;
        let end = &start + BigInt::from(5);
        let range = range_to(start.clone(), end.clone());

        assert_eq!(range.start, start);
        assert_eq!(range.end, end);
    }
}
