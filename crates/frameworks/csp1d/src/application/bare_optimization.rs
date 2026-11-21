//! CSP1D 兼容的优化值语义 / CSP1D-compatible optimization value semantics
//!
//! 本模块承接旧 Python yield、length assignment 和 waste minimization 中的判断、
//! 聚合与公式。Python 类继续作为冻结的 DTO 和公共门面，Rust 是计算结果的权威来源。
//! This module owns the predicates, aggregations, and formulas from the former Python
//! yield, length-assignment, and waste-minimization implementations. Python classes remain
//! frozen DTOs and public facades while Rust is the authoritative calculation source.

use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};

/// 稳定排序名称-价格快照 / Stably sort a name-price snapshot.
pub fn stable_shadow_prices(mut prices: Vec<(String, f64)>) -> Vec<(String, f64)> {
    prices.sort_by(|left, right| left.0.cmp(&right.0));
    prices
}

/// 返回首个同名价格 / Return the first price with the requested name.
pub fn first_shadow_price(prices: &[(String, f64)], name: &str) -> f64 {
    prices
        .iter()
        .find(|(candidate, _)| candidate == name)
        .map(|(_, price)| *price)
        .unwrap_or(0.0)
}

/// 保留 CPython 3.13 浮点 `sum()` 的补偿求和语义。
/// Preserve the compensated floating-point `sum()` semantics of CPython 3.13.
pub fn compensated_float_sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut accumulator = CompensatedFloatSum::default();
    for value in values {
        accumulator.add_float(value);
    }
    accumulator.finish()
}

/// 保留 CPython 3.13 浮点快速路径的增量求和状态。 /
/// Incremental sum state preserving the CPython 3.13 floating-point fast path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompensatedFloatSum {
    high: f64,
    low: f64,
}

/// CSP1D 切割方案渲染数值快照 / CSP1D cutting-plan render metrics
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dRenderProduct {
    /// 产品宽度 / Product width
    pub width: f64,
    /// 产品数量 / Product quantity
    pub quantity: BigInt,
}

/// CSP1D 切割方案渲染数值快照 / CSP1D cutting-plan render metrics
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dRenderMetrics {
    /// 产品长度使用量 / Product-length usage
    pub product_lengths: Vec<f64>,
    /// 原材料长度 / Material length
    pub material_length: f64,
}

impl Csp1dRenderMetrics {
    /// 按产品快照计算用于渲染的长度指标。 /
    /// Calculate render-length metrics from a product snapshot.
    pub fn from_products(
        products: &[Csp1dRenderProduct],
        material_length: f64,
    ) -> Result<Self, crate::Csp1dError> {
        let product_lengths = products
            .iter()
            .map(|product| {
                let quantity = product
                    .quantity
                    .to_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| crate::Csp1dError::IntegerFloatOverflow {
                        message: "int too large to convert to float".to_string(),
                    })?;
                Ok(product.width * quantity)
            })
            .collect::<Result<Vec<_>, crate::Csp1dError>>()?;
        Ok(Self {
            product_lengths,
            material_length,
        })
    }

    /// 使用 CPython 补偿求和与内置 `max` 语义计算使用长度和余料。 /
    /// Calculate used and waste length with CPython compensated sum and builtin `max` semantics.
    pub fn used_and_waste_length(&self) -> (f64, f64) {
        let used_length = compensated_float_sum(self.product_lengths.iter().copied());
        (
            used_length,
            nonnegative_or_zero(self.material_length - used_length),
        )
    }

    /// 计算材料长度大于精度阈值时的利用率。 /
    /// Calculate utilization when material length exceeds the precision threshold.
    pub fn utilization_ratio(&self) -> f64 {
        let (used_length, _) = self.used_and_waste_length();
        utilization_ratio_from_lengths(used_length, self.material_length)
    }
}

/// 计算已有使用长度对应的利用率。 /
/// Calculate utilization for an existing used length.
pub fn utilization_ratio_from_lengths(used_length: f64, material_length: f64) -> f64 {
    if material_length <= 1e-8 {
        0.0
    } else {
        used_length / material_length
    }
}

/// 按产品快照计算任意精度切割总数。 /
/// Calculate the arbitrary-precision cut total from a product snapshot.
pub fn csp1d_render_total_cuts(products: &[Csp1dRenderProduct]) -> BigInt {
    products
        .iter()
        .fold(BigInt::zero(), |total, product| total + &product.quantity)
}

impl CompensatedFloatSum {
    /// 从 CPython 浮点快速路径的当前结果创建累加器。 /
    /// Create an accumulator from the current result of the CPython floating-point fast path.
    pub fn new(high: f64) -> Self {
        Self { high, low: 0.0 }
    }

    /// 使用 Neumaier 补偿加入一个精确浮点值。 /
    /// Add one exact floating-point value using Neumaier compensation.
    pub fn add_float(&mut self, value: f64) {
        let next = self.high + value;
        let delta = if self.high.abs() >= value.abs() {
            (self.high - next) + value
        } else {
            (value - next) + self.high
        };
        self.low += delta;
        self.high = next;
    }

    /// 按 CPython 快速路径直接加入可由 C `long` 表示的小整数。 /
    /// Add a small integer representable by C `long` directly, as CPython's fast path does.
    pub fn add_finite_integer(&mut self, value: f64) {
        self.high += value;
    }

    /// 结算补偿并返回 CPython `sum()` 的结果。 /
    /// Resolve compensation and return the CPython `sum()` result.
    pub fn finish(&self) -> f64 {
        if self.low != 0.0 && self.low.is_finite() {
            self.high + self.low
        } else {
            self.high
        }
    }
    /// 结算有限补偿并返回离开浮点快速路径时的结果。 /
    /// Resolve finite compensation and return the value used when leaving the floating-point fast path.
    pub fn transition(&mut self) -> f64 {
        if self.low != 0.0 && self.low.is_finite() {
            self.high += self.low;
            self.low = 0.0;
        }
        self.high
    }
}

/// 保留 Python `max(0.0, value)` 的特殊值行为。
/// Preserve the special-value behavior of Python `max(0.0, value)`.
pub fn nonnegative_or_zero(value: f64) -> f64 {
    if value > 0.0 { value } else { 0.0 }
}

/// 判断材料宽度是否为正 / Check whether a material width is positive.
pub fn costar_width_is_positive(material_width: f64) -> bool {
    material_width > 0.0
}

/// 扣除切割损耗并保留 Python `max(0.0, value)` 语义 / Deduct cut loss with Python `max(0.0, value)` semantics.
pub fn costar_effective_width(material_width: f64, cut_loss: f64) -> f64 {
    nonnegative_or_zero(material_width - cut_loss)
}

/// 按输入顺序提取不兼容协切关系 / Extract incompatible co-cut relationships in input order.
pub fn incompatible_costar_pairs(costars: &[(String, String, bool)]) -> Vec<(String, String)> {
    costars
        .iter()
        .filter(|(_, _, compatible)| !compatible)
        .map(|(left, right, _)| (left.clone(), right.clone()))
        .collect()
}

/// 返回不兼容协切关系的下标 / Return indices of incompatible co-cut relationships.
pub fn incompatible_costar_indices(costars: &[(String, String, bool)]) -> Vec<usize> {
    costars
        .iter()
        .enumerate()
        .filter_map(|(index, (_, _, compatible))| (!compatible).then_some(index))
        .collect()
}

/// 产出率模型快照 / Yield-model snapshot
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dYieldMetrics {
    /// 产品键、产出量和投入量 / Product key, output, and input
    pub product_yields: Vec<(String, f64, f64)>,
    /// 判定零投入的精度 / Precision used to recognize zero input
    pub precision: f64,
}

impl Csp1dYieldMetrics {
    /// 返回首个同名产品的产出率 / Return the yield ratio of the first matching product.
    pub fn yield_ratio(&self, product_key: &str) -> f64 {
        self.product_yields
            .iter()
            .find(|(key, _, _)| key == product_key)
            .map(|(_, output, input)| {
                if *input <= self.precision {
                    0.0
                } else {
                    *output / *input
                }
            })
            .unwrap_or(0.0)
    }

    /// 计算总体产出率 / Calculate the overall yield ratio.
    pub fn overall_yield_ratio(&self) -> f64 {
        let total_output =
            compensated_float_sum(self.product_yields.iter().map(|(_, output, _)| *output));
        let total_input =
            compensated_float_sum(self.product_yields.iter().map(|(_, _, input)| *input));
        if total_input <= self.precision {
            0.0
        } else {
            total_output / total_input
        }
    }
}

/// 产出率约束策略 / Yield-constraint policy
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dYieldConstraintPolicy {
    /// 是否强制最低产出率 / Whether to enforce the minimum yield
    pub enforce_min_yield: bool,
    /// 最低产出率 / Minimum yield ratio
    pub min_ratio: f64,
}

impl Csp1dYieldConstraintPolicy {
    /// 判断产出率是否可接受 / Whether the yield ratio is acceptable.
    pub fn is_yield_acceptable(&self, yield_ratio: f64) -> bool {
        !self.enforce_min_yield || yield_ratio >= self.min_ratio
    }

    /// 计算非负产出率缺口 / Calculate the non-negative yield shortfall.
    pub fn compute_yield_shortfall(&self, yield_ratio: f64, target_ratio: f64) -> f64 {
        nonnegative_or_zero(target_ratio - yield_ratio)
    }

    /// 按输入顺序过滤可接受产出率 / Filter acceptable yields in input order.
    pub fn filter_acceptable_yields(
        &self,
        yields: impl IntoIterator<Item = (String, f64)>,
    ) -> Vec<(String, f64)> {
        yields
            .into_iter()
            .filter(|(_, ratio)| self.is_yield_acceptable(*ratio))
            .collect()
    }
}

/// 产出率目标策略 / Yield-objective policy
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dYieldObjectivePolicy {
    /// 产出率奖励权重 / Yield-reward weight
    pub yield_weight: f64,
    /// 缺口惩罚系数 / Shortfall-penalty coefficient
    pub shortfall_penalty: f64,
}

impl Csp1dYieldObjectivePolicy {
    /// 计算产出率奖励 / Calculate the yield reward.
    pub fn compute_yield_reward(&self, yield_ratio: f64) -> f64 {
        -yield_ratio * self.yield_weight
    }

    /// 计算产出率缺口惩罚 / Calculate the yield-shortfall penalty.
    pub fn compute_shortfall_penalty(&self, actual_ratio: f64, target_ratio: f64) -> f64 {
        nonnegative_or_zero(target_ratio - actual_ratio) * self.shortfall_penalty
    }

    /// 计算切割方案 reduced cost / Calculate a cutting-plan reduced cost.
    pub fn compute_reduced_cost(
        &self,
        yield_ratio: f64,
        target_ratio: f64,
        shadow_price: f64,
    ) -> f64 {
        self.compute_yield_reward(yield_ratio)
            + self.compute_shortfall_penalty(yield_ratio, target_ratio)
            - shadow_price
    }
}

/// 长度约束策略 / Length-constraint policy
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Csp1dLengthConstraintPolicy {
    /// 是否强制最小长度 / Whether to enforce the minimum length
    pub enforce_min_length: bool,
    /// 是否强制最大长度 / Whether to enforce the maximum length
    pub enforce_max_length: bool,
}

impl Csp1dLengthConstraintPolicy {
    /// 验证长度是否处于启用范围内 / Validate a length against enabled bounds.
    pub fn validate_length(&self, length: f64, min_length: f64, max_length: f64) -> bool {
        if self.enforce_min_length && length < min_length {
            return false;
        }
        !(self.enforce_max_length && length > max_length)
    }

    /// 按输入顺序过滤有效长度 / Filter valid lengths in input order.
    pub fn filter_valid_lengths(
        &self,
        lengths: impl IntoIterator<Item = f64>,
        min_length: f64,
        max_length: f64,
    ) -> Vec<f64> {
        lengths
            .into_iter()
            .filter(|length| self.validate_length(*length, min_length, max_length))
            .collect()
    }
}

/// 长度目标策略 / Length-objective policy
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dLengthObjectivePolicy {
    /// 余料权重 / Waste weight
    pub waste_weight: f64,
    /// 长度使用权重 / Length-usage weight
    pub length_weight: f64,
    /// 平衡权重；保留为模型配置字段 / Balance weight; retained as a model-config field
    pub balance_weight: f64,
}

impl Csp1dLengthObjectivePolicy {
    /// 计算余料成本 / Calculate the waste cost.
    pub fn compute_waste_cost(&self, material_length: f64, used_length: f64) -> f64 {
        nonnegative_or_zero(material_length - used_length) * self.waste_weight
    }

    /// 计算长度使用成本 / Calculate the length-usage cost.
    pub fn compute_length_cost(&self, length: f64) -> f64 {
        length * self.length_weight
    }

    /// 计算总成本 / Calculate the total cost.
    pub fn compute_total_cost(&self, material_length: f64, used_length: f64) -> f64 {
        self.compute_waste_cost(material_length, used_length)
            + self.compute_length_cost(used_length)
    }
}

/// 余料模型快照 / Waste-model snapshot
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dWasteMetrics {
    /// 切割方案键与余料量 / Cutting-plan keys and waste amounts
    pub waste_per_plan: Vec<(String, f64)>,
}

impl Csp1dWasteMetrics {
    /// 使用 CPython 补偿求和计算总余料 / Calculate total waste with CPython compensated summation.
    pub fn total_waste(&self) -> f64 {
        compensated_float_sum(self.waste_per_plan.iter().map(|(_, waste)| *waste))
    }

    /// 返回首个同名方案的余料 / Return the waste of the first matching plan.
    pub fn get_waste_for_plan(&self, plan_key: &str) -> f64 {
        first_shadow_price(&self.waste_per_plan, plan_key)
    }

    /// 计算平均余料 / Calculate average waste.
    pub fn average_waste(&self) -> f64 {
        if self.waste_per_plan.is_empty() {
            0.0
        } else {
            self.total_waste() / self.waste_per_plan.len() as f64
        }
    }

    /// 返回方案数量 / Return the number of plans.
    pub fn plan_count(&self) -> usize {
        self.waste_per_plan.len()
    }
}

/// 余料聚合策略 / Waste-aggregation policy
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dWasteAggregationPolicy {
    /// 目标余料率 / Target waste ratio
    pub target_waste_ratio: f64,
}

impl Csp1dWasteAggregationPolicy {
    /// 判断实际余料率是否不高于目标 / Whether actual waste is at or below target.
    pub fn is_below_target(&self, actual_ratio: f64) -> bool {
        actual_ratio <= self.target_waste_ratio
    }

    /// 评估余料率并返回冻结结果 / Evaluate the waste ratio and return a frozen result.
    pub fn evaluate(&self, total_material_used: f64, total_waste: f64) -> Csp1dWasteEvaluation {
        let waste_ratio = if total_material_used <= 1e-8 {
            0.0
        } else {
            total_waste / total_material_used
        };
        Csp1dWasteEvaluation {
            waste_ratio,
            is_below_target: self.is_below_target(waste_ratio),
            total_waste,
        }
    }
}

/// 余料目标策略 / Waste-objective policy
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dWasteObjectivePolicy {
    /// 余料权重 / Waste weight
    pub waste_weight: f64,
    /// 利用率奖励系数 / Utilization-bonus coefficient
    pub utilization_bonus: f64,
    /// 最低利用率 / Minimum utilization
    pub min_utilization: f64,
}

impl Csp1dWasteObjectivePolicy {
    /// 计算余料惩罚成本 / Calculate the waste penalty cost.
    pub fn compute_waste_cost(&self, waste_length: f64) -> f64 {
        waste_length * self.waste_weight
    }

    /// 计算利用率奖励 / Calculate the utilization bonus.
    pub fn compute_utilization_bonus(&self, utilization_ratio: f64) -> f64 {
        if utilization_ratio < self.min_utilization {
            0.0
        } else {
            -utilization_ratio * self.utilization_bonus
        }
    }

    /// 计算切割方案 reduced cost / Calculate a cutting-plan reduced cost.
    pub fn compute_reduced_cost(
        &self,
        waste_length: f64,
        utilization_ratio: f64,
        shadow_price: f64,
    ) -> f64 {
        self.compute_waste_cost(waste_length) + self.compute_utilization_bonus(utilization_ratio)
            - shadow_price
    }
}

/// 余料评估结果 / Waste-evaluation result
#[derive(Clone, Debug, PartialEq)]
pub struct Csp1dWasteEvaluation {
    /// 余料率 / Waste ratio
    pub waste_ratio: f64,
    /// 是否不高于目标 / Whether at or below target
    pub is_below_target: bool,
    /// 总余料 / Total waste
    pub total_waste: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_prices_are_stable_by_name_and_first_match_wins() {
        let prices = stable_shadow_prices(vec![
            ("B".into(), 2.0),
            ("A".into(), f64::NAN),
            ("A".into(), 9.0),
            ("中".into(), 4.0),
        ]);
        assert_eq!(
            prices
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["A", "A", "B", "中"]
        );
        assert!(first_shadow_price(&prices, "A").is_nan());
        assert_eq!(first_shadow_price(&prices, "missing"), 0.0);
    }

    #[test]
    fn yield_metrics_preserve_first_match_precision_and_compensated_sums() {
        let metrics = Csp1dYieldMetrics {
            product_yields: vec![
                ("wide".into(), 1e16, 1.0),
                ("wide".into(), 2.0, 2.0),
                ("zero".into(), 1.0, 1e-8),
                ("negative-zero".into(), -0.0, 1.0),
                ("nan-input".into(), 2.0, f64::NAN),
            ],
            precision: 1e-8,
        };
        assert_eq!(metrics.yield_ratio("wide"), 1e16);
        assert_eq!(metrics.yield_ratio("zero"), 0.0);
        assert!(metrics.yield_ratio("negative-zero").is_sign_negative());
        assert!(metrics.yield_ratio("nan-input").is_nan());
        assert_eq!(metrics.yield_ratio("missing"), 0.0);

        let compensated = Csp1dYieldMetrics {
            product_yields: vec![
                ("a".into(), 1e16, 1e16),
                ("b".into(), 1.0, 1.0),
                ("c".into(), -1e16, -1e16),
            ],
            precision: 1e-8,
        };
        assert_eq!(compensated.overall_yield_ratio(), 1.0);
    }

    #[test]
    fn yield_constraint_and_objective_preserve_enforcement_and_special_values() {
        let disabled = Csp1dYieldConstraintPolicy {
            enforce_min_yield: false,
            min_ratio: 1.0,
        };
        assert!(disabled.is_yield_acceptable(f64::NEG_INFINITY));

        let constraint = Csp1dYieldConstraintPolicy {
            enforce_min_yield: true,
            min_ratio: 0.8,
        };
        assert!(constraint.is_yield_acceptable(0.8));
        assert!(!constraint.is_yield_acceptable(f64::NAN));
        assert_eq!(constraint.compute_yield_shortfall(0.7, 0.9), 0.9 - 0.7);
        assert_eq!(constraint.compute_yield_shortfall(f64::NAN, 0.9), 0.0);
        assert_eq!(
            constraint.filter_acceptable_yields(vec![
                ("low".into(), 0.5),
                ("nan".into(), f64::NAN),
                ("exact".into(), 0.8),
                ("high".into(), 0.9),
            ]),
            vec![("exact".into(), 0.8), ("high".into(), 0.9)]
        );

        let objective = Csp1dYieldObjectivePolicy {
            yield_weight: 2.0,
            shortfall_penalty: 10.0,
        };
        assert_eq!(objective.compute_yield_reward(0.75), -1.5);
        assert_eq!(
            objective.compute_shortfall_penalty(0.7, 0.9),
            (0.9 - 0.7) * 10.0
        );
        assert_eq!(
            objective.compute_reduced_cost(0.7, 0.9, 3.0),
            -0.7 * 2.0 + (0.9 - 0.7) * 10.0 - 3.0
        );
        assert_eq!(objective.compute_shortfall_penalty(f64::NAN, 0.9), 0.0);
    }

    #[test]
    fn length_policies_preserve_enabled_bounds_order_and_nan() {
        let constraint = Csp1dLengthConstraintPolicy {
            enforce_min_length: true,
            enforce_max_length: true,
        };
        assert!(constraint.validate_length(10.0, 10.0, 20.0));
        assert!(constraint.validate_length(20.0, 10.0, 20.0));
        assert!(constraint.validate_length(f64::NAN, 10.0, 20.0));
        let filtered =
            constraint.filter_valid_lengths([5.0, f64::NAN, 10.0, 20.0, 21.0], 10.0, 20.0);
        assert_eq!(filtered.len(), 3);
        assert!(filtered[0].is_nan());
        assert_eq!(&filtered[1..], &[10.0, 20.0]);

        let objective = Csp1dLengthObjectivePolicy {
            waste_weight: 2.0,
            length_weight: 0.5,
            balance_weight: 7.0,
        };
        assert_eq!(objective.compute_waste_cost(10.0, 7.0), 6.0);
        assert_eq!(objective.compute_waste_cost(7.0, 10.0), 0.0);
        assert_eq!(objective.compute_length_cost(4.0), 2.0);
        assert_eq!(objective.compute_total_cost(10.0, 7.0), 9.5);
        assert_eq!(objective.compute_waste_cost(f64::NAN, 7.0), 0.0);
    }

    #[test]
    fn costar_widths_preserve_positive_and_special_float_semantics() {
        assert!(costar_width_is_positive(1.0));
        assert!(costar_width_is_positive(f64::INFINITY));
        assert!(!costar_width_is_positive(0.0));
        assert!(!costar_width_is_positive(-0.0));
        assert!(!costar_width_is_positive(-1.0));
        assert!(!costar_width_is_positive(f64::NAN));

        assert_eq!(costar_effective_width(100.0, 2.0), 98.0);
        assert_eq!(costar_effective_width(2.0, 2.0), 0.0);
        assert_eq!(costar_effective_width(0.0, 2.0), 0.0);
        assert_eq!(costar_effective_width(-1.0, 0.0), 0.0);
        assert_eq!(costar_effective_width(-0.0, 0.0), 0.0);
        assert_eq!(costar_effective_width(f64::NAN, 0.0), 0.0);
        assert_eq!(costar_effective_width(0.0, f64::NAN), 0.0);
        assert_eq!(costar_effective_width(f64::INFINITY, f64::INFINITY), 0.0);
        assert_eq!(costar_effective_width(f64::INFINITY, 1.0), f64::INFINITY);
    }

    #[test]
    fn incompatible_costar_pairs_preserve_order_and_duplicates() {
        let costars = vec![
            ("A".to_string(), "B".to_string(), false),
            ("C".to_string(), "D".to_string(), true),
            ("E".to_string(), "F".to_string(), false),
            ("A".to_string(), "B".to_string(), false),
        ];
        assert_eq!(
            incompatible_costar_pairs(&costars),
            vec![
                ("A".to_string(), "B".to_string()),
                ("E".to_string(), "F".to_string()),
                ("A".to_string(), "B".to_string()),
            ]
        );
        assert_eq!(incompatible_costar_indices(&costars), vec![0, 2, 3]);
    }

    #[test]
    fn waste_metrics_use_compensated_total_and_first_match_lookup() {
        let metrics = Csp1dWasteMetrics {
            waste_per_plan: vec![
                ("a".into(), 1e16),
                ("a".into(), 2.0),
                ("b".into(), 1.0),
                ("c".into(), -1e16),
            ],
        };
        assert_eq!(metrics.total_waste(), 3.0);
        assert_eq!(metrics.average_waste(), 0.75);
        assert_eq!(metrics.get_waste_for_plan("a"), 1e16);
        assert_eq!(metrics.get_waste_for_plan("missing"), 0.0);
        assert_eq!(metrics.plan_count(), 4);
        assert_eq!(
            Csp1dWasteMetrics {
                waste_per_plan: vec![],
            }
            .average_waste(),
            0.0
        );
    }

    #[test]
    fn waste_policies_preserve_threshold_bonus_and_special_values() {
        let aggregation = Csp1dWasteAggregationPolicy {
            target_waste_ratio: 0.05,
        };
        assert!(aggregation.is_below_target(0.05));
        assert!(!aggregation.is_below_target(f64::NAN));
        assert_eq!(
            aggregation.evaluate(0.0, 3.0),
            Csp1dWasteEvaluation {
                waste_ratio: 0.0,
                is_below_target: true,
                total_waste: 3.0,
            }
        );
        let evaluated = aggregation.evaluate(f64::NAN, 3.0);
        assert!(evaluated.waste_ratio.is_nan());
        assert!(!evaluated.is_below_target);

        let objective = Csp1dWasteObjectivePolicy {
            waste_weight: 2.0,
            utilization_bonus: 3.0,
            min_utilization: 0.8,
        };
        assert_eq!(objective.compute_waste_cost(4.0), 8.0);
        assert_eq!(objective.compute_utilization_bonus(0.7), 0.0);
        assert_eq!(objective.compute_utilization_bonus(0.8), -0.8 * 3.0);
        assert_eq!(objective.compute_reduced_cost(4.0, 0.8, 1.0), 4.6);
        assert!(objective.compute_utilization_bonus(f64::NAN).is_nan());
    }

    #[test]
    fn compensated_sum_matches_python_overflow_and_nonfinite_samples() {
        assert_eq!(compensated_float_sum([1e16, 1.0, -1e16]), 1.0);
        assert_eq!(compensated_float_sum([1e308, 1e308, -1e308]), f64::INFINITY);
        assert!(compensated_float_sum([f64::INFINITY, 1.0, f64::NEG_INFINITY]).is_nan());
        assert!(compensated_float_sum([f64::NAN, 1.0]).is_nan());
    }

    #[test]
    fn render_metrics_preserve_compensated_usage_waste_and_utilization() {
        let metrics = Csp1dRenderMetrics {
            product_lengths: vec![1e16, 20.0, -1e16],
            material_length: 100.0,
        };
        assert_eq!(metrics.used_and_waste_length(), (20.0, 80.0));
        assert_eq!(metrics.utilization_ratio(), 0.2);

        let negative_waste = Csp1dRenderMetrics {
            product_lengths: vec![120.0],
            material_length: 100.0,
        };
        assert_eq!(negative_waste.used_and_waste_length(), (120.0, 0.0));

        let small_material = Csp1dRenderMetrics {
            product_lengths: vec![1.0],
            material_length: 1e-8,
        };
        assert_eq!(small_material.utilization_ratio(), 0.0);

        let nan_material = Csp1dRenderMetrics {
            product_lengths: vec![1.0],
            material_length: f64::NAN,
        };
        assert!(nan_material.utilization_ratio().is_nan());
        assert_eq!(nan_material.used_and_waste_length().1, 0.0);
    }

    #[test]
    fn render_products_preserve_python_integer_conversion_and_total_cuts() {
        let products = vec![
            Csp1dRenderProduct {
                width: 0.0,
                quantity: BigInt::from(1) << 2_000usize,
            },
            Csp1dRenderProduct {
                width: 2.0,
                quantity: (BigInt::from(1) << 100usize) + BigInt::from(1),
            },
        ];

        assert!(matches!(
            Csp1dRenderMetrics::from_products(&products, 100.0),
            Err(crate::Csp1dError::IntegerFloatOverflow { .. })
        ));
        assert_eq!(
            csp1d_render_total_cuts(&products),
            (BigInt::from(1) << 2_000usize) + (BigInt::from(1) << 100usize) + BigInt::from(1)
        );
        assert_eq!(utilization_ratio_from_lengths(120.0, 100.0), 1.2);
        assert_eq!(utilization_ratio_from_lengths(1.0, 1e-8), 0.0);
        assert!(utilization_ratio_from_lengths(1.0, f64::NAN).is_nan());
    }

    #[test]
    fn incremental_compensated_sum_preserves_cpython_fast_path_transitions() {
        let mut direct_integer = CompensatedFloatSum::new(1e16);
        direct_integer.add_float(1.0);
        direct_integer.add_finite_integer(((1_i64 << 31) - 1) as f64);
        direct_integer.add_float(-1e16);
        assert_eq!(direct_integer.finish(), 2_147_483_649.0);

        let mut transitioned = CompensatedFloatSum::new(1e16);
        transitioned.add_float(1.0);
        assert_eq!(transitioned.transition(), 1e16);
        transitioned.add_finite_integer((1_i64 << 31) as f64);
        transitioned.add_float(-1e16);
        assert_eq!(transitioned.finish(), 2_147_483_648.0);
    }
}
