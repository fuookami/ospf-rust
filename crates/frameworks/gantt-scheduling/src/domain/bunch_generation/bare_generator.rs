//! Gantt 束编组生成器的裸值策略 /
//! Bare-value policy for the Gantt bunch generator.
//!
//! Python 公开数据类保留批量键、上下文和结果快照；Rust 决定贪心与均衡
//! 分组边界、束编组顺序和键格式。
//! Python public dataclasses retain item keys, context and result snapshots;
//! Rust decides greedy and balanced boundaries, bunch order and key formatting.

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive};

/// 单个生成束编组的裸值描述 / Bare description of one generated bunch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BareGeneratedBunch {
    /// 束编组键 / Bunch key.
    pub bunch_key: String,
    /// 输入条目的半开区间起点 / Inclusive start into the input items.
    pub item_start: usize,
    /// 输入条目的半开区间终点 / Exclusive end into the input items.
    pub item_end: usize,
}

/// Gantt 束编组生成器 / Gantt bunch generator.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BareBunchGenerator {
    /// 束编组键前缀 / Bunch-key prefix.
    pub bunch_prefix: String,
}

impl BareBunchGenerator {
    /// 创建束编组生成器 / Create a bunch generator.
    pub fn new(bunch_prefix: impl Into<String>) -> Self {
        Self {
            bunch_prefix: bunch_prefix.into(),
        }
    }

    /// 按最大批次连续生成束编组 / Generate consecutive bunches up to a maximum size.
    pub fn generate_greedy(
        &self,
        item_count: usize,
        max_bunch_size: &BigInt,
    ) -> Vec<BareGeneratedBunch> {
        if item_count == 0 {
            return Vec::new();
        }

        let batch_size = if max_bunch_size <= &BigInt::one() {
            1
        } else {
            max_bunch_size.to_usize().unwrap_or(item_count).max(1)
        };
        let mut bunches = Vec::new();
        let mut start = 0;
        while start < item_count {
            let end = start.saturating_add(batch_size).min(item_count);
            bunches.push(BareGeneratedBunch {
                bunch_key: self.bunch_key(&BigInt::from(bunches.len())),
                item_start: start,
                item_end: end,
            });
            if end == start {
                break;
            }
            start = end;
        }
        bunches
    }

    /// 按目标数量均衡生成束编组 / Generate balanced bunches for a target count.
    pub fn generate_balanced(
        &self,
        item_count: usize,
        target_count: &BigInt,
    ) -> Vec<BareGeneratedBunch> {
        if item_count == 0 || !target_count.is_positive() {
            return Vec::new();
        }

        let item_count_big = BigInt::from(item_count);
        let target_count = target_count.min(&item_count_big);
        let target_usize = target_count
            .to_usize()
            .expect("target count was capped by item_count");
        let chunk_size = (item_count / target_usize).max(1);

        let mut bunches = Vec::new();
        for index in 0..target_usize {
            let start = index.saturating_mul(chunk_size);
            if start >= item_count {
                break;
            }
            let end = if index + 1 < target_usize {
                start.saturating_add(chunk_size).min(item_count)
            } else {
                item_count
            };
            if start < end {
                bunches.push(BareGeneratedBunch {
                    bunch_key: self.bunch_key(&BigInt::from(index)),
                    item_start: start,
                    item_end: end,
                });
            }
        }
        bunches
    }

    /// 按 Python 字符串格式生成束编组键 /
    /// Format a bunch key using the Python-compatible string representation.
    pub fn bunch_key(&self, index: &BigInt) -> String {
        format!("{}_{index}", self.bunch_prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greedy_preserves_input_order_and_partial_last_bunch() {
        let generator = BareBunchGenerator::new("gen");
        let bunches = generator.generate_greedy(5, &BigInt::from(2));

        assert_eq!(
            bunches
                .iter()
                .map(|bunch| (bunch.bunch_key.as_str(), bunch.item_start, bunch.item_end))
                .collect::<Vec<_>>(),
            vec![("gen_0", 0, 2), ("gen_1", 2, 4), ("gen_2", 4, 5)]
        );
    }

    #[test]
    fn greedy_nonpositive_and_oversized_limits_match_legacy_cycles() {
        let generator = BareBunchGenerator::new("g");
        assert_eq!(
            generator
                .generate_greedy(3, &BigInt::from(0))
                .into_iter()
                .map(|bunch| (bunch.item_start, bunch.item_end))
                .collect::<Vec<_>>(),
            vec![(0, 1), (1, 2), (2, 3)]
        );
        let huge = BigInt::from(1) << 256;
        assert_eq!(
            generator
                .generate_greedy(3, &huge)
                .into_iter()
                .map(|bunch| (bunch.item_start, bunch.item_end))
                .collect::<Vec<_>>(),
            vec![(0, 3)]
        );
    }

    #[test]
    fn balanced_preserves_floor_size_and_remainder_on_last_bunch() {
        let generator = BareBunchGenerator::new("gen");
        let bunches = generator.generate_balanced(5, &BigInt::from(2));

        assert_eq!(bunches.len(), 2);
        assert_eq!((bunches[0].item_start, bunches[0].item_end), (0, 2));
        assert_eq!((bunches[1].item_start, bunches[1].item_end), (2, 5));
        assert_eq!(bunches[1].bunch_key, "gen_1");
    }

    #[test]
    fn balanced_target_above_item_count_emits_only_nonempty_bunches() {
        let generator = BareBunchGenerator::new("gen");
        let bunches = generator.generate_balanced(3, &(BigInt::from(1) << 256));

        assert_eq!(
            bunches
                .iter()
                .map(|bunch| (bunch.item_start, bunch.item_end))
                .collect::<Vec<_>>(),
            vec![(0, 1), (1, 2), (2, 3)]
        );
    }

    #[test]
    fn empty_and_nonpositive_inputs_complete_without_bunches() {
        let generator = BareBunchGenerator::new("gen");
        assert!(generator.generate_greedy(0, &BigInt::from(2)).is_empty());
        assert!(generator.generate_balanced(3, &BigInt::ZERO).is_empty());
        assert!(generator.generate_balanced(3, &BigInt::from(-1)).is_empty());
    }

    #[test]
    fn key_formatting_keeps_unicode_and_arbitrary_precision_indices() {
        let generator = BareBunchGenerator::new("束");
        let huge = BigInt::from(1) << 256;
        assert_eq!(generator.bunch_key(&huge), format!("束_{huge}"));
    }
}
