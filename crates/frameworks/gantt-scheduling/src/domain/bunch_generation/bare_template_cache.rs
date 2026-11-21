//! Gantt 束编组模板缓存的裸值策略 /
//! Bare-value policy for the Gantt bunch-template cache.
//!
//! Python 保留不可变缓存条目和被缓存的束对象；Rust 决定首匹配、追加淘汰、
//! 重复命中更新、键排序及统计。
//! Python retains immutable cache entries and cached bunch objects; Rust decides
//! first-match lookup, append eviction, duplicate-hit updates, key sorting and
//! statistics.

use std::fmt::{Display, Formatter};

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

/// 模板缓存条目快照 / Template-cache entry snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BareBunchTemplateCacheEntry {
    /// 缓存键 / Cache key.
    pub cache_key: String,
    /// 命中次数 / Hit count.
    pub hit_count: BigInt,
}

/// 缓存统计 / Cache statistics.
#[derive(Clone, Debug, PartialEq)]
pub struct BareBunchTemplateCacheStats {
    /// 条目数量 / Entry count.
    pub total_entries: usize,
    /// 总命中次数 / Total hit count.
    pub total_hits: BigInt,
    /// Python 兼容命中率 / Python-compatible hit rate.
    pub hit_rate: f64,
}

/// 模板缓存统计失败 / Template-cache statistics failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BareBunchTemplateCacheError {
    /// 真正除法结果超出浮点域 / True division exceeds the floating-point domain.
    HitRateOverflow,
}

impl Display for BareBunchTemplateCacheError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("integer division result too large for a float")
    }
}

impl std::error::Error for BareBunchTemplateCacheError {}

/// Gantt 束编组模板缓存策略 / Gantt bunch-template-cache policy.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BareBunchTemplateCache;

impl BareBunchTemplateCache {
    /// 查询首个匹配条目 / Find the first matching entry.
    pub fn lookup(entries: &[BareBunchTemplateCacheEntry], cache_key: &str) -> Option<usize> {
        entries
            .iter()
            .position(|entry| entry.cache_key == cache_key)
    }

    /// 判断缓存是否包含键 / Whether the cache contains a key.
    pub fn contains(entries: &[BareBunchTemplateCacheEntry], cache_key: &str) -> bool {
        Self::lookup(entries, cache_key).is_some()
    }

    /// 返回追加新条目后的来源顺序 / Return source order after appending a new entry.
    ///
    /// `true` 表示原缓存位置，`false` 表示新条目。该结果保留 Python
    /// `entries + (new,)` 后按 `max_size` 执行切片时的特殊零值和负值行为。
    /// `true` denotes an original-cache position and `false` denotes the new
    /// entry. The result preserves Python slicing after `entries + (new,)`,
    /// including the special zero and negative `max_size` behavior.
    pub fn put_order(existing_count: usize, max_size: &BigInt) -> Vec<(bool, usize)> {
        let source_count = existing_count.saturating_add(1);
        let source_count_big = BigInt::from(source_count);
        let start = if source_count_big > *max_size {
            if max_size.is_negative() {
                -max_size
            } else if max_size.is_zero() {
                BigInt::ZERO
            } else {
                &source_count_big - max_size
            }
        } else {
            BigInt::ZERO
        };
        let start = start.to_usize().unwrap_or(usize::MAX).min(source_count);

        (0..source_count)
            .filter(|source_index| *source_index >= start)
            .map(|source_index| {
                if source_index < existing_count {
                    (true, source_index)
                } else {
                    (false, 0)
                }
            })
            .collect()
    }

    /// 计算所有条目的新命中次数 / Calculate the updated hit count for every entry.
    pub fn record_hit_counts(
        entries: &[BareBunchTemplateCacheEntry],
        cache_key: &str,
    ) -> Vec<BigInt> {
        entries
            .iter()
            .map(|entry| {
                if entry.cache_key == cache_key {
                    &entry.hit_count + 1
                } else {
                    entry.hit_count.clone()
                }
            })
            .collect()
    }

    /// 计算缓存统计 / Calculate cache statistics.
    pub fn stats(
        entries: &[BareBunchTemplateCacheEntry],
    ) -> Result<BareBunchTemplateCacheStats, BareBunchTemplateCacheError> {
        let total_hits = entries
            .iter()
            .map(|entry| &entry.hit_count)
            .fold(BigInt::ZERO, |total, hit_count| total + hit_count);
        let denominator = BigInt::from(entries.len().max(1));
        let hit_rate = BigRational::new(total_hits.clone(), denominator)
            .to_f64()
            .filter(|value| value.is_finite())
            .ok_or(BareBunchTemplateCacheError::HitRateOverflow)?;
        Ok(BareBunchTemplateCacheStats {
            total_entries: entries.len(),
            total_hits,
            hit_rate,
        })
    }

    /// 按 Python 字符串顺序计算缓存键 / Calculate a cache key using Python string order.
    pub fn compute_cache_key(item_keys: &[String]) -> String {
        let mut item_keys = item_keys.to_vec();
        item_keys.sort();
        item_keys.join("|")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(values: &[(&str, i64)]) -> Vec<BareBunchTemplateCacheEntry> {
        values
            .iter()
            .map(|(cache_key, hit_count)| BareBunchTemplateCacheEntry {
                cache_key: (*cache_key).to_owned(),
                hit_count: BigInt::from(*hit_count),
            })
            .collect()
    }

    #[test]
    fn lookup_and_contains_use_the_first_duplicate() {
        let entries = entries(&[("a", 0), ("b", 1), ("a", 2)]);
        assert_eq!(BareBunchTemplateCache::lookup(&entries, "a"), Some(0));
        assert_eq!(BareBunchTemplateCache::lookup(&entries, "b"), Some(1));
        assert_eq!(BareBunchTemplateCache::lookup(&entries, "c"), None);
        assert!(BareBunchTemplateCache::contains(&entries, "b"));
        assert!(!BareBunchTemplateCache::contains(&entries, "c"));
    }

    #[test]
    fn put_order_preserves_positive_trimming_and_keeps_the_new_entry() {
        assert_eq!(
            BareBunchTemplateCache::put_order(3, &BigInt::from(2)),
            vec![(true, 2), (false, 0)]
        );
        assert_eq!(
            BareBunchTemplateCache::put_order(1, &BigInt::from(100)),
            vec![(true, 0), (false, 0)]
        );
    }

    #[test]
    fn put_order_preserves_python_zero_and_negative_slice_behavior() {
        assert_eq!(
            BareBunchTemplateCache::put_order(2, &BigInt::ZERO),
            vec![(true, 0), (true, 1), (false, 0)]
        );
        assert_eq!(
            BareBunchTemplateCache::put_order(3, &BigInt::from(-2)),
            vec![(true, 2), (false, 0)]
        );
        assert!(BareBunchTemplateCache::put_order(0, &BigInt::from(-10)).is_empty());
    }

    #[test]
    fn record_hit_updates_every_duplicate_key() {
        let counts = BareBunchTemplateCache::record_hit_counts(
            &entries(&[("a", 1), ("b", 2), ("a", 3)]),
            "a",
        );
        assert_eq!(
            counts,
            vec![BigInt::from(2), BigInt::from(2), BigInt::from(4)]
        );
    }

    #[test]
    fn stats_match_python_integer_true_division() {
        let empty = BareBunchTemplateCache::stats(&[]).expect("empty statistics");
        assert_eq!(empty.total_entries, 0);
        assert_eq!(empty.total_hits, BigInt::ZERO);
        assert_eq!(empty.hit_rate, 0.0);

        let stats = BareBunchTemplateCache::stats(&entries(&[("a", 2), ("b", 2)]))
            .expect("normal statistics");
        assert_eq!(stats.total_entries, 2);
        assert_eq!(stats.total_hits, BigInt::from(4));
        assert_eq!(stats.hit_rate, 2.0);
    }

    #[test]
    fn stats_support_large_balanced_integers_and_reject_float_overflow() {
        let wide = BigInt::from(1) << 1_000usize;
        let stats = BareBunchTemplateCache::stats(&[
            BareBunchTemplateCacheEntry {
                cache_key: "a".into(),
                hit_count: wide.clone(),
            },
            BareBunchTemplateCacheEntry {
                cache_key: "b".into(),
                hit_count: wide,
            },
        ])
        .expect("balanced large statistics");
        assert_eq!(stats.hit_rate, wide_f64());

        let overflow = BareBunchTemplateCache::stats(&[BareBunchTemplateCacheEntry {
            cache_key: "a".into(),
            hit_count: BigInt::from(1) << 1_024usize,
        }]);
        assert_eq!(overflow, Err(BareBunchTemplateCacheError::HitRateOverflow));
    }

    fn wide_f64() -> f64 {
        f64::from(2_u32).powi(1_000)
    }

    #[test]
    fn cache_key_sorts_unicode_strings_and_joins_with_pipes() {
        assert_eq!(
            BareBunchTemplateCache::compute_cache_key(&[
                "beta".into(),
                "阿尔法".into(),
                "alpha".into()
            ]),
            "alpha|beta|阿尔法"
        );
        assert_eq!(BareBunchTemplateCache::compute_cache_key(&[]), "");
    }
}
