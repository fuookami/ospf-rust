//! Python 自动索引状态。
//! Python auto-index state.
//!
//! Rust 唯一持有并递增任意精度的自动索引；Python 只保留状态句柄和实例快照。
//! Rust alone owns and increments arbitrary-precision auto-indices; Python retains only the
//! state handle and per-instance snapshots.

use num_bigint::BigUint;
use parking_lot::Mutex;

/// 一个 Python 自动索引作用域。
/// One Python auto-index scope.
#[derive(Debug, Default)]
pub struct PythonAutoIndexState {
    next_index: Mutex<BigUint>,
}

impl PythonAutoIndexState {
    /// 创建从零开始的自动索引状态。
    /// Create an auto-index state beginning at zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// 返回当前索引并递增状态。
    /// Return the current index and increment the state.
    pub fn next_index(&self) -> BigUint {
        let mut next_index = self.next_index.lock();
        let current = next_index.clone();
        *next_index += 1_u8;
        current
    }
}

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;

    use super::PythonAutoIndexState;

    #[test]
    fn each_scope_generates_an_independent_arbitrary_precision_sequence() {
        let first = PythonAutoIndexState::new();
        let second = PythonAutoIndexState::new();

        assert_eq!(first.next_index(), BigUint::from(0_u8));
        assert_eq!(first.next_index(), BigUint::from(1_u8));
        assert_eq!(second.next_index(), BigUint::from(0_u8));
        assert_eq!(first.next_index(), BigUint::from(2_u8));
    }

    #[test]
    fn state_preserves_values_beyond_the_machine_word() {
        let state = PythonAutoIndexState::new();
        *state.next_index.lock() = BigUint::from(1_u8) << 200;

        assert_eq!(state.next_index(), BigUint::from(1_u8) << 200);
        assert_eq!(
            state.next_index(),
            (BigUint::from(1_u8) << 200) + BigUint::from(1_u8)
        );
    }
}
