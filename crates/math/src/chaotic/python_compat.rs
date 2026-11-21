//! Python 混沌合同的兼容入口。 / Compatibility entries for Python chaotic contracts.
//!
//! These operations reuse the existing chaotic domain where the formulas agree. Where the
//! upstream same-name model has a different mathematical meaning, the operation names the
//! shipped Python formula explicitly instead of changing the same-name model in place.
//! 公式一致时复用既有领域实现；同名模型语义不同时，入口显式命名 Python 已发布公式，
//! 不原地改变同名模型。

use std::fmt::{Display, Formatter};

use crate::chaotic::ArnoldTongue;

use super::helpers::default_float;

/// Python 标量混沌入口的数学域或溢出错误。 /
/// Math-domain or overflow error from a Python scalar chaotic entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarChaosError {
    /// 输入超出有限数学域。 / The input is outside a finite mathematical domain.
    MathDomain,
    /// 有限计算超出浮点范围。 / A finite calculation exceeds the floating-point range.
    Overflow,
}

impl Display for ScalarChaosError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MathDomain => formatter.write_str("math domain error"),
            Self::Overflow => formatter.write_str("math range error"),
        }
    }
}

impl std::error::Error for ScalarChaosError {}

/// Python 合同入口的返回类型。 / Return type of a Python-contract entry.
pub type ScalarChaosResult<T> = std::result::Result<T, ScalarChaosError>;

point3_system!(
    /// 保留 Python `BoualiAttractor` 运算顺序的三维系统入口。
    /// Three-dimensional entry preserving the Python `BoualiAttractor` operation order.
    PythonBoualiAttractor,
    /// Python `BoualiAttractor` 序列生成器。
    /// Python `BoualiAttractor` sequence generator.
    PythonBoualiAttractorGenerator,
    [a, b, dt],
    |system, state| {
        let one = default_float::<S>(1.0, "1.0 must be representable");
        let two = default_float::<S>(2.0, "2.0 must be representable");
        let four = default_float::<S>(4.0, "4.0 must be representable");
        let one_point_five = default_float::<S>(1.5, "1.5 must be representable");
        let zero_point_zero_five =
            default_float::<S>(0.05, "0.05 must be representable");
        let dx = state.x() * (four - state.y()) + system.a * state.z();
        // NumPy scalar `x ** 2` uses its power kernel, which can round
        // differently from `x * x`.
        let dy = -state.y() * (one - state.x().powf(two));
        let dz =
            -state.x() * (one_point_five - system.b * state.z()) - zero_point_zero_five * state.z();
        crate::geometry::Point3::new(
            state.x() + system.dt * dx,
            state.y() + system.dt * dy,
            state.z() + system.dt * dz,
        )
    }
);

point3_system!(
    /// 保留 Python `ShimizuMoriokaAttractor` 运算顺序的三维系统入口。
    /// Three-dimensional entry preserving the Python `ShimizuMoriokaAttractor` operation order.
    PythonShimizuMoriokaAttractor,
    /// Python `ShimizuMoriokaAttractor` 序列生成器。
    /// Python `ShimizuMoriokaAttractor` sequence generator.
    PythonShimizuMoriokaAttractorGenerator,
    [a, b, dt],
    |system, state| {
        let dx = state.y();
        let dy = state.x() - system.a * state.y() - state.x() * state.z();
        let dz = -system.b * state.z() + state.x() * state.x();
        crate::geometry::Point3::new(
            state.x() + system.dt * dx,
            state.y() + system.dt * dy,
            state.z() + system.dt * dz,
        )
    }
);

point3_system!(
    /// 保留 Python `GenesioTesiAttractor` 运算顺序的三维系统入口。
    /// Three-dimensional entry preserving the Python `GenesioTesiAttractor` operation order.
    PythonGenesioTesiAttractor,
    /// Python `GenesioTesiAttractor` 序列生成器。
    /// Python `GenesioTesiAttractor` sequence generator.
    PythonGenesioTesiAttractorGenerator,
    [a, b, c, dt],
    |system, state| {
        let dx = state.y();
        let dy = state.z();
        let dz = -system.c * state.z() - system.b * state.y() - system.a * state.x()
            + state.x() * state.x();
        crate::geometry::Point3::new(
            state.x() + system.dt * dx,
            state.y() + system.dt * dy,
            state.z() + system.dt * dz,
        )
    }
);

point3_system!(
    /// 保留 Python `HindmarshRoseModel` 运算顺序的三维系统入口。
    /// Three-dimensional entry preserving the Python `HindmarshRoseModel` operation order.
    PythonHindmarshRoseModel,
    /// Python `HindmarshRoseModel` 序列生成器。
    /// Python `HindmarshRoseModel` sequence generator.
    PythonHindmarshRoseModelGenerator,
    [a, b, c, d, r, s, x0, i, dt],
    |system, state| {
        let dx = state.y()
            - system.a * state.x() * state.x() * state.x()
            + system.b * state.x() * state.x()
            - state.z()
            + system.i;
        let dy = system.c - system.d * state.x() * state.x() - state.y();
        let dz = system.r * (system.s * (state.x() - system.x0) - state.z());
        crate::geometry::Point3::new(
            state.x() + system.dt * dx,
            state.y() + system.dt * dy,
            state.z() + system.dt * dz,
        )
    }
);

point3_system!(
    /// 保留 Python `LorenzSystem` 运算顺序的三维系统入口。
    /// Three-dimensional entry preserving the Python `LorenzSystem` operation order.
    PythonLorenzSystem,
    /// Python `LorenzSystem` 序列生成器。
    /// Python `LorenzSystem` sequence generator.
    PythonLorenzSystemGenerator,
    [sigma, rho, beta, dt],
    |system, state| {
        let dx = system.sigma * (state.y() - state.x());
        let dy = system.rho * state.x() - state.y() - state.x() * state.z();
        let dz = state.x() * state.y() - system.beta * state.z();
        crate::geometry::Point3::new(
            state.x() + system.dt * dx,
            state.y() + system.dt * dy,
            state.z() + system.dt * dz,
        )
    }
);

/// 执行 Python `CircleMap` 的非取模圆映射。 /
/// Execute the Python `CircleMap` circle map without modular reduction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PythonCircleMap {
    omega: f64,
    k: f64,
}

impl PythonCircleMap {
    /// 使用显式参数创建入口。 / Create the entry with explicit parameters.
    pub fn new(omega: f64, k: f64) -> Self {
        Self { omega, k }
    }

    /// 以 Arnold 舌公式执行一步。 / Execute one step using the Arnold-tongue formula.
    pub fn step(&self, value: f64) -> ScalarChaosResult<f64> {
        python_sine_step(std::f64::consts::TAU * value, || {
            ArnoldTongue::new(self.omega, self.k).step(value)
        })
    }
}

/// 执行 Python `ChebyshevMap` 的显式阶数公式。 /
/// Execute the Python `ChebyshevMap` formula with an explicit degree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PythonChebyshevMap {
    degree: f64,
}

impl PythonChebyshevMap {
    /// 从已经按 Python `int × float` 语义转换的阶数创建入口。 /
    /// Create the entry from a degree already converted using Python `int × float` semantics.
    pub fn new(degree: f64) -> Self {
        Self { degree }
    }

    /// 执行 `cos(n * acos(x))` 一步并返回 Python 数学错误。 /
    /// Execute one `cos(n * acos(x))` step and return Python math errors.
    pub fn step(&self, value: f64) -> ScalarChaosResult<f64> {
        if value.is_infinite() || value < -1.0 || value > 1.0 {
            return Err(ScalarChaosError::MathDomain);
        }
        let angle = self.degree * value.acos();
        if self.degree.is_infinite() && !value.is_nan() {
            return Err(ScalarChaosError::MathDomain);
        }
        Ok(angle.cos())
    }
}

/// 执行 Python `ExponentialMap` 的种群指数映射。 /
/// Execute the Python `ExponentialMap` population exponential map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PythonExponentialMap {
    r: f64,
}

impl PythonExponentialMap {
    /// 使用显式增长率创建入口。 / Create the entry with an explicit growth rate.
    pub fn new(r: f64) -> Self {
        Self { r }
    }

    /// 执行 `x * exp(r * (1 - x))` 一步并返回 Python 数学错误。 /
    /// Execute one `x * exp(r * (1 - x))` step and return Python math errors.
    pub fn step(&self, value: f64) -> ScalarChaosResult<f64> {
        let exponent = self.r * (1.0 - value);
        if exponent.is_finite() && exponent > 709.782_712_893_384 {
            return Err(ScalarChaosError::Overflow);
        }
        Ok(value * exponent.exp())
    }
}

/// 执行 Python `SingerMap` 的显式三次多项式。 /
/// Execute the Python `SingerMap` explicit cubic polynomial.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PythonSingerMap {
    mu: f64,
    a1: f64,
    a2: f64,
    a3: f64,
}

impl PythonSingerMap {
    /// 使用显式系数创建入口。 / Create the entry with explicit coefficients.
    pub fn new(mu: f64, a1: f64, a2: f64, a3: f64) -> Self {
        Self { mu, a1, a2, a3 }
    }

    /// 执行 `mu * (a1*x - a2*x*x - a3*x*x*x)` 一步。 /
    /// Execute one `mu * (a1*x - a2*x*x - a3*x*x*x)` step.
    pub fn step(&self, value: f64) -> f64 {
        self.mu * (self.a1 * value - self.a2 * value * value - self.a3 * value * value * value)
    }
}

/// 复用 Arnold 舌的公式，同时应用 Python `math.sin` 的非有限输入错误。
/// Reuse the Arnold-tongue formula while applying Python `math.sin` non-finite input errors.
pub fn python_arnold_tongue_step(omega: f64, k: f64, value: f64) -> ScalarChaosResult<f64> {
    python_sine_step(std::f64::consts::TAU * value, || {
        ArnoldTongue::new(omega, k).step(value)
    })
}

fn python_sine_step(argument: f64, step: impl FnOnce() -> f64) -> ScalarChaosResult<f64> {
    if !argument.is_finite() {
        Err(ScalarChaosError::MathDomain)
    } else {
        Ok(step())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chaotic::CircleMap;

    fn assert_bits(actual: f64, expected: f64) {
        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "actual={actual:?}, expected={expected:?}"
        );
    }

    fn assert_point3_bits(actual: crate::geometry::Point3<f64>, expected: [u64; 3]) {
        assert_eq!(
            [
                actual.x().to_bits(),
                actual.y().to_bits(),
                actual.z().to_bits()
            ],
            expected
        );
    }

    #[test]
    fn python_system_entries_preserve_published_float_bits() {
        let state = crate::geometry::Point3::new(
            0.123_456_789_012_345_6,
            -1.234_567_890_123_456,
            2.345_678_901_234_567,
        );

        assert_point3_bits(
            PythonBoualiAttractor::new(0.3, 1.0, 0.005).step(state.clone()),
            [0x3fc0aa9b7908c631, 0xbff3a7e439021d4a, 0x4002c3d189b1c5d3],
        );
        assert_point3_bits(
            PythonShimizuMoriokaAttractor::new(0.75, 0.45, 0.005).step(state.clone()),
            [0x3fbe065227b69d3b, 0xbff3b13ac2052343, 0x4002b94c2de207a5],
        );
        assert_point3_bits(
            PythonGenesioTesiAttractor::new(1.0, 1.1, 0.44, 0.001).step(state.clone()),
            [0x3fbf49f49a907e20, 0xbff3b72ea329aafd, 0x4002c46571623f5d],
        );
        assert_point3_bits(
            PythonHindmarshRoseModel::new(1.0, 3.0, 1.0, 5.0, 0.001, 4.0, -1.6, 3.0, 0.01)
                .step(state.clone()),
            [0x3fbe3b539a6f9e38, 0xbff36862370cc68c, 0x4002c40b2529992f],
        );
        assert_point3_bits(
            PythonLorenzSystem::new(10.0, 28.0, 2.667, 0.005).step(state),
            [0x3fac71c71826441a, 0xbff366a4518cec6e, 0x40028254379d6e68],
        );
    }

    #[test]
    fn arnold_tongue_reuses_the_upstream_domain_formula() {
        let value = 0.25;
        let omega = 0.1;
        let k = 0.5;
        assert_bits(
            python_arnold_tongue_step(omega, k, value).unwrap(),
            ArnoldTongue::new(omega, k).step(value),
        );
    }

    #[test]
    fn circle_map_keeps_python_non_wrapping_semantics() {
        let mapping = PythonCircleMap::new(0.5, 0.0);
        assert_bits(mapping.step(0.75).unwrap(), 1.25);
        assert_eq!(
            PythonCircleMap::new(0.5, 1.0).step(f64::INFINITY),
            Err(ScalarChaosError::MathDomain)
        );
        assert_bits(
            CircleMap::new(0.5, 1.0).step(0.75),
            (0.75 + 0.5 - (0.75 * std::f64::consts::TAU).sin() / std::f64::consts::TAU)
                - (0.75 + 0.5 - (0.75 * std::f64::consts::TAU).sin() / std::f64::consts::TAU)
                    .floor(),
        );
    }

    #[test]
    fn chebyshev_map_preserves_domain_and_nan_behavior() {
        let mapping = PythonChebyshevMap::new(2.0);
        assert_bits(mapping.step(0.5).unwrap(), (2.0 * 0.5_f64.acos()).cos());
        assert_eq!(mapping.step(1.5), Err(ScalarChaosError::MathDomain));
        assert_eq!(
            mapping.step(f64::INFINITY),
            Err(ScalarChaosError::MathDomain)
        );
        assert!(mapping.step(f64::NAN).unwrap().is_nan());
        assert_eq!(
            PythonChebyshevMap::new(f64::INFINITY).step(0.5),
            Err(ScalarChaosError::MathDomain)
        );
    }

    #[test]
    fn exponential_map_uses_python_overflow_boundary() {
        let mapping = PythonExponentialMap::new(2.7);
        assert_bits(mapping.step(0.0).unwrap(), 0.0);
        assert_eq!(
            PythonExponentialMap::new(-1.0).step(1000.0),
            Err(ScalarChaosError::Overflow)
        );
        assert!(
            PythonExponentialMap::new(-f64::INFINITY)
                .step(1.0)
                .unwrap()
                .is_nan()
        );
        assert!(
            PythonExponentialMap::new(f64::INFINITY)
                .step(0.0)
                .unwrap()
                .is_nan()
        );
    }

    #[test]
    fn singer_map_keeps_every_python_coefficient_and_order() {
        let mapping = PythonSingerMap::new(1.0, 0.0, 0.0, 1.0);
        let value = 0.5;
        assert_bits(mapping.step(value), -0.125);
        assert_bits(
            PythonSingerMap::new(1.07, 1.5, 0.5, 0.0).step(value),
            1.07 * (1.5 * value - 0.5 * value * value - 0.0 * value * value * value),
        );
    }
}
