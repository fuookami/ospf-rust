//! CSP1D Top-K 切割方案选择 / CSP1D top-K cutting-plan selection
//!
//! 本模块按 Python 公共门面的缩减成本和稳定排序语义选择方案。
//! This module selects plans with the reduced-cost and stable-sort semantics of
//! the Python public facade.

use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use ospf_rust_framework::python_sort::{PythonSortable, python_list_sort};
use thiserror::Error;

/// Top-K 选择错误 / Top-K selection error
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BareCsp1dTopKError {
    /// Python 无法把数量整数转换为有限浮点数 /
    /// Python cannot convert the quantity integer to a finite float
    #[error("int too large to convert to float")]
    QuantityTooLargeToConvertToFloat,
}

/// 用于缩减成本计算的方案快照 / Plan snapshot for reduced-cost calculation
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dTopKPlan {
    /// 方案余料 / Plan waste
    pub waste: f64,
    /// 按方案顺序排列的产品名称与数量 / Product names and quantities in plan order
    pub products: Vec<(String, BigInt)>,
}

#[derive(Debug, Clone)]
struct ScoredPlan {
    original_index: usize,
    reduced_cost: f64,
}

impl PythonSortable for ScoredPlan {
    fn python_less(&self, right: &Self) -> bool {
        self.reduced_cost < right.reduced_cost
    }
}

/// 计算缩减成本并返回 CPython 稳定排序后的原始下标。缺失影子价格按零处理。 /
/// Compute reduced costs and return CPython-stably sorted original indices;
/// missing shadow prices are treated as zero.
pub fn rank_csp1d_cutting_plans(
    plans: &[BareCsp1dTopKPlan],
    shadow_prices: &[(String, f64)],
) -> Result<Vec<usize>, BareCsp1dTopKError> {
    let mut scored = Vec::with_capacity(plans.len());
    for (original_index, plan) in plans.iter().enumerate() {
        let mut reduced_cost = plan.waste;
        for (product, quantity) in &plan.products {
            let quantity = bigint_to_python_float(quantity)?;
            let price = shadow_prices
                .iter()
                .find(|(name, _)| name == product)
                .map_or(0.0, |(_, price)| *price);
            reduced_cost -= price * quantity;
        }
        scored.push(ScoredPlan {
            original_index,
            reduced_cost,
        });
    }
    python_list_sort(&mut scored);
    Ok(scored
        .into_iter()
        .map(|candidate| candidate.original_index)
        .collect())
}

/// 复现 Python 对有序列表执行 `values[:k]` 后的元素数量。 /
/// Reproduce the item count of Python's `values[:k]` slice.
pub fn python_top_k_count(len: usize, k: &BigInt) -> usize {
    if k < &BigInt::zero() {
        let adjusted = BigInt::from(len) + k;
        return adjusted.to_usize().unwrap_or(0);
    }
    k.to_usize().unwrap_or(len).min(len)
}

/// 计算、排序并截取 Top-K 方案的原始下标。 /
/// Compute, sort and truncate original indices for the top-K plans.
pub fn select_csp1d_top_k_plans(
    plans: &[BareCsp1dTopKPlan],
    shadow_prices: &[(String, f64)],
    k: &BigInt,
) -> Result<Vec<usize>, BareCsp1dTopKError> {
    let ranked = rank_csp1d_cutting_plans(plans, shadow_prices)?;
    Ok(ranked
        .into_iter()
        .take(python_top_k_count(plans.len(), k))
        .collect())
}

fn bigint_to_python_float(value: &BigInt) -> Result<f64, BareCsp1dTopKError> {
    match value.to_f64() {
        Some(converted) if converted.is_finite() => Ok(converted),
        _ => Err(BareCsp1dTopKError::QuantityTooLargeToConvertToFloat),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BareCsp1dTopKError, BareCsp1dTopKPlan, python_top_k_count, rank_csp1d_cutting_plans,
        select_csp1d_top_k_plans,
    };
    use num_bigint::BigInt;

    fn empty_plan(waste: f64) -> BareCsp1dTopKPlan {
        BareCsp1dTopKPlan {
            waste,
            products: Vec::new(),
        }
    }

    #[test]
    fn ranks_by_reduced_cost_and_preserves_ties() {
        let plans = vec![
            BareCsp1dTopKPlan {
                waste: 5.0,
                products: vec![("p".into(), BigInt::from(3))],
            },
            BareCsp1dTopKPlan {
                waste: 4.0,
                products: vec![("p".into(), BigInt::from(1))],
            },
            empty_plan(1.0),
            empty_plan(1.0),
        ];
        let prices = vec![("p".into(), 2.0)];

        assert_eq!(
            select_csp1d_top_k_plans(&plans, &prices, &BigInt::from(3)).unwrap(),
            vec![0, 2, 3]
        );
    }

    #[test]
    fn missing_prices_are_zero_and_the_first_duplicate_price_wins() {
        let plans = vec![empty_plan(1.0), empty_plan(0.0)];
        assert_eq!(
            rank_csp1d_cutting_plans(&plans, &[("p".into(), f64::NAN), ("p".into(), -10.0)])
                .unwrap(),
            vec![1, 0]
        );

        let priced = vec![BareCsp1dTopKPlan {
            waste: 2.0,
            products: vec![("p".into(), BigInt::from(1))],
        }];
        assert_eq!(
            rank_csp1d_cutting_plans(&priced, &[("other".into(), 10.0)]).unwrap(),
            vec![0]
        );
    }

    #[test]
    fn nan_order_matches_cpython_timsort() {
        let plans = vec![empty_plan(1.0), empty_plan(0.0), empty_plan(f64::NAN)];
        assert_eq!(
            rank_csp1d_cutting_plans(&plans, &[]).unwrap(),
            vec![1, 2, 0]
        );
    }

    #[test]
    fn long_nan_order_matches_cpython_3_13_powersort() {
        let plans = (0..80)
            .map(|index| {
                if index % 11 == 0 || [13, 29, 53, 71].contains(&index) {
                    empty_plan(f64::NAN)
                } else {
                    empty_plan(((80 - index) % 17) as f64)
                }
            })
            .collect::<Vec<_>>();

        assert_eq!(
            rank_csp1d_cutting_plans(&plans, &[]).unwrap(),
            vec![
                46, 43, 44, 45, 42, 41, 40, 39, 38, 37, 36, 35, 32, 33, 34, 31, 28, 29, 30, 27, 26,
                25, 24, 21, 22, 23, 20, 19, 18, 17, 16, 15, 10, 11, 12, 13, 14, 9, 8, 7, 6, 5, 4,
                3, 2, 0, 63, 62, 61, 78, 60, 59, 76, 58, 75, 57, 52, 53, 74, 72, 54, 55, 79, 56,
                73, 70, 1, 69, 51, 68, 50, 67, 49, 48, 65, 47, 64, 66, 71, 77,
            ]
        );
    }

    #[test]
    fn accepts_large_quantities_but_rejects_python_float_overflow() {
        let large_but_representable = vec![BareCsp1dTopKPlan {
            waste: 1.0,
            products: vec![("p".into(), BigInt::from(1_u8) << 63)],
        }];
        assert_eq!(
            rank_csp1d_cutting_plans(&large_but_representable, &[("p".into(), 1.0)]).unwrap(),
            vec![0]
        );

        let overflow = vec![BareCsp1dTopKPlan {
            waste: 1.0,
            products: vec![("p".into(), BigInt::from(1_u8) << 1024)],
        }];
        assert_eq!(
            rank_csp1d_cutting_plans(&overflow, &[("p".into(), 0.0)]),
            Err(BareCsp1dTopKError::QuantityTooLargeToConvertToFloat)
        );
    }

    #[test]
    fn python_slice_count_handles_zero_negative_and_unbounded_limits() {
        assert_eq!(python_top_k_count(4, &BigInt::from(0)), 0);
        assert_eq!(python_top_k_count(4, &BigInt::from(2)), 2);
        assert_eq!(python_top_k_count(4, &BigInt::from(-1)), 3);
        assert_eq!(python_top_k_count(4, &(BigInt::from(-1) << 1000)), 0);
        assert_eq!(python_top_k_count(4, &(BigInt::from(1) << 1000)), 4);
    }
}
