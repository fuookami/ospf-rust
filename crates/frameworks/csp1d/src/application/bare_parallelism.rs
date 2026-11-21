//! CSP1D 生成并行策略裸值内核 / Bare-value CSP1D generation-parallelism policy.
//!
//! Python 公开数据类保留配置快照；并行判断、执行模式选择和物料分块边界由
//! Rust 决定。
//! Python public dataclasses retain configuration snapshots; Rust decides
//! parallel checks, execution mode and item chunk boundaries.

use num_bigint::BigInt;
use num_traits::{One, ToPrimitive};

/// CSP1D 生成并行配置快照 / CSP1D generation-parallelism configuration snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BareGenerationParallelismConfig {
    pub max_workers: BigInt,
    pub use_process_pool: bool,
    pub chunk_size: BigInt,
}

impl Default for BareGenerationParallelismConfig {
    fn default() -> Self {
        Self {
            max_workers: BigInt::from(4),
            use_process_pool: false,
            chunk_size: BigInt::one(),
        }
    }
}

/// CSP1D 生成并行策略 / CSP1D generation-parallelism policy.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BareGenerationParallelism {
    pub config: BareGenerationParallelismConfig,
}

impl BareGenerationParallelism {
    /// 创建并行策略 / Create a parallelism policy.
    pub fn new(config: BareGenerationParallelismConfig) -> Self {
        Self { config }
    }

    /// 判断配置是否启用并行 / Whether the configuration enables parallelism.
    pub fn is_parallel(&self) -> bool {
        self.config.max_workers > BigInt::one()
    }

    /// 判断当前调用是否应进入进程池 / Whether the current call should use the process pool.
    pub fn should_use_process_pool(&self, item_count: usize) -> bool {
        self.is_parallel() && item_count > 1
    }

    /// 计算连续半开区间分块 / Calculate contiguous half-open chunk ranges.
    ///
    /// `chunk_size <= 1` 保留 Python 旧实现的单元素分块；正整数使用连续切片，
    /// 超过平台索引范围时自然退化为单个分块。
    /// `chunk_size <= 1` preserves the legacy Python singleton chunks; positive
    /// values produce contiguous slices and values beyond platform indices
    /// naturally collapse to one chunk.
    pub fn chunk_ranges(&self, item_count: usize) -> Vec<(usize, usize)> {
        if item_count == 0 {
            return Vec::new();
        }
        if self.config.chunk_size <= BigInt::one() {
            return (0..item_count).map(|index| (index, index + 1)).collect();
        }

        let chunk_size = self
            .config
            .chunk_size
            .to_usize()
            .unwrap_or(usize::MAX)
            .max(2);
        let mut ranges = Vec::new();
        let mut start = 0;
        while start < item_count {
            let end = start.saturating_add(chunk_size).min(item_count);
            ranges.push((start, end));
            start = end;
        }
        ranges
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(max_workers: i64, chunk_size: i64) -> BareGenerationParallelism {
        BareGenerationParallelism::new(BareGenerationParallelismConfig {
            max_workers: BigInt::from(max_workers),
            use_process_pool: false,
            chunk_size: BigInt::from(chunk_size),
        })
    }

    #[test]
    fn parallel_check_preserves_strict_two_worker_threshold() {
        assert!(!policy(-2, 1).is_parallel());
        assert!(!policy(0, 1).is_parallel());
        assert!(!policy(1, 1).is_parallel());
        assert!(policy(2, 1).is_parallel());
        assert!(
            BareGenerationParallelism::new(BareGenerationParallelismConfig {
                max_workers: BigInt::from(1) << 256,
                use_process_pool: false,
                chunk_size: BigInt::one(),
            })
            .is_parallel()
        );
    }

    #[test]
    fn process_pool_decision_preserves_legacy_short_circuit() {
        assert!(!policy(1, 1).should_use_process_pool(3));
        assert!(!policy(0, 1).should_use_process_pool(3));
        assert!(!policy(2, 1).should_use_process_pool(0));
        assert!(!policy(2, 1).should_use_process_pool(1));
        assert!(policy(2, 1).should_use_process_pool(2));
    }

    #[test]
    fn chunk_ranges_preserve_singletons_for_zero_and_nonpositive_sizes() {
        assert!(policy(4, 0).chunk_ranges(0).is_empty());
        assert_eq!(policy(4, 0).chunk_ranges(3), vec![(0, 1), (1, 2), (2, 3)]);
        assert_eq!(policy(4, -2).chunk_ranges(3), vec![(0, 1), (1, 2), (2, 3)]);
        assert_eq!(policy(4, 1).chunk_ranges(3), vec![(0, 1), (1, 2), (2, 3)]);
    }

    #[test]
    fn chunk_ranges_preserve_contiguous_positive_batches() {
        assert_eq!(policy(4, 2).chunk_ranges(5), vec![(0, 2), (2, 4), (4, 5)]);
        assert!(policy(4, 2).chunk_ranges(0).is_empty());
    }

    #[test]
    fn chunk_size_beyond_platform_indices_remains_one_chunk() {
        let parallelism = BareGenerationParallelism::new(BareGenerationParallelismConfig {
            max_workers: BigInt::from(4),
            use_process_pool: false,
            chunk_size: BigInt::from(1) << 256,
        });
        assert_eq!(parallelism.chunk_ranges(5), vec![(0, 5)]);
    }
}
