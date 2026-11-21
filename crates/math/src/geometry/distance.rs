//! 距离度量模块
//! Distance metric module
//!
//! 本模块定义了不同类型的距离度量：
//! This module defines different types of distance metrics:
//!
//! - [`Euclidean`] - 欧几里得距离（L2 范数）/ Euclidean distance (L2 norm)
//! - [`Manhattan`] - 曼哈顿距离（L1 范数）/ Manhattan distance (L1 norm)
//! - [`Chebyshev`] - 切比雪夫距离（L∞ 范数）/ Chebyshev distance (L∞ norm)
//! - [`Minkowski`] - 闵可夫斯基距离 / Minkowski distance

use crate::algebra::Field;
use num_traits::Float;

// ============================================================================
// Distance Trait - 距离度量 trait
// ============================================================================

/// Distance - 距离度量 trait
/// Distance - Distance metric trait
///
/// 定义两点之间的距离计算方法。
/// Defines the method for calculating distance between two points.
///
/// # 泛型参数 / Generic Parameters
/// - `S`: 标量类型，必须实现 `Field + Float`
/// - `S`: Scalar type, must implement `Field + Float`
pub trait Distance<S: Field + Float>: Clone {
    /// 计算两点之间的距离
    /// Calculate the distance between two points
    ///
    /// # 参数 / Parameters
    /// - `coords1`: 第一个点的坐标 / Coordinates of the first point
    /// - `coords2`: 第二个点的坐标 / Coordinates of the second point
    ///
    /// # 返回值 / Returns
    /// 两点之间的距离 / The distance between the two points
    fn distance(&self, coords1: &[S], coords2: &[S]) -> S;
}

// ============================================================================
// Euclidean Distance - 欧几里得距离
// ============================================================================

/// Euclidean - 欧几里得距离
/// Euclidean - Euclidean distance
///
/// L2 范数距离，是最常用的距离度量。
/// L2 norm distance, the most commonly used distance metric.
///
/// 公式 / Formula: `d(p, q) = √(Σᵢ(pᵢ - qᵢ)²)`
///
/// # 示例 / Examples
/// ```
/// use ospf_rust_math::geometry::distance::{Distance, Euclidean};
///
/// let euclidean = Euclidean;
/// let p = [0.0_f64, 0.0];
/// let q = [3.0, 4.0];
/// let dist = euclidean.distance(&p, &q);
/// assert!((dist - 5.0).abs() < 1e-10);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Euclidean;

impl<S: Field + Float> Distance<S> for Euclidean {
    fn distance(&self, coords1: &[S], coords2: &[S]) -> S {
        coords1
            .iter()
            .zip(coords2.iter())
            .fold(S::zero(), |acc, (&a, &b)| {
                let diff = a - b;
                acc + diff * diff
            })
            .sqrt()
    }
}

// ============================================================================
// Manhattan Distance - 曼哈顿距离
// ============================================================================

/// Manhattan - 曼哈顿距离
/// Manhattan - Manhattan distance
///
/// L1 范数距离，也称为城市街区距离。
/// L1 norm distance, also known as city block distance.
///
/// 公式 / Formula: `d(p, q) = Σᵢ|pᵢ - qᵢ|`
///
/// # 示例 / Examples
/// ```
/// use ospf_rust_math::geometry::distance::{Distance, Manhattan};
///
/// let manhattan = Manhattan;
/// let p = [0.0_f64, 0.0];
/// let q = [3.0, 4.0];
/// let dist = manhattan.distance(&p, &q);
/// assert!((dist - 7.0).abs() < 1e-10);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Manhattan;

impl<S: Field + Float> Distance<S> for Manhattan {
    fn distance(&self, coords1: &[S], coords2: &[S]) -> S {
        coords1
            .iter()
            .zip(coords2.iter())
            .fold(S::zero(), |acc, (&a, &b)| acc + (a - b).abs())
    }
}

// ============================================================================
// Chebyshev Distance - 切比雪夫距离
// ============================================================================

/// Chebyshev - 切比雪夫距离
/// Chebyshev - Chebyshev distance
///
/// L∞ 范数距离，取各坐标差的最大值。
/// L∞ norm distance, taking the maximum of coordinate differences.
///
/// 公式 / Formula: `d(p, q) = maxᵢ|pᵢ - qᵢ|`
///
/// # 示例 / Examples
/// ```
/// use ospf_rust_math::geometry::distance::{Distance, Chebyshev};
///
/// let chebyshev = Chebyshev;
/// let p = [0.0_f64, 0.0];
/// let q = [3.0, 4.0];
/// let dist = chebyshev.distance(&p, &q);
/// assert!((dist - 4.0).abs() < 1e-10);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chebyshev;

impl<S: Field + Float> Distance<S> for Chebyshev {
    fn distance(&self, coords1: &[S], coords2: &[S]) -> S {
        coords1
            .iter()
            .zip(coords2.iter())
            .fold(S::zero(), |acc, (&a, &b)| {
                let diff = (a - b).abs();
                if diff > acc { diff } else { acc }
            })
    }
}

// ============================================================================
// Minkowski Distance - 闵可夫斯基距离
// ============================================================================

/// Minkowski - 闵可夫斯基距离
/// Minkowski - Minkowski distance
///
/// Lp 范数距离，是欧几里得距离和曼哈顿距离的推广。
/// Lp norm distance, a generalization of Euclidean and Manhattan distances.
///
/// 公式 / Formula: `d(p, q) = (Σᵢ|pᵢ - qᵢ|ᵖ)^(1/p)`
///
/// 当 p = 1 时为曼哈顿距离，p = 2 时为欧几里得距离，p → ∞ 时为切比雪夫距离。
/// When p = 1, it's Manhattan distance; p = 2, it's Euclidean distance; p → ∞, it's Chebyshev distance.
///
/// # 示例 / Examples
/// ```
/// use ospf_rust_math::geometry::distance::{Distance, Minkowski};
///
/// let minkowski = Minkowski::new(2.0_f64);
/// let p = [0.0_f64, 0.0];
/// let q = [3.0, 4.0];
/// let dist = minkowski.distance(&p, &q);
/// assert!((dist - 5.0).abs() < 1e-10);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Minkowski<S: Field + Float> {
    /// 范数参数 p / Norm parameter p
    pub p: S,
}

impl<S: Field + Float> Minkowski<S> {
    /// 创建新的闵可夫斯基距离度量
    /// Create a new Minkowski distance metric
    ///
    /// # 参数 / Parameters
    /// - `p`: 范数参数，必须大于 0 / Norm parameter, must be greater than 0
    pub fn new(p: S) -> Self {
        assert!(p > S::zero(), "p must be greater than 0");
        Self { p }
    }
}

impl<S: Field + Float> Distance<S> for Minkowski<S> {
    fn distance(&self, coords1: &[S], coords2: &[S]) -> S {
        let sum = coords1
            .iter()
            .zip(coords2.iter())
            .fold(S::zero(), |acc, (&a, &b)| {
                let diff = (a - b).abs();
                acc + diff.powf(self.p)
            });
        sum.powf(S::one() / self.p)
    }
}

impl<S: Field + Float + Default> Default for Minkowski<S> {
    fn default() -> Self {
        Self::new(S::one() + S::one()) // p = 2 (Euclidean)
    }
}

// ============================================================================
// Bare geometry distance protocols - 开放几何距离协议
// ============================================================================

/// Host operations required by open-domain geometry distances.
///
/// 开放域几何距离所需的宿主操作。
///
/// The domain layer owns attribute reads, operation order, branching and the
/// Euclidean norm. The host only supplies object-member access and concrete
/// numeric slots. This keeps custom objects, NumPy arrays and host numeric
/// contexts at the protocol boundary without duplicating the distance algorithm.
pub trait BareGeometryDistanceProtocol {
    /// Identity-preserving host object. / 保留身份的宿主对象。
    type Object: Clone;
    /// Host error. / 宿主错误。
    type Error;

    /// Read a named object member. / 读取命名对象成员。
    fn member(&self, owner: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// Evaluate `left - right`. / 计算 `left - right`。
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// Evaluate `left * right`. / 计算 `left * right`。
    fn multiply(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// Evaluate `left + right`. / 计算 `left + right`。
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// Evaluate `left / right`. / 计算 `left / right`。
    fn divide(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// Evaluate `abs(value)`. / 计算 `abs(value)`。
    fn absolute(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// Evaluate `-value`. / 计算 `-value`。
    fn negate(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// Convert through the host floating-point protocol.
    ///
    /// 通过宿主浮点协议执行转换。
    fn to_f64(&self, value: &Self::Object) -> Result<f64, Self::Error>;
    /// Construct a host float through the host numeric protocol.
    ///
    /// 通过宿主数值协议构造浮点对象。
    fn from_f64(&self, value: f64) -> Result<Self::Object, Self::Error>;
    /// Construct a host integer through the host numeric protocol.
    ///
    /// 通过宿主数值协议构造整数对象。
    fn from_i64(&self, value: i64) -> Result<Self::Object, Self::Error>;
    /// Compare two host objects with `==`.
    ///
    /// 使用 `==` 比较两个宿主对象。
    fn equal(&self, left: &Self::Object, right: &Self::Object)
    -> Result<Self::Object, Self::Error>;
    /// Compare two host objects with `<=`.
    ///
    /// 使用 `<=` 比较两个宿主对象。
    fn less_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// Compare two host objects with `<`.
    ///
    /// 使用 `<` 比较两个宿主对象。
    fn less(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// Compare two host objects with `>`.
    ///
    /// 使用 `>` 比较两个宿主对象。
    fn greater(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// Apply Python truth testing to a host object.
    ///
    /// 对宿主对象执行 Python 真值判断。
    fn truthy(&self, value: &Self::Object) -> Result<bool, Self::Error>;
}

/// A double-length floating-point value. / 双倍长度浮点值。
#[derive(Clone, Copy, Debug)]
struct DoubleLength {
    high: f64,
    low: f64,
}

/// Error-free multiplication used by the compensated norm.
///
/// 补偿范数使用的无误差乘法。
fn double_length_multiply(left: f64, right: f64) -> DoubleLength {
    let high = left * right;
    let low = left.mul_add(right, -high);
    DoubleLength { high, low }
}

/// Fast compensated summation when `abs(left) >= abs(right)`.
///
/// 当 `abs(left) >= abs(right)` 时执行快速补偿求和。
fn double_length_fast_sum(left: f64, right: f64) -> DoubleLength {
    debug_assert!(left.abs() >= right.abs());
    let high = left + right;
    let low = (left - high) + right;
    DoubleLength { high, low }
}

/// Return the exponent from a positive finite `frexp` decomposition.
///
/// 返回正有限值 `frexp` 分解中的指数。
fn frexp_exponent(value: f64) -> i32 {
    debug_assert!(value.is_finite() && value > 0.0);
    let bits = value.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    if exponent != 0 {
        exponent - 1022
    } else {
        let fraction = bits & ((1_u64 << 52) - 1);
        debug_assert!(fraction != 0);
        let highest_bit = 63 - fraction.leading_zeros() as i32;
        highest_bit - 1073
    }
}

/// Construct an exact power of two in the finite or subnormal range.
///
/// 在有限或次正规范围内构造精确的二的幂。
fn power_of_two(exponent: i32) -> f64 {
    if (-1022..=1023).contains(&exponent) {
        f64::from_bits(((exponent + 1023) as u64) << 52)
    } else if (-1074..-1022).contains(&exponent) {
        f64::from_bits(1_u64 << (exponent + 1074))
    } else {
        0.0
    }
}

/// Compute a scaled Euclidean norm with the CPython `math.hypot` algorithm.
///
/// 使用 CPython `math.hypot` 算法计算缩放欧氏范数。
///
/// The implementation keeps squared intermediates below one, preserves
/// subnormals and gives infinity precedence over NaN. It is the Rust authority
/// used by the open-domain 2D, 3D and vector entry points.
pub fn stable_hypot_f64(values: &[f64]) -> f64 {
    let mut maximum = 0.0_f64;
    let mut found_nan = false;
    for value in values {
        let magnitude = value.abs();
        found_nan |= magnitude.is_nan();
        if magnitude > maximum {
            maximum = magnitude;
        }
    }

    if maximum.is_infinite() {
        return maximum;
    }
    if found_nan {
        return f64::NAN;
    }
    if maximum == 0.0 || values.len() <= 1 {
        return maximum;
    }

    let maximum_exponent = frexp_exponent(maximum);
    if maximum_exponent < -1023 {
        let scaled: Vec<f64> = values
            .iter()
            .map(|value| value.abs() / f64::MIN_POSITIVE)
            .collect();
        return f64::MIN_POSITIVE * stable_hypot_f64(&scaled);
    }

    let scale = power_of_two(-maximum_exponent);
    let mut compensated_sum = 1.0;
    let mut fraction_low = 0.0;
    let mut fraction_sum_low = 0.0;
    for value in values {
        let scaled = value.abs() * scale;
        let square = double_length_multiply(scaled, scaled);
        let sum = double_length_fast_sum(compensated_sum, square.high);
        compensated_sum = sum.high;
        fraction_low += square.low;
        fraction_sum_low += sum.low;
    }

    let mut root = (compensated_sum - 1.0 + (fraction_low + fraction_sum_low)).sqrt();
    let correction_square = double_length_multiply(-root, root);
    let corrected_sum = double_length_fast_sum(compensated_sum, correction_square.high);
    compensated_sum = corrected_sum.high;
    fraction_low += correction_square.low;
    fraction_sum_low += corrected_sum.low;
    let residual = compensated_sum - 1.0 + (fraction_low + fraction_sum_low);
    root += residual / (2.0 * root);
    root / scale
}

/// Read and subtract both 2D axes in Python expression order.
///
/// 按 Python 表达式顺序读取并相减两个二维轴。
fn two_dimensional_differences_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
) -> Result<[B::Object; 2], B::Error> {
    let first_x = backend.member(first, "x")?;
    let second_x = backend.member(second, "x")?;
    let dx = backend.subtract(&first_x, &second_x)?;
    let first_y = backend.member(first, "y")?;
    let second_y = backend.member(second, "y")?;
    let dy = backend.subtract(&first_y, &second_y)?;
    Ok([dx, dy])
}

/// Compute an open-domain 2D Euclidean distance.
///
/// 计算开放域二维欧氏距离。
///
/// Subtraction is performed through the host protocol before either difference
/// is converted to `f64`, matching `math.hypot(x1 - x2, y1 - y2)`.
pub fn bare_point_distance_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
) -> Result<f64, B::Error> {
    let [dx, dy] = two_dimensional_differences_with(backend, first, second)?;
    let dx = backend.to_f64(&dx)?;
    let dy = backend.to_f64(&dy)?;
    Ok(stable_hypot_f64(&[dx, dy]))
}

/// Compute an open-domain squared 2D Euclidean distance.
///
/// 计算开放域二维欧氏距离平方。
///
/// The output remains in the host numeric domain, preserving exact rational
/// values, Decimal context, complex arithmetic and NumPy dtypes/shapes.
pub fn bare_point_distance_squared_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
) -> Result<B::Object, B::Error> {
    let [dx, dy] = two_dimensional_differences_with(backend, first, second)?;
    let dx_squared = backend.multiply(&dx, &dx)?;
    let dy_squared = backend.multiply(&dy, &dy)?;
    backend.add(&dx_squared, &dy_squared)
}

/// Compute an open-domain 2D Manhattan distance.
///
/// 计算开放域二维曼哈顿距离。
///
/// The x absolute value is completed before the y members are read, matching
/// `abs(x1 - x2) + abs(y1 - y2)`.
pub fn bare_point_manhattan_distance_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
) -> Result<B::Object, B::Error> {
    let first_x = backend.member(first, "x")?;
    let second_x = backend.member(second, "x")?;
    let dx = backend.subtract(&first_x, &second_x)?;
    let dx_absolute = backend.absolute(&dx)?;

    let first_y = backend.member(first, "y")?;
    let second_y = backend.member(second, "y")?;
    let dy = backend.subtract(&first_y, &second_y)?;
    let dy_absolute = backend.absolute(&dy)?;
    backend.add(&dx_absolute, &dy_absolute)
}

/// Compute an open-domain 3D distance with `math.dist` conversion semantics.
///
/// 按 `math.dist` 转换语义计算开放域三维距离。
///
/// All members are read before conversion. Conversion then alternates between
/// the first and second point by axis before Rust performs subtraction and the
/// stable norm.
pub fn bare_point_distance_3d_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
) -> Result<f64, B::Error> {
    let first_x = backend.member(first, "x")?;
    let first_y = backend.member(first, "y")?;
    let first_z = backend.member(first, "z")?;
    let second_x = backend.member(second, "x")?;
    let second_y = backend.member(second, "y")?;
    let second_z = backend.member(second, "z")?;

    let dx = backend.to_f64(&first_x)? - backend.to_f64(&second_x)?;
    let dy = backend.to_f64(&first_y)? - backend.to_f64(&second_y)?;
    let dz = backend.to_f64(&first_z)? - backend.to_f64(&second_z)?;
    Ok(stable_hypot_f64(&[dx, dy, dz]))
}

/// Compute an open-domain vector magnitude.
///
/// 计算开放域向量长度。
///
/// Both members are read before conversion, matching `math.hypot(x, y)`.
pub fn bare_vector_magnitude_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    vector: &B::Object,
) -> Result<f64, B::Error> {
    let x = backend.member(vector, "x")?;
    let y = backend.member(vector, "y")?;
    let x = backend.to_f64(&x)?;
    let y = backend.to_f64(&y)?;
    Ok(stable_hypot_f64(&[x, y]))
}

/// Normalize a 2D vector with the public Python operation order.
///
/// 按公开 Python 运算顺序归一化二维向量。
pub fn bare_vector_normalize_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    vector: &B::Object,
) -> Result<[B::Object; 2], B::Error> {
    let magnitude = bare_vector_magnitude_with(backend, vector)?;
    if magnitude == 0.0 {
        return Ok([backend.from_f64(0.0)?, backend.from_f64(0.0)?]);
    }

    let divisor = backend.from_f64(magnitude)?;
    let x = backend.member(vector, "x")?;
    let x = backend.divide(&x, &divisor)?;
    let y = backend.member(vector, "y")?;
    let y = backend.divide(&y, &divisor)?;
    Ok([x, y])
}

/// Compute the 2D dot product with Python attribute and slot order.
///
/// 按 Python 属性与运算槽顺序计算二维点积。
pub fn bare_vector_dot_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    left: &B::Object,
    right: &B::Object,
) -> Result<B::Object, B::Error> {
    let left_x = backend.member(left, "x")?;
    let right_x = backend.member(right, "x")?;
    let xx = backend.multiply(&left_x, &right_x)?;
    let left_y = backend.member(left, "y")?;
    let right_y = backend.member(right, "y")?;
    let yy = backend.multiply(&left_y, &right_y)?;
    backend.add(&xx, &yy)
}

/// Compute the 2D cross product with Python attribute and slot order.
///
/// 按 Python 属性与运算槽顺序计算二维叉积。
pub fn bare_vector_cross_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    left: &B::Object,
    right: &B::Object,
) -> Result<B::Object, B::Error> {
    let left_x = backend.member(left, "x")?;
    let right_y = backend.member(right, "y")?;
    let xy = backend.multiply(&left_x, &right_y)?;
    let left_y = backend.member(left, "y")?;
    let right_x = backend.member(right, "x")?;
    let yx = backend.multiply(&left_y, &right_x)?;
    backend.subtract(&xy, &yx)
}

/// Add two 2D vectors with Python attribute and slot order.
///
/// 按 Python 属性与运算槽顺序计算二维向量加法。
pub fn bare_vector_add_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    left: &B::Object,
    right: &B::Object,
) -> Result<[B::Object; 2], B::Error> {
    let left_x = backend.member(left, "x")?;
    let right_x = backend.member(right, "x")?;
    let x = backend.add(&left_x, &right_x)?;
    let left_y = backend.member(left, "y")?;
    let right_y = backend.member(right, "y")?;
    let y = backend.add(&left_y, &right_y)?;
    Ok([x, y])
}

/// Subtract two 2D vectors with Python attribute and slot order.
///
/// 按 Python 属性与运算槽顺序计算二维向量减法。
pub fn bare_vector_subtract_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    left: &B::Object,
    right: &B::Object,
) -> Result<[B::Object; 2], B::Error> {
    let left_x = backend.member(left, "x")?;
    let right_x = backend.member(right, "x")?;
    let x = backend.subtract(&left_x, &right_x)?;
    let left_y = backend.member(left, "y")?;
    let right_y = backend.member(right, "y")?;
    let y = backend.subtract(&left_y, &right_y)?;
    Ok([x, y])
}

/// Multiply a 2D vector by a scalar with Python attribute and slot order.
///
/// 按 Python 属性与运算槽顺序计算二维向量标量乘法。
pub fn bare_vector_scale_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    vector: &B::Object,
    scalar: &B::Object,
) -> Result<[B::Object; 2], B::Error> {
    let x = backend.member(vector, "x")?;
    let x = backend.multiply(&x, scalar)?;
    let y = backend.member(vector, "y")?;
    let y = backend.multiply(&y, scalar)?;
    Ok([x, y])
}

/// Negate a 2D vector with Python attribute and slot order.
///
/// 按 Python 属性与运算槽顺序计算二维向量取反。
pub fn bare_vector_negate_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    vector: &B::Object,
) -> Result<[B::Object; 2], B::Error> {
    let x = backend.member(vector, "x")?;
    let x = backend.negate(&x)?;
    let y = backend.member(vector, "y")?;
    let y = backend.negate(&y)?;
    Ok([x, y])
}

/// Return the host numeric constant `math.pi`.
///
/// 返回宿主数值常量 `math.pi`。
fn host_pi<B: BareGeometryDistanceProtocol>(backend: &B) -> Result<B::Object, B::Error> {
    backend.from_f64(std::f64::consts::PI)
}

/// Compute a 2D bounding-box area in baseline expression order.
///
/// 按基线表达式顺序计算二维包围盒面积。
pub fn bare_box2_area_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    minimum: &B::Object,
    maximum: &B::Object,
) -> Result<B::Object, B::Error> {
    let max_x = backend.member(maximum, "x")?;
    let min_x = backend.member(minimum, "x")?;
    let dx = backend.subtract(&max_x, &min_x)?;
    let max_y = backend.member(maximum, "y")?;
    let min_y = backend.member(minimum, "y")?;
    let dy = backend.subtract(&max_y, &min_y)?;
    backend.multiply(&dx, &dy)
}

/// Compute a 2D bounding-box center in baseline expression order.
///
/// 按基线表达式顺序计算二维包围盒中心。
pub fn bare_box2_center_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    minimum: &B::Object,
    maximum: &B::Object,
) -> Result<[B::Object; 2], B::Error> {
    let divisor = backend.from_f64(2.0)?;
    let min_x = backend.member(minimum, "x")?;
    let max_x = backend.member(maximum, "x")?;
    let x_sum = backend.add(&min_x, &max_x)?;
    let x = backend.divide(&x_sum, &divisor)?;
    let min_y = backend.member(minimum, "y")?;
    let max_y = backend.member(maximum, "y")?;
    let y_sum = backend.add(&min_y, &max_y)?;
    let y = backend.divide(&y_sum, &divisor)?;
    Ok([x, y])
}

/// Check whether a point is in a 2D closed bounding box.
///
/// 判断点是否位于闭二维包围盒内。
pub fn bare_box2_contains_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    minimum: &B::Object,
    maximum: &B::Object,
    point: &B::Object,
) -> Result<B::Object, B::Error> {
    let min_x = backend.member(minimum, "x")?;
    let point_x = backend.member(point, "x")?;
    let comparison = backend.less_equal(&min_x, &point_x)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let max_x = backend.member(maximum, "x")?;
    let comparison = backend.less_equal(&point_x, &max_x)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let min_y = backend.member(minimum, "y")?;
    let point_y = backend.member(point, "y")?;
    let comparison = backend.less_equal(&min_y, &point_y)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let max_y = backend.member(maximum, "y")?;
    backend.less_equal(&point_y, &max_y)
}

/// Compute a 3D bounding-box volume in baseline expression order.
///
/// 按基线表达式顺序计算三维包围盒体积。
pub fn bare_box3_volume_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    minimum: &B::Object,
    maximum: &B::Object,
) -> Result<B::Object, B::Error> {
    let max_x = backend.member(maximum, "x")?;
    let min_x = backend.member(minimum, "x")?;
    let dx = backend.subtract(&max_x, &min_x)?;
    let max_y = backend.member(maximum, "y")?;
    let min_y = backend.member(minimum, "y")?;
    let dy = backend.subtract(&max_y, &min_y)?;
    let max_z = backend.member(maximum, "z")?;
    let min_z = backend.member(minimum, "z")?;
    let dz = backend.subtract(&max_z, &min_z)?;
    let xy = backend.multiply(&dx, &dy)?;
    backend.multiply(&xy, &dz)
}

/// Compute a 3D bounding-box center in baseline expression order.
///
/// 按基线表达式顺序计算三维包围盒中心。
pub fn bare_box3_center_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    minimum: &B::Object,
    maximum: &B::Object,
) -> Result<[B::Object; 3], B::Error> {
    let divisor = backend.from_f64(2.0)?;
    let min_x = backend.member(minimum, "x")?;
    let max_x = backend.member(maximum, "x")?;
    let x_sum = backend.add(&min_x, &max_x)?;
    let x = backend.divide(&x_sum, &divisor)?;
    let min_y = backend.member(minimum, "y")?;
    let max_y = backend.member(maximum, "y")?;
    let y_sum = backend.add(&min_y, &max_y)?;
    let y = backend.divide(&y_sum, &divisor)?;
    let min_z = backend.member(minimum, "z")?;
    let max_z = backend.member(maximum, "z")?;
    let z_sum = backend.add(&min_z, &max_z)?;
    let z = backend.divide(&z_sum, &divisor)?;
    Ok([x, y, z])
}

/// Check whether a point is in a 3D closed bounding box.
///
/// 判断点是否位于闭三维包围盒内。
pub fn bare_box3_contains_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    minimum: &B::Object,
    maximum: &B::Object,
    point: &B::Object,
) -> Result<B::Object, B::Error> {
    for axis in ["x", "y"] {
        let minimum_axis = backend.member(minimum, axis)?;
        let point_axis = backend.member(point, axis)?;
        let comparison = backend.less_equal(&minimum_axis, &point_axis)?;
        if !backend.truthy(&comparison)? {
            return Ok(comparison);
        }
        let maximum_axis = backend.member(maximum, axis)?;
        let comparison = backend.less_equal(&point_axis, &maximum_axis)?;
        if !backend.truthy(&comparison)? {
            return Ok(comparison);
        }
    }
    let minimum_z = backend.member(minimum, "z")?;
    let point_z = backend.member(point, "z")?;
    let comparison = backend.less_equal(&minimum_z, &point_z)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let maximum_z = backend.member(maximum, "z")?;
    backend.less_equal(&point_z, &maximum_z)
}

/// Compute a circle area with the baseline multiplication order.
///
/// 按基线乘法顺序计算圆面积。
pub fn bare_circle_area_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    radius: &B::Object,
) -> Result<B::Object, B::Error> {
    let pi = host_pi(backend)?;
    let pi_radius = backend.multiply(&pi, radius)?;
    backend.multiply(&pi_radius, radius)
}

/// Compute a circle circumference with the baseline multiplication order.
///
/// 按基线乘法顺序计算圆周长。
pub fn bare_circle_circumference_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    radius: &B::Object,
) -> Result<B::Object, B::Error> {
    let two = backend.from_f64(2.0)?;
    let pi = host_pi(backend)?;
    let two_pi = backend.multiply(&two, &pi)?;
    backend.multiply(&two_pi, radius)
}

/// Check whether a point is in a closed circle.
///
/// 判断点是否位于闭圆内。
pub fn bare_circle_contains_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    center: &B::Object,
    radius: &B::Object,
    point: &B::Object,
) -> Result<B::Object, B::Error> {
    let point_x = backend.member(point, "x")?;
    let center_x = backend.member(center, "x")?;
    let dx = backend.subtract(&point_x, &center_x)?;
    let point_y = backend.member(point, "y")?;
    let center_y = backend.member(center, "y")?;
    let dy = backend.subtract(&point_y, &center_y)?;
    let dx_squared = backend.multiply(&dx, &dx)?;
    let dy_squared = backend.multiply(&dy, &dy)?;
    let distance_squared = backend.add(&dx_squared, &dy_squared)?;
    let radius_squared = backend.multiply(radius, radius)?;
    backend.less_equal(&distance_squared, &radius_squared)
}

/// Compute a rectangle area in baseline expression order.
///
/// 按基线表达式顺序计算矩形面积。
pub fn bare_rectangle_area_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    width: &B::Object,
    height: &B::Object,
) -> Result<B::Object, B::Error> {
    backend.multiply(width, height)
}

/// Check whether a point is in a closed axis-aligned rectangle.
///
/// 判断点是否位于闭轴对齐矩形内。
pub fn bare_rectangle_contains_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    origin: &B::Object,
    width: &B::Object,
    height: &B::Object,
    point: &B::Object,
) -> Result<B::Object, B::Error> {
    let origin_x = backend.member(origin, "x")?;
    let point_x = backend.member(point, "x")?;
    let comparison = backend.less_equal(&origin_x, &point_x)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let upper_origin_x = backend.member(origin, "x")?;
    let max_x = backend.add(&upper_origin_x, width)?;
    let comparison = backend.less_equal(&point_x, &max_x)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let origin_y = backend.member(origin, "y")?;
    let point_y = backend.member(point, "y")?;
    let comparison = backend.less_equal(&origin_y, &point_y)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let upper_origin_y = backend.member(origin, "y")?;
    let max_y = backend.add(&upper_origin_y, height)?;
    backend.less_equal(&point_y, &max_y)
}

/// Compute a triangle area in baseline expression order.
///
/// 按基线表达式顺序计算三角形面积。
pub fn bare_triangle_area_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
    third: &B::Object,
) -> Result<B::Object, B::Error> {
    let second_x = backend.member(second, "x")?;
    let first_x = backend.member(first, "x")?;
    let x21 = backend.subtract(&second_x, &first_x)?;
    let third_y = backend.member(third, "y")?;
    let first_y = backend.member(first, "y")?;
    let y31 = backend.subtract(&third_y, &first_y)?;
    let first_product = backend.multiply(&x21, &y31)?;
    let third_x = backend.member(third, "x")?;
    let first_x = backend.member(first, "x")?;
    let x31 = backend.subtract(&third_x, &first_x)?;
    let second_y = backend.member(second, "y")?;
    let first_y = backend.member(first, "y")?;
    let y21 = backend.subtract(&second_y, &first_y)?;
    let second_product = backend.multiply(&x31, &y21)?;
    let cross = backend.subtract(&first_product, &second_product)?;
    let cross = backend.absolute(&cross)?;
    let divisor = backend.from_f64(2.0)?;
    backend.divide(&cross, &divisor)
}

/// Compute the signed triangle cross product in baseline expression order.
///
/// 按基线表达式顺序计算三角形有符号叉积。
pub fn bare_triangle_sign_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
    third: &B::Object,
) -> Result<B::Object, B::Error> {
    let first_x = backend.member(first, "x")?;
    let third_x = backend.member(third, "x")?;
    let x13 = backend.subtract(&first_x, &third_x)?;
    let second_y = backend.member(second, "y")?;
    let third_y = backend.member(third, "y")?;
    let y23 = backend.subtract(&second_y, &third_y)?;
    let first_product = backend.multiply(&x13, &y23)?;
    let second_x = backend.member(second, "x")?;
    let third_x = backend.member(third, "x")?;
    let x23 = backend.subtract(&second_x, &third_x)?;
    let first_y = backend.member(first, "y")?;
    let third_y = backend.member(third, "y")?;
    let y13 = backend.subtract(&first_y, &third_y)?;
    let second_product = backend.multiply(&x23, &y13)?;
    backend.subtract(&first_product, &second_product)
}

/// Check whether a point is in a non-degenerate triangle.
///
/// 判断点是否位于非退化三角形内。
pub fn bare_triangle_contains_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
    third: &B::Object,
    point: &B::Object,
) -> Result<bool, B::Error> {
    let area = bare_triangle_area_with(backend, first, second, third)?;
    let float_zero = backend.from_f64(0.0)?;
    let area_is_zero = backend.equal(&area, &float_zero)?;
    if backend.truthy(&area_is_zero)? {
        return Ok(false);
    }

    let first_sign = bare_triangle_sign_with(backend, point, first, second)?;
    let second_sign = bare_triangle_sign_with(backend, point, second, third)?;
    let third_sign = bare_triangle_sign_with(backend, point, third, first)?;
    let zero = backend.from_i64(0)?;
    let first_negative = backend.less(&first_sign, &zero)?;
    let has_negative = if backend.truthy(&first_negative)? {
        true
    } else {
        let second_negative = backend.less(&second_sign, &zero)?;
        if backend.truthy(&second_negative)? {
            true
        } else {
            let third_negative = backend.less(&third_sign, &zero)?;
            backend.truthy(&third_negative)?
        }
    };
    let first_positive = backend.greater(&first_sign, &zero)?;
    let has_positive = if backend.truthy(&first_positive)? {
        true
    } else {
        let second_positive = backend.greater(&second_sign, &zero)?;
        if backend.truthy(&second_positive)? {
            true
        } else {
            let third_positive = backend.greater(&third_sign, &zero)?;
            backend.truthy(&third_positive)?
        }
    };
    Ok(!(has_negative && has_positive))
}

/// Compute a quadrilateral area with the baseline shoelace expression order.
///
/// 按基线鞋带公式表达式顺序计算四边形面积。
pub fn bare_quadrilateral_area_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    first: &B::Object,
    second: &B::Object,
    third: &B::Object,
    fourth: &B::Object,
) -> Result<B::Object, B::Error> {
    let second_x = backend.member(second, "x")?;
    let first_x = backend.member(first, "x")?;
    let x21 = backend.subtract(&second_x, &first_x)?;
    let second_y = backend.member(second, "y")?;
    let first_y = backend.member(first, "y")?;
    let y21 = backend.add(&second_y, &first_y)?;
    let cross1 = backend.multiply(&x21, &y21)?;

    let third_x = backend.member(third, "x")?;
    let second_x = backend.member(second, "x")?;
    let x32 = backend.subtract(&third_x, &second_x)?;
    let third_y = backend.member(third, "y")?;
    let second_y = backend.member(second, "y")?;
    let y32 = backend.add(&third_y, &second_y)?;
    let cross2 = backend.multiply(&x32, &y32)?;

    let fourth_x = backend.member(fourth, "x")?;
    let third_x = backend.member(third, "x")?;
    let x43 = backend.subtract(&fourth_x, &third_x)?;
    let fourth_y = backend.member(fourth, "y")?;
    let third_y = backend.member(third, "y")?;
    let y43 = backend.add(&fourth_y, &third_y)?;
    let cross3 = backend.multiply(&x43, &y43)?;

    let first_x = backend.member(first, "x")?;
    let x14 = backend.subtract(&first_x, &fourth_x)?;
    let first_y = backend.member(first, "y")?;
    let y14 = backend.add(&first_y, &fourth_y)?;
    let cross4 = backend.multiply(&x14, &y14)?;
    let sum12 = backend.add(&cross1, &cross2)?;
    let sum123 = backend.add(&sum12, &cross3)?;
    let sum = backend.add(&sum123, &cross4)?;
    let sum = backend.absolute(&sum)?;
    let divisor = backend.from_f64(2.0)?;
    backend.divide(&sum, &divisor)
}

/// Multiply width, height and depth with the baseline left-to-right order.
///
/// 按基线从左到右顺序计算宽、高、深乘积。
pub fn bare_dimension_volume_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    width: &B::Object,
    height: &B::Object,
    depth: &B::Object,
) -> Result<B::Object, B::Error> {
    let width_height = backend.multiply(width, height)?;
    backend.multiply(&width_height, depth)
}

/// Compute a cylinder volume with the baseline multiplication order.
///
/// 按基线乘法顺序计算圆柱体体积。
pub fn bare_cylinder_volume_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    radius: &B::Object,
    height: &B::Object,
) -> Result<B::Object, B::Error> {
    let pi = host_pi(backend)?;
    let pi_radius = backend.multiply(&pi, radius)?;
    let pi_radius_squared = backend.multiply(&pi_radius, radius)?;
    backend.multiply(&pi_radius_squared, height)
}

/// Check a cuboid containment with a caller-supplied origin.
///
/// 使用调用方提供的原点检查点是否位于闭长方体。
pub fn bare_cuboid_contains_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    origin: &B::Object,
    width: &B::Object,
    height: &B::Object,
    depth: &B::Object,
    point: &B::Object,
) -> Result<B::Object, B::Error> {
    let origin_x = backend.member(origin, "x")?;
    let point_x = backend.member(point, "x")?;
    let comparison = backend.less_equal(&origin_x, &point_x)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let upper_origin_x = backend.member(origin, "x")?;
    let max_x = backend.add(&upper_origin_x, width)?;
    let comparison = backend.less_equal(&point_x, &max_x)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let origin_y = backend.member(origin, "y")?;
    let point_y = backend.member(point, "y")?;
    let comparison = backend.less_equal(&origin_y, &point_y)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let upper_origin_y = backend.member(origin, "y")?;
    let max_y = backend.add(&upper_origin_y, height)?;
    let comparison = backend.less_equal(&point_y, &max_y)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let origin_z = backend.member(origin, "z")?;
    let point_z = backend.member(point, "z")?;
    let comparison = backend.less_equal(&origin_z, &point_z)?;
    if !backend.truthy(&comparison)? {
        return Ok(comparison);
    }
    let upper_origin_z = backend.member(origin, "z")?;
    let max_z = backend.add(&upper_origin_z, depth)?;
    backend.less_equal(&point_z, &max_z)
}

/// Add two 3D points in baseline x, y, z order.
///
/// 按基线 x、y、z 顺序相加两个三维点。
pub fn bare_point3_add_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    left: &B::Object,
    right: &B::Object,
) -> Result<[B::Object; 3], B::Error> {
    let left_x = backend.member(left, "x")?;
    let right_x = backend.member(right, "x")?;
    let x = backend.add(&left_x, &right_x)?;
    let left_y = backend.member(left, "y")?;
    let right_y = backend.member(right, "y")?;
    let y = backend.add(&left_y, &right_y)?;
    let left_z = backend.member(left, "z")?;
    let right_z = backend.member(right, "z")?;
    let z = backend.add(&left_z, &right_z)?;
    Ok([x, y, z])
}

/// Result of projecting a point onto a finite 2D segment.
///
/// 将点投影到二维有限线段的结果。
///
/// The zero-length branch returns the original start object so Python callers
/// retain identity. / 零长度分支返回原始起点对象，以保留 Python 身份语义。
#[derive(Clone, Debug, PartialEq)]
pub enum BareProjection2<O> {
    /// The original start object used by the zero-length branch.
    /// 零长度分支使用的原始起点对象。
    Start(O),
    /// New coordinates produced by the non-degenerate branch.
    /// 非退化分支生成的新坐标。
    Coordinates([O; 2]),
}

/// Project a point onto a finite 2D segment in baseline expression order.
///
/// 按基线表达式顺序将点投影到二维有限线段。
pub fn bare_projection2_onto_line_with<B: BareGeometryDistanceProtocol>(
    backend: &B,
    point: &B::Object,
    line_start: &B::Object,
    line_end: &B::Object,
) -> Result<(BareProjection2<B::Object>, B::Object), B::Error> {
    let end_x = backend.member(line_end, "x")?;
    let start_x = backend.member(line_start, "x")?;
    let dx = backend.subtract(&end_x, &start_x)?;
    let end_y = backend.member(line_end, "y")?;
    let start_y = backend.member(line_start, "y")?;
    let dy = backend.subtract(&end_y, &start_y)?;
    let dx_squared = backend.multiply(&dx, &dx)?;
    let dy_squared = backend.multiply(&dy, &dy)?;
    let length_squared = backend.add(&dx_squared, &dy_squared)?;
    let zero = backend.from_f64(0.0)?;
    let is_zero = backend.equal(&length_squared, &zero)?;
    if backend.truthy(&is_zero)? {
        return Ok((BareProjection2::Start(line_start.clone()), zero));
    }

    let point_x = backend.member(point, "x")?;
    let start_x = backend.member(line_start, "x")?;
    let px = backend.subtract(&point_x, &start_x)?;
    let point_y = backend.member(point, "y")?;
    let start_y = backend.member(line_start, "y")?;
    let py = backend.subtract(&point_y, &start_y)?;
    let px_dx = backend.multiply(&px, &dx)?;
    let py_dy = backend.multiply(&py, &dy)?;
    let numerator = backend.add(&px_dx, &py_dy)?;
    let parameter = backend.divide(&numerator, &length_squared)?;

    let one = backend.from_f64(1.0)?;
    let below_one = backend.less(&parameter, &one)?;
    let upper = if backend.truthy(&below_one)? {
        parameter
    } else {
        one
    };
    let above_zero = backend.greater(&upper, &zero)?;
    let parameter = if backend.truthy(&above_zero)? {
        upper
    } else {
        zero
    };
    let offset_x = backend.multiply(&parameter, &dx)?;
    let start_x = backend.member(line_start, "x")?;
    let x = backend.add(&start_x, &offset_x)?;
    let offset_y = backend.multiply(&parameter, &dy)?;
    let start_y = backend.member(line_start, "y")?;
    let y = backend.add(&start_y, &offset_y)?;
    Ok((BareProjection2::Coordinates([x, y]), parameter))
}

// ============================================================================
// 测试 / Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum ProtocolValue {
        Point(&'static str, [f64; 3]),
        Axis(String, f64),
        Difference(String, f64),
        Number(f64),
    }

    #[derive(Default)]
    struct ProtocolBackend {
        calls: RefCell<Vec<String>>,
    }

    impl ProtocolBackend {
        fn call(&self, event: String) {
            self.calls.borrow_mut().push(event);
        }

        fn number(&self, value: &ProtocolValue) -> f64 {
            match value {
                ProtocolValue::Axis(_, value)
                | ProtocolValue::Difference(_, value)
                | ProtocolValue::Number(value) => *value,
                ProtocolValue::Point(_, _) => panic!("point is not numeric"),
            }
        }
    }

    impl BareGeometryDistanceProtocol for ProtocolBackend {
        type Object = ProtocolValue;
        type Error = ();

        fn member(&self, owner: &ProtocolValue, name: &str) -> Result<ProtocolValue, ()> {
            let ProtocolValue::Point(side, coordinates) = owner else {
                return Err(());
            };
            let index = match name {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                _ => return Err(()),
            };
            self.call(format!("read:{side}.{name}"));
            Ok(ProtocolValue::Axis(
                format!("{side}.{name}"),
                coordinates[index],
            ))
        }

        fn subtract(
            &self,
            left: &ProtocolValue,
            right: &ProtocolValue,
        ) -> Result<ProtocolValue, ()> {
            if matches!(left, ProtocolValue::Number(_)) || matches!(right, ProtocolValue::Number(_))
            {
                self.call("subtract".to_owned());
                return Ok(ProtocolValue::Number(
                    self.number(left) - self.number(right),
                ));
            }
            let (ProtocolValue::Axis(left_name, left), ProtocolValue::Axis(_right_name, right)) =
                (left, right)
            else {
                return Err(());
            };
            let axis = left_name.split('.').nth(1).ok_or(())?;
            self.call(format!("subtract:{axis}"));
            Ok(ProtocolValue::Difference(axis.to_owned(), left - right))
        }

        fn multiply(
            &self,
            left: &ProtocolValue,
            right: &ProtocolValue,
        ) -> Result<ProtocolValue, ()> {
            self.call("multiply".to_owned());
            Ok(ProtocolValue::Number(
                self.number(left) * self.number(right),
            ))
        }

        fn add(&self, left: &ProtocolValue, right: &ProtocolValue) -> Result<ProtocolValue, ()> {
            self.call("add".to_owned());
            Ok(ProtocolValue::Number(
                self.number(left) + self.number(right),
            ))
        }

        fn divide(&self, left: &ProtocolValue, right: &ProtocolValue) -> Result<ProtocolValue, ()> {
            self.call("divide".to_owned());
            Ok(ProtocolValue::Number(
                self.number(left) / self.number(right),
            ))
        }

        fn absolute(&self, value: &ProtocolValue) -> Result<ProtocolValue, ()> {
            self.call("absolute".to_owned());
            Ok(ProtocolValue::Number(self.number(value).abs()))
        }

        fn negate(&self, value: &ProtocolValue) -> Result<ProtocolValue, ()> {
            self.call("negate".to_owned());
            Ok(ProtocolValue::Number(-self.number(value)))
        }

        fn to_f64(&self, value: &ProtocolValue) -> Result<f64, ()> {
            let name = match value {
                ProtocolValue::Axis(name, _) | ProtocolValue::Difference(name, _) => name,
                _ => return Err(()),
            };
            self.call(format!("float:{name}"));
            Ok(self.number(value))
        }

        fn from_f64(&self, value: f64) -> Result<ProtocolValue, ()> {
            self.call("from_float".to_owned());
            Ok(ProtocolValue::Number(value))
        }

        fn from_i64(&self, value: i64) -> Result<ProtocolValue, ()> {
            self.call("from_int".to_owned());
            Ok(ProtocolValue::Number(value as f64))
        }

        fn equal(&self, left: &ProtocolValue, right: &ProtocolValue) -> Result<ProtocolValue, ()> {
            self.call("equal".to_owned());
            Ok(ProtocolValue::Number(
                (self.number(left) == self.number(right)) as u8 as f64,
            ))
        }

        fn less_equal(
            &self,
            left: &ProtocolValue,
            right: &ProtocolValue,
        ) -> Result<ProtocolValue, ()> {
            self.call("less_equal".to_owned());
            Ok(ProtocolValue::Number(
                (self.number(left) <= self.number(right)) as u8 as f64,
            ))
        }

        fn less(&self, left: &ProtocolValue, right: &ProtocolValue) -> Result<ProtocolValue, ()> {
            self.call("less".to_owned());
            Ok(ProtocolValue::Number(
                (self.number(left) < self.number(right)) as u8 as f64,
            ))
        }

        fn greater(
            &self,
            left: &ProtocolValue,
            right: &ProtocolValue,
        ) -> Result<ProtocolValue, ()> {
            self.call("greater".to_owned());
            Ok(ProtocolValue::Number(
                (self.number(left) > self.number(right)) as u8 as f64,
            ))
        }

        fn truthy(&self, value: &ProtocolValue) -> Result<bool, ()> {
            self.call("truthy".to_owned());
            Ok(self.number(value) != 0.0)
        }
    }

    fn points() -> (ProtocolValue, ProtocolValue) {
        (
            ProtocolValue::Point("a", [3.0, 4.0, 5.0]),
            ProtocolValue::Point("b", [0.0, 0.0, 0.0]),
        )
    }

    #[test]
    fn open_distance_preserves_subtract_and_conversion_order() {
        let backend = ProtocolBackend::default();
        let (first, second) = points();
        assert_eq!(bare_point_distance_with(&backend, &first, &second), Ok(5.0));
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:a.x",
                "read:b.x",
                "subtract:x",
                "read:a.y",
                "read:b.y",
                "subtract:y",
                "float:x",
                "float:y",
            ]
        );
    }

    #[test]
    fn open_squared_and_manhattan_preserve_operation_order() {
        let squared_backend = ProtocolBackend::default();
        let (first, second) = points();
        assert_eq!(
            bare_point_distance_squared_with(&squared_backend, &first, &second),
            Ok(ProtocolValue::Number(25.0))
        );
        assert_eq!(
            *squared_backend.calls.borrow(),
            [
                "read:a.x",
                "read:b.x",
                "subtract:x",
                "read:a.y",
                "read:b.y",
                "subtract:y",
                "multiply",
                "multiply",
                "add",
            ]
        );

        let manhattan_backend = ProtocolBackend::default();
        assert_eq!(
            bare_point_manhattan_distance_with(&manhattan_backend, &first, &second),
            Ok(ProtocolValue::Number(7.0))
        );
        assert_eq!(
            *manhattan_backend.calls.borrow(),
            [
                "read:a.x",
                "read:b.x",
                "subtract:x",
                "absolute",
                "read:a.y",
                "read:b.y",
                "subtract:y",
                "absolute",
                "add",
            ]
        );
    }

    #[test]
    fn open_three_dimensional_distance_preserves_math_dist_order() {
        let backend = ProtocolBackend::default();
        let (first, second) = points();
        assert_eq!(
            bare_point_distance_3d_with(&backend, &first, &second),
            Ok(stable_hypot_f64(&[3.0, 4.0, 5.0]))
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:a.x",
                "read:a.y",
                "read:a.z",
                "read:b.x",
                "read:b.y",
                "read:b.z",
                "float:a.x",
                "float:b.x",
                "float:a.y",
                "float:b.y",
                "float:a.z",
                "float:b.z",
            ]
        );
    }

    #[test]
    fn stable_hypot_handles_scaling_and_nonfinite_values() {
        assert_eq!(
            stable_hypot_f64(&[1.0e308, 1.0e308]).to_bits(),
            0x7fe9_2c80_954c_51f5
        );
        assert_eq!(
            stable_hypot_f64(&[1.0e-200, 1.0e-200]).to_bits(),
            0x1671_51f6_8876_f410
        );
        assert_eq!(
            stable_hypot_f64(&[f64::MIN_POSITIVE / 4.0, 0.0]).to_bits(),
            (f64::MIN_POSITIVE / 4.0).to_bits()
        );
        assert!(stable_hypot_f64(&[f64::INFINITY, f64::NAN]).is_infinite());
        assert!(stable_hypot_f64(&[f64::NAN, f64::INFINITY]).is_infinite());
        assert!(stable_hypot_f64(&[f64::INFINITY, f64::INFINITY]).is_infinite());

        let backend = ProtocolBackend::default();
        let first = ProtocolValue::Point("a", [f64::INFINITY, 0.0, 0.0]);
        let second = ProtocolValue::Point("b", [f64::INFINITY, 0.0, 0.0]);
        assert!(
            bare_point_distance_with(&backend, &first, &second)
                .expect("coincident infinities produce a floating-point NaN")
                .is_nan()
        );
    }

    #[test]
    fn open_vector_operations_preserve_python_slot_order() {
        let backend = ProtocolBackend::default();
        let left = ProtocolValue::Point("a", [3.0, 4.0, 0.0]);
        let right = ProtocolValue::Point("b", [0.0, 0.0, 0.0]);

        assert_eq!(
            bare_vector_normalize_with(&backend, &left),
            Ok([ProtocolValue::Number(0.6), ProtocolValue::Number(0.8)])
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:a.x",
                "read:a.y",
                "float:a.x",
                "float:a.y",
                "from_float",
                "read:a.x",
                "divide",
                "read:a.y",
                "divide",
            ]
        );

        backend.calls.borrow_mut().clear();
        assert_eq!(
            bare_vector_dot_with(&backend, &left, &right),
            Ok(ProtocolValue::Number(0.0))
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:a.x", "read:b.x", "multiply", "read:a.y", "read:b.y", "multiply", "add",
            ]
        );

        backend.calls.borrow_mut().clear();
        assert_eq!(
            bare_vector_cross_with(&backend, &left, &right),
            Ok(ProtocolValue::Number(0.0))
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:a.x", "read:b.y", "multiply", "read:a.y", "read:b.x", "multiply", "subtract",
            ]
        );

        backend.calls.borrow_mut().clear();
        assert_eq!(
            bare_vector_add_with(&backend, &left, &right),
            Ok([ProtocolValue::Number(3.0), ProtocolValue::Number(4.0)])
        );
        assert_eq!(
            *backend.calls.borrow(),
            ["read:a.x", "read:b.x", "add", "read:a.y", "read:b.y", "add",]
        );

        backend.calls.borrow_mut().clear();
        assert_eq!(
            bare_vector_subtract_with(&backend, &left, &right),
            Ok([
                ProtocolValue::Difference("x".to_owned(), 3.0),
                ProtocolValue::Difference("y".to_owned(), 4.0)
            ])
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:a.x",
                "read:b.x",
                "subtract:x",
                "read:a.y",
                "read:b.y",
                "subtract:y",
            ]
        );

        backend.calls.borrow_mut().clear();
        assert_eq!(
            bare_vector_scale_with(&backend, &left, &ProtocolValue::Number(2.0),),
            Ok([ProtocolValue::Number(6.0), ProtocolValue::Number(8.0)])
        );
        assert_eq!(
            *backend.calls.borrow(),
            ["read:a.x", "multiply", "read:a.y", "multiply",]
        );

        backend.calls.borrow_mut().clear();
        assert_eq!(
            bare_vector_negate_with(&backend, &left),
            Ok([ProtocolValue::Number(-3.0), ProtocolValue::Number(-4.0)])
        );
        assert_eq!(
            *backend.calls.borrow(),
            ["read:a.x", "negate", "read:a.y", "negate"]
        );
    }

    #[test]
    fn open_rectangle_and_cuboid_repeat_origin_reads_for_chained_bounds() {
        let backend = ProtocolBackend::default();
        let origin = ProtocolValue::Point("o", [0.0, 0.0, 0.0]);
        let point = ProtocolValue::Point("p", [0.5, 0.5, 0.5]);
        let one = ProtocolValue::Number(1.0);

        assert_eq!(
            bare_rectangle_contains_with(&backend, &origin, &one, &one, &point),
            Ok(ProtocolValue::Number(1.0))
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:o.x",
                "read:p.x",
                "less_equal",
                "truthy",
                "read:o.x",
                "add",
                "less_equal",
                "truthy",
                "read:o.y",
                "read:p.y",
                "less_equal",
                "truthy",
                "read:o.y",
                "add",
                "less_equal",
            ]
        );

        backend.calls.borrow_mut().clear();
        assert_eq!(
            bare_cuboid_contains_with(&backend, &origin, &one, &one, &one, &point),
            Ok(ProtocolValue::Number(1.0))
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:o.x",
                "read:p.x",
                "less_equal",
                "truthy",
                "read:o.x",
                "add",
                "less_equal",
                "truthy",
                "read:o.y",
                "read:p.y",
                "less_equal",
                "truthy",
                "read:o.y",
                "add",
                "less_equal",
                "truthy",
                "read:o.z",
                "read:p.z",
                "less_equal",
                "truthy",
                "read:o.z",
                "add",
                "less_equal",
            ]
        );
    }

    #[test]
    fn open_three_dimensional_box_contains_checks_axes_in_order() {
        let backend = ProtocolBackend::default();
        let minimum = ProtocolValue::Point("min", [0.0, 0.0, 0.0]);
        let maximum = ProtocolValue::Point("max", [2.0, 2.0, 2.0]);
        let point = ProtocolValue::Point("p", [1.0, 1.0, 1.0]);

        assert_eq!(
            bare_box3_contains_with(&backend, &minimum, &maximum, &point),
            Ok(ProtocolValue::Number(1.0))
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:min.x",
                "read:p.x",
                "less_equal",
                "truthy",
                "read:max.x",
                "less_equal",
                "truthy",
                "read:min.y",
                "read:p.y",
                "less_equal",
                "truthy",
                "read:max.y",
                "less_equal",
                "truthy",
                "read:min.z",
                "read:p.z",
                "less_equal",
                "truthy",
                "read:max.z",
                "less_equal",
            ]
        );
    }

    #[test]
    fn open_triangle_sign_and_contains_preserve_branch_order() {
        let backend = ProtocolBackend::default();
        let point = ProtocolValue::Point("p", [1.0, 1.0, 0.0]);
        let first = ProtocolValue::Point("a", [0.0, 0.0, 0.0]);
        let second = ProtocolValue::Point("b", [2.0, 0.0, 0.0]);
        let third = ProtocolValue::Point("c", [0.0, 2.0, 0.0]);

        assert_eq!(
            bare_triangle_sign_with(&backend, &point, &first, &second),
            Ok(ProtocolValue::Number(2.0))
        );
        assert_eq!(
            *backend.calls.borrow(),
            [
                "read:p.x",
                "read:b.x",
                "subtract:x",
                "read:a.y",
                "read:b.y",
                "subtract:y",
                "multiply",
                "read:a.x",
                "read:b.x",
                "subtract:x",
                "read:p.y",
                "read:b.y",
                "subtract:y",
                "multiply",
                "subtract",
            ]
        );

        backend.calls.borrow_mut().clear();
        assert_eq!(
            bare_triangle_contains_with(&backend, &first, &second, &third, &point),
            Ok(true)
        );
        assert!(backend.calls.borrow().iter().any(|call| call == "from_int"));

        backend.calls.borrow_mut().clear();
        let collinear = ProtocolValue::Point("d", [1.0, 0.0, 0.0]);
        assert_eq!(
            bare_triangle_contains_with(&backend, &first, &second, &collinear, &point),
            Ok(false)
        );
        assert!(!backend.calls.borrow().iter().any(|call| call == "from_int"));
    }

    #[test]
    fn test_euclidean_distance() {
        let euclidean = Euclidean;

        // 测试 2D / Test 2D
        let p = [0.0_f64, 0.0];
        let q = [3.0, 4.0];
        assert!((euclidean.distance(&p, &q) - 5.0).abs() < 1e-10);

        // 测试 3D / Test 3D
        let p3 = [0.0_f64, 0.0, 0.0];
        let q3 = [1.0, 2.0, 2.0];
        assert!((euclidean.distance(&p3, &q3) - 3.0).abs() < 1e-10);

        // 测试相同点 / Test same point
        assert!(euclidean.distance(&p, &p).abs() < 1e-10);
    }

    #[test]
    fn test_manhattan_distance() {
        let manhattan = Manhattan;

        let p = [0.0_f64, 0.0];
        let q = [3.0, 4.0];
        assert!((manhattan.distance(&p, &q) - 7.0).abs() < 1e-10);

        // 测试 3D / Test 3D
        let p3 = [0.0_f64, 0.0, 0.0];
        let q3 = [1.0, 2.0, 2.0];
        assert!((manhattan.distance(&p3, &q3) - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_chebyshev_distance() {
        let chebyshev = Chebyshev;

        let p = [0.0_f64, 0.0];
        let q = [3.0, 4.0];
        assert!((chebyshev.distance(&p, &q) - 4.0).abs() < 1e-10);

        // 测试 3D / Test 3D
        let p3 = [0.0_f64, 0.0, 0.0];
        let q3 = [1.0, 5.0, 2.0];
        assert!((chebyshev.distance(&p3, &q3) - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_minkowski_distance() {
        // p = 1 (Manhattan) / p = 1 (Manhattan)
        let minkowski1 = Minkowski::new(1.0_f64);
        let p = [0.0_f64, 0.0];
        let q = [3.0, 4.0];
        assert!((minkowski1.distance(&p, &q) - 7.0).abs() < 1e-10);

        // p = 2 (Euclidean) / p = 2 (Euclidean)
        let minkowski2 = Minkowski::new(2.0_f64);
        assert!((minkowski2.distance(&p, &q) - 5.0).abs() < 1e-10);

        // p = 3 / p = 3
        let minkowski3 = Minkowski::new(3.0_f64);
        let dist = minkowski3.distance(&p, &q);
        // (3^3 + 4^3)^(1/3) = (27 + 64)^(1/3) = 91^(1/3) ≈ 4.498
        assert!((dist - 4.497941445).abs() < 1e-6);
    }

    #[test]
    fn test_distance_trait() {
        fn compute_distance<D: Distance<f64>>(metric: &D, p: &[f64], q: &[f64]) -> f64 {
            metric.distance(p, q)
        }

        let p = [0.0_f64, 0.0];
        let q = [3.0, 4.0];

        assert!((compute_distance(&Euclidean, &p, &q) - 5.0).abs() < 1e-10);
        assert!((compute_distance(&Manhattan, &p, &q) - 7.0).abs() < 1e-10);
        assert!((compute_distance(&Chebyshev, &p, &q) - 4.0).abs() < 1e-10);
    }
}
