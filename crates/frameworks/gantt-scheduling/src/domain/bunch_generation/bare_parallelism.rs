//! 束生成并行策略裸值内核 / Bare-value kernel for bunch-generation parallelism.
//!
//! Python 公开数据类保留配置和工作分块快照；分块、工作线程分配、
//! 推荐并发度和分块合并由 Rust 决定。
//! Python public dataclasses retain configuration and work-chunk snapshots;
//! Rust decides chunking, worker assignment, worker recommendation and merging.

use std::fmt::{Display, Formatter};

use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};

/// 束生成并行配置快照 / Bunch-generation parallelism configuration snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BareBunchParallelismConfig {
    pub max_workers: BigInt,
    pub chunk_size: BigInt,
    pub enabled: bool,
}

impl Default for BareBunchParallelismConfig {
    fn default() -> Self {
        Self {
            max_workers: BigInt::from(4),
            chunk_size: BigInt::from(100),
            enabled: true,
        }
    }
}

/// 束生成工作分块快照 / Bunch-generation work-chunk snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BareBunchWorkChunk {
    pub chunk_index: usize,
    pub item_keys: Vec<String>,
    pub worker_id: BigInt,
}

/// 并行策略失败 / Parallelism-policy failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BareBunchParallelismError {
    /// 分块路径收到零批次大小 / The split path received a zero chunk size.
    SplitChunkSizeZero,
    /// 分块路径尝试对零个工作线程取模 / The split path divided by zero workers.
    SplitMaxWorkersZero,
    /// 并发度推荐路径除以零批次大小 / The recommendation path divided by zero.
    CountChunkSizeZero,
}

impl Display for BareBunchParallelismError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::SplitChunkSizeZero => "range() arg 3 must not be zero",
            Self::SplitMaxWorkersZero => "integer modulo by zero",
            Self::CountChunkSizeZero => "integer division or modulo by zero",
        })
    }
}

impl std::error::Error for BareBunchParallelismError {}

/// 束生成并行策略 / Bunch-generation parallelism policy.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BareBunchGenerationParallelism {
    pub config: BareBunchParallelismConfig,
}

impl BareBunchGenerationParallelism {
    /// 创建并行策略 / Create a parallelism policy.
    pub fn new(config: BareBunchParallelismConfig) -> Self {
        Self { config }
    }

    /// 将物料项分割为工作分块 / Split item keys into work chunks.
    pub fn split_work(
        &self,
        item_keys: &[String],
    ) -> Result<Vec<BareBunchWorkChunk>, BareBunchParallelismError> {
        if !self.config.enabled {
            return Ok(vec![BareBunchWorkChunk {
                chunk_index: 0,
                item_keys: item_keys.to_vec(),
                worker_id: BigInt::ZERO,
            }]);
        }
        if self.config.chunk_size.is_zero() {
            return Err(BareBunchParallelismError::SplitChunkSizeZero);
        }
        if self.config.chunk_size.is_negative() {
            return Ok(Vec::new());
        }
        if self.config.max_workers.is_zero() && !item_keys.is_empty() {
            return Err(BareBunchParallelismError::SplitMaxWorkersZero);
        }

        let chunk_size = self.config.chunk_size.to_usize().unwrap_or(usize::MAX);
        let mut chunks = Vec::new();
        let mut start = 0;
        while start < item_keys.len() {
            let end = start.saturating_add(chunk_size).min(item_keys.len());
            let cycle = BigInt::from(start) / &self.config.chunk_size;
            chunks.push(BareBunchWorkChunk {
                chunk_index: chunks.len(),
                item_keys: item_keys[start..end].to_vec(),
                worker_id: python_remainder(&cycle, &self.config.max_workers),
            });
            start = end;
        }
        Ok(chunks)
    }

    /// 推荐工作线程数 / Recommend a worker count.
    pub fn recommended_worker_count(
        &self,
        total_items: &BigInt,
    ) -> Result<BigInt, BareBunchParallelismError> {
        if !self.config.enabled || !total_items.is_positive() {
            return Ok(BigInt::from(1));
        }
        if self.config.chunk_size.is_zero() {
            return Err(BareBunchParallelismError::CountChunkSizeZero);
        }

        let ideal =
            python_floor_division(total_items, &self.config.chunk_size).max(BigInt::from(1));
        Ok(ideal.min(self.config.max_workers.clone()))
    }

    /// 判断是否应并行执行 / Whether parallel execution is warranted.
    pub fn should_parallelize(&self, total_items: &BigInt) -> bool {
        self.config.enabled && total_items > &self.config.chunk_size
    }

    /// 合并所有分块的物料键 / Merge item keys from all chunks.
    pub fn merge_chunk_keys(chunks: &[BareBunchWorkChunk]) -> Vec<String> {
        chunks
            .iter()
            .flat_map(|chunk| chunk.item_keys.iter().cloned())
            .collect()
    }
}

fn python_floor_division(left: &BigInt, right: &BigInt) -> BigInt {
    let quotient = left / right;
    let remainder = left % right;
    if !remainder.is_zero() && remainder.is_negative() != right.is_negative() {
        quotient - 1
    } else {
        quotient
    }
}

fn python_remainder(left: &BigInt, right: &BigInt) -> BigInt {
    let remainder = left % right;
    if !remainder.is_zero() && remainder.is_negative() != right.is_negative() {
        remainder + right
    } else {
        remainder
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn policy(max_workers: i64, chunk_size: i64, enabled: bool) -> BareBunchGenerationParallelism {
        BareBunchGenerationParallelism::new(BareBunchParallelismConfig {
            max_workers: BigInt::from(max_workers),
            chunk_size: BigInt::from(chunk_size),
            enabled,
        })
    }

    #[test]
    fn split_preserves_order_boundaries_and_worker_cycling() {
        let parallelism = policy(2, 3, true);
        let chunks = parallelism
            .split_work(&keys(&["0", "1", "2", "3", "4", "5", "6"]))
            .expect("split succeeds");

        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].item_keys, keys(&["0", "1", "2"]));
        assert_eq!(chunks[1].item_keys, keys(&["3", "4", "5"]));
        assert_eq!(chunks[2].item_keys, keys(&["6"]));
        assert_eq!(chunks[0].worker_id, BigInt::from(0));
        assert_eq!(chunks[1].worker_id, BigInt::from(1));
        assert_eq!(chunks[2].worker_id, BigInt::from(0));
    }

    #[test]
    fn disabled_and_empty_inputs_preserve_legacy_chunk_shapes() {
        let disabled = policy(4, 2, false);
        let chunks = disabled
            .split_work(&keys(&["a", "b"]))
            .expect("disabled split");
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].item_keys, keys(&["a", "b"]));

        let enabled = policy(4, 2, true);
        assert!(enabled.split_work(&[]).expect("empty split").is_empty());
    }

    #[test]
    fn recommendation_and_threshold_match_python_integer_behavior() {
        let parallelism = policy(4, 100, true);
        assert_eq!(
            parallelism
                .recommended_worker_count(&BigInt::from(250))
                .expect("recommendation"),
            BigInt::from(2)
        );
        assert!(parallelism.should_parallelize(&BigInt::from(200)));
        assert!(!parallelism.should_parallelize(&BigInt::from(100)));

        let negative_chunk = policy(4, -100, true);
        assert_eq!(
            negative_chunk
                .recommended_worker_count(&BigInt::from(101))
                .expect("negative chunk size is valid"),
            BigInt::from(1)
        );
        assert!(
            negative_chunk
                .split_work(&keys(&["a"]))
                .expect("negative chunk size yields no chunks")
                .is_empty()
        );
    }

    #[test]
    fn large_values_remain_arbitrary_precision() {
        let parallelism = BareBunchGenerationParallelism::new(BareBunchParallelismConfig {
            max_workers: BigInt::from(4),
            chunk_size: BigInt::from(100),
            enabled: true,
        });
        let total = BigInt::from(1) << 256;
        assert_eq!(
            parallelism
                .recommended_worker_count(&total)
                .expect("large recommendation"),
            BigInt::from(4)
        );

        let huge_chunk = BareBunchGenerationParallelism::new(BareBunchParallelismConfig {
            max_workers: BigInt::from(4),
            chunk_size: BigInt::from(1) << 256,
            enabled: true,
        });
        let chunks = huge_chunk
            .split_work(&keys(&["a", "b"]))
            .expect("huge chunk size still yields one chunk");
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].item_keys, keys(&["a", "b"]));
    }

    #[test]
    fn zero_divisors_preserve_the_original_operation_error_boundary() {
        assert_eq!(
            policy(4, 0, true).split_work(&keys(&["a"])),
            Err(BareBunchParallelismError::SplitChunkSizeZero)
        );
        assert_eq!(
            policy(0, 2, true).split_work(&keys(&["a"])),
            Err(BareBunchParallelismError::SplitMaxWorkersZero)
        );
        assert_eq!(
            policy(4, 0, true).recommended_worker_count(&BigInt::from(1)),
            Err(BareBunchParallelismError::CountChunkSizeZero)
        );
    }

    #[test]
    fn merge_preserves_input_order() {
        let chunks = vec![
            BareBunchWorkChunk {
                chunk_index: 0,
                item_keys: keys(&["a", "b"]),
                worker_id: BigInt::from(0),
            },
            BareBunchWorkChunk {
                chunk_index: 1,
                item_keys: keys(&["c"]),
                worker_id: BigInt::from(1),
            },
        ];
        assert_eq!(
            BareBunchGenerationParallelism::merge_chunk_keys(&chunks),
            keys(&["a", "b", "c"])
        );
    }
}
