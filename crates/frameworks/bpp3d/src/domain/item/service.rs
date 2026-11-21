//! 货物领域服务 / Item domain services

use std::ops::Add;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use thiserror::Error;

/// 货物数值错误 / Item numeric errors
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ItemNumericError {
    /// 数量无法转换为有限 float64 / Quantity cannot be converted to a finite float64
    #[error("int too large to convert to float")]
    QuantityOutOfFloatRange,
    /// 整数除法结果无法表示为有限 float64 / Integer division result cannot be represented as a finite float64
    #[error("integer division result too large for a float")]
    IntegerDivisionOutOfFloatRange,
}

/// 三边尺寸快照 / Three-dimensional dimension snapshot
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemDimensions {
    /// 宽度 / Width
    pub width: f64,
    /// 高度 / Height
    pub height: f64,
    /// 深度 / Depth
    pub depth: f64,
}

impl ItemDimensions {
    /// 创建尺寸快照 / Create a dimension snapshot
    pub fn new(width: f64, height: f64, depth: f64) -> Self {
        Self {
            width,
            height,
            depth,
        }
    }
}

/// 货物高度组合器 / Item height combinator
///
/// 保留旧 Python 入口的比较顺序与剩余高度截断语义。
/// Retains the legacy Python comparison order and remaining-height clamping semantics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemHeightCombinator {
    /// 容器高度 / Container height
    pub container_height: f64,
    /// 高度容差 / Height tolerance
    pub tolerance: f64,
}

impl Default for ItemHeightCombinator {
    fn default() -> Self {
        Self::new(0.0, 1e-6)
    }
}

impl ItemHeightCombinator {
    /// 创建高度组合器 / Create a height combinator
    pub fn new(container_height: f64, tolerance: f64) -> Self {
        Self {
            container_height,
            tolerance,
        }
    }

    /// 判断高度是否适配 / Check whether a height fits
    pub fn fits_height(&self, item_height: f64) -> bool {
        item_height <= self.container_height + self.tolerance
    }

    /// 计算截断后的剩余高度 / Compute clamped remaining height
    pub fn remaining_height(&self, used_height: f64) -> f64 {
        let remaining = self.container_height - used_height;
        if remaining.is_nan() || remaining <= 0.0 {
            0.0
        } else {
            remaining
        }
    }
}

/// 货物合并器 / Item merger
///
/// 合并条件沿用三个轴向上严格小于阈值的要求。
/// The merge condition retains the strict-less-than threshold on all three axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemMerger {
    /// 合并阈值 / Merge threshold
    pub merge_threshold: f64,
}

impl Default for ItemMerger {
    fn default() -> Self {
        Self::new(1e-6)
    }
}

impl ItemMerger {
    /// 创建货物合并器 / Create an item merger
    pub fn new(merge_threshold: f64) -> Self {
        Self { merge_threshold }
    }

    /// 判断三边尺寸是否可合并 / Check whether dimensions can merge
    pub fn can_merge(&self, item_a: ItemDimensions, item_b: ItemDimensions) -> bool {
        (item_a.width - item_b.width).abs() < self.merge_threshold
            && (item_a.height - item_b.height).abs() < self.merge_threshold
            && (item_a.depth - item_b.depth).abs() < self.merge_threshold
    }

    /// 合并数量 / Merge quantities
    pub fn merge_quantity<Q>(&self, quantity_a: Q, quantity_b: Q) -> Q
    where
        Q: Add<Output = Q>,
    {
        quantity_a + quantity_b
    }
}

/// 装载顺序计算器 / Loading order calculator
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadingOrderCalculator {
    /// 优先装载大物品 / Prioritize large items
    pub prioritize_large: bool,
}

impl Default for LoadingOrderCalculator {
    fn default() -> Self {
        Self::new(true)
    }
}

impl LoadingOrderCalculator {
    /// 创建装载顺序计算器 / Create a loading-order calculator
    pub fn new(prioritize_large: bool) -> Self {
        Self { prioritize_large }
    }

    /// 计算排序键 / Compute the sort key
    pub fn get_sort_key(&self, width: f64, height: f64, depth: f64) -> f64 {
        let volume = width * height * depth;
        if self.prioritize_large {
            -volume
        } else {
            volume
        }
    }
}

/// 裸 float 货物几何 / Bare-float item geometry
///
/// 公式顺序与 Python 公开入口一致，包括圆柱半径平方的幂运算。
/// Formula order matches the Python public entries, including the cylinder radius power operation.
pub struct BareItemGeometry;

impl BareItemGeometry {
    /// 计算长方体体积 / Compute cuboid volume
    pub fn cuboid_volume(width: f64, height: f64, depth: f64) -> f64 {
        width * height * depth
    }

    /// 计算带任意精度数量的长方体总体积 / Compute cuboid total volume with arbitrary-precision quantity
    ///
    /// 先计算单件体积，再按 CPython 的 `float * int` 转换和乘法语义处理数量。
    /// Compute the unit volume first, then apply CPython `float * int` conversion and multiplication semantics.
    pub fn cuboid_total_volume(
        width: f64,
        height: f64,
        depth: f64,
        quantity: &BigInt,
    ) -> Result<f64, ItemNumericError> {
        let volume = Self::cuboid_volume(width, height, depth);
        let quantity = bigint_to_float_multiplicand(quantity)?;
        Ok(volume * quantity)
    }

    /// 计算圆柱直径 / Compute cylinder diameter
    pub fn cylinder_diameter(radius: f64) -> f64 {
        2.0 * radius
    }

    /// 计算圆柱体积 / Compute cylinder volume
    pub fn cylinder_volume(radius: f64, height: f64) -> f64 {
        std::f64::consts::PI * radius.powf(2.0) * height
    }
}

/// 裸整数派生指标 / Bare integer-derived metrics
pub struct BareItemMetrics;

impl BareItemMetrics {
    /// 计算任意精度整数剩余量 / Compute arbitrary-precision integer remainder
    pub fn remaining(total: &BigInt, used: &BigInt) -> BigInt {
        total - used
    }

    /// 按 CPython 整数真除法语义计算比例 / Compute a ratio with CPython integer true-division semantics
    ///
    /// 零分母返回正零。非零分母使用精确有理数后再舍入到 `f64`，避免先把两个超长
    /// 整数分别转为浮点而造成错误溢出或双重舍入。
    /// A zero denominator returns positive zero. A nonzero denominator is converted from an exact
    /// rational to `f64`, avoiding false overflow and double rounding from separate operand casts.
    pub fn exact_integer_ratio(
        numerator: &BigInt,
        denominator: &BigInt,
    ) -> Result<f64, ItemNumericError> {
        if denominator.is_zero() {
            return Ok(0.0);
        }

        let negative = numerator.is_negative() != denominator.is_negative();
        let quotient = BigRational::new(numerator.clone(), denominator.clone());
        let value = quotient
            .to_f64()
            .filter(|value| value.is_finite())
            .ok_or(ItemNumericError::IntegerDivisionOutOfFloatRange)?;
        if value == 0.0 && negative {
            Ok(-0.0)
        } else {
            Ok(value)
        }
    }

    /// 计算整数数量与浮点因子的乘积 / Compute an integer quantity times a floating-point factor
    pub fn integer_float_product(quantity: &BigInt, factor: f64) -> Result<f64, ItemNumericError> {
        Ok(bigint_to_float_multiplicand(quantity)? * factor)
    }
}

fn bigint_to_float_multiplicand(value: &BigInt) -> Result<f64, ItemNumericError> {
    value
        .to_f64()
        .filter(|value| value.is_finite())
        .ok_or(ItemNumericError::QuantityOutOfFloatRange)
}

/// 裸投影几何指标 / Bare projection geometry metrics
///
/// 保留 Python 公开入口的运算顺序和 IEEE 特殊值传播。
/// Retains the operation order and IEEE special-value propagation of the public Python entries.
pub struct BareProjectionGeometry;

impl BareProjectionGeometry {
    /// 计算保守半径安全裕度 / Compute conservative-radius safety margin
    pub fn radius_safety_margin(envelope_radius: f64, radius: f64) -> f64 {
        envelope_radius - radius
    }

    /// 计算水平圆柱支撑覆盖面积 / Compute horizontal-cylinder support coverage area
    pub fn horizontal_cylinder_support_area(radius: f64, length: f64) -> f64 {
        2.0 * radius * length
    }

    /// 计算矩形投影面积 / Compute rectangular projection area
    pub fn rectangle_area(width: f64, height: f64) -> f64 {
        width * height
    }

    /// 计算投影中心坐标 / Compute a projection center coordinate
    pub fn projection_center(offset: f64, dimension: f64) -> f64 {
        offset + dimension / 2.0
    }

    /// 计算连续半径范围 / Compute a continuous-radius range
    pub fn radius_range(lower: f64, upper: f64) -> f64 {
        upper - lower
    }
}

/// 裸影子价格查找 / Bare shadow-price lookup
pub struct BareShadowPriceMetrics;

impl BareShadowPriceMetrics {
    /// 返回第一个匹配价格，缺失时返回正零 / Return the first matching price, or positive zero when absent
    pub fn get_price(prices: &[(String, f64)], name: &str) -> f64 {
        prices
            .iter()
            .find_map(|(key, price)| (key == name).then_some(*price))
            .unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_combinator_preserves_tolerance_and_clamping() {
        let combinator = ItemHeightCombinator::new(10.0, 1e-6);
        assert!(combinator.fits_height(10.0 + 1e-6));
        assert!(!combinator.fits_height(10.0 + 2e-6));
        assert_eq!(combinator.remaining_height(3.0), 7.0);
        assert_eq!(combinator.remaining_height(10.0), 0.0);
        assert_eq!(combinator.remaining_height(15.0), 0.0);
        assert_eq!(combinator.remaining_height(f64::NAN), 0.0);
    }

    #[test]
    fn merger_uses_strict_threshold_on_every_axis() {
        let merger = ItemMerger::new(0.5);
        let base = ItemDimensions::new(1.0, 2.0, 3.0);
        assert!(merger.can_merge(base, ItemDimensions::new(1.49, 2.49, 3.49)));
        assert!(!merger.can_merge(base, ItemDimensions::new(1.5, 2.0, 3.0)));
        assert!(!merger.can_merge(base, ItemDimensions::new(1.0, 2.5, 3.0)));
        assert!(!merger.can_merge(base, ItemDimensions::new(1.0, 2.0, 3.5)));
        assert_eq!(merger.merge_quantity(5_i64, 3_i64), 8_i64);
    }

    #[test]
    fn loading_order_key_matches_large_and_small_priority() {
        assert_eq!(
            LoadingOrderCalculator::new(true).get_sort_key(2.0, 3.0, 4.0),
            -24.0
        );
        assert_eq!(
            LoadingOrderCalculator::new(false).get_sort_key(2.0, 3.0, 4.0),
            24.0
        );
    }

    #[test]
    fn bare_geometry_retains_legacy_formula_order() {
        assert_eq!(BareItemGeometry::cuboid_volume(2.0, 3.0, 4.0), 24.0);
        assert_eq!(BareItemGeometry::cylinder_diameter(5.0), 10.0);
        assert_eq!(
            BareItemGeometry::cylinder_volume(5.0, 10.0),
            std::f64::consts::PI * 5.0_f64.powf(2.0) * 10.0
        );
        assert!(BareItemGeometry::cylinder_volume(f64::NAN, 1.0).is_nan());
    }

    #[test]
    fn cuboid_total_volume_matches_cpython_float_int_boundary() {
        let maximum = (BigInt::from(1) << 1024usize) - (BigInt::from(1) << 971usize);
        let overflow_threshold = maximum.clone() + (BigInt::from(1) << 970usize);
        let largest_rounding_input = overflow_threshold.clone() - BigInt::from(1);

        assert_eq!(
            BareItemGeometry::cuboid_total_volume(1.0, 1.0, 1.0, &largest_rounding_input),
            Ok(f64::MAX)
        );
        assert_eq!(
            BareItemGeometry::cuboid_total_volume(1.0, 1.0, 1.0, &overflow_threshold),
            Err(ItemNumericError::QuantityOutOfFloatRange)
        );
        assert_eq!(
            BareItemGeometry::cuboid_total_volume(f64::NAN, 1.0, 1.0, &overflow_threshold),
            Err(ItemNumericError::QuantityOutOfFloatRange)
        );
        assert_eq!(
            BareItemGeometry::cuboid_total_volume(-0.0, 1.0, 1.0, &BigInt::from(-1)),
            Ok(0.0)
        );
    }

    #[test]
    fn bare_item_metrics_retain_cpython_integer_division_semantics() {
        let huge = (BigInt::from(1) << 2_000usize) + BigInt::from(123);
        let overflow_numerator = BigInt::from(1) << 2_000usize;
        assert_eq!(BareItemMetrics::exact_integer_ratio(&huge, &huge), Ok(1.0));
        assert_eq!(
            BareItemMetrics::exact_integer_ratio(&BigInt::from(0), &BigInt::from(-1)),
            Ok(-0.0)
        );
        assert_eq!(
            BareItemMetrics::exact_integer_ratio(&BigInt::from(1), &BigInt::from(0)),
            Ok(0.0)
        );
        assert_eq!(
            BareItemMetrics::exact_integer_ratio(&overflow_numerator, &BigInt::from(1)),
            Err(ItemNumericError::IntegerDivisionOutOfFloatRange)
        );
        assert_eq!(
            BareItemMetrics::exact_integer_ratio(&BigInt::from(-1), &overflow_numerator),
            Ok(-0.0)
        );
        assert_eq!(
            BareItemMetrics::integer_float_product(&BigInt::from(3), 2.5),
            Ok(7.5)
        );
        assert_eq!(
            BareItemMetrics::integer_float_product(&overflow_numerator, 0.0),
            Err(ItemNumericError::QuantityOutOfFloatRange)
        );
    }

    #[test]
    fn bare_projection_geometry_retains_operation_order_and_ieee_values() {
        assert_eq!(BareProjectionGeometry::radius_safety_margin(5.5, 5.0), 0.5);
        assert_eq!(
            BareProjectionGeometry::horizontal_cylinder_support_area(3.0, 10.0),
            60.0
        );
        assert_eq!(BareProjectionGeometry::rectangle_area(3.0, 4.0), 12.0);
        assert_eq!(BareProjectionGeometry::projection_center(5.0, 10.0), 10.0);
        assert_eq!(BareProjectionGeometry::radius_range(2.0, 8.0), 6.0);

        let negative_zero = BareProjectionGeometry::radius_safety_margin(-0.0, 0.0);
        assert!(negative_zero == 0.0 && negative_zero.is_sign_negative());
        assert!(
            BareProjectionGeometry::horizontal_cylinder_support_area(f64::INFINITY, 0.0).is_nan()
        );
        assert!(BareProjectionGeometry::projection_center(f64::INFINITY, 2.0).is_infinite());
        assert!(BareProjectionGeometry::radius_range(f64::NAN, 1.0).is_nan());
    }

    #[test]
    fn bare_shadow_price_lookup_preserves_first_match_and_zero_fallback() {
        let prices = vec![
            ("item".to_owned(), -0.0),
            ("item".to_owned(), 2.0),
            ("other".to_owned(), 3.0),
        ];
        let first = BareShadowPriceMetrics::get_price(&prices, "item");
        assert!(first == 0.0 && first.is_sign_negative());
        assert_eq!(BareShadowPriceMetrics::get_price(&prices, "other"), 3.0);
        assert_eq!(BareShadowPriceMetrics::get_price(&prices, "missing"), 0.0);
    }
}
