//! 七指数物理量纲。 / Seven-exponent physical dimensions.
//!
//! 该类型保留 Python 公开 DTO 的字段顺序和逐字段运算语义，同时允许宿主
//! 通过 `DimensionExponent` 提供自己的数值协议。
//! This type preserves the public Python DTO field order and per-field operations
//! while allowing hosts to supply their own numeric protocol through
//! `DimensionExponent`.

use std::convert::Infallible;

/// 七个基本量纲字段及其固定顺序。
/// The seven fundamental-dimension fields and their fixed order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DimensionField {
    Mass,
    Length,
    Time,
    Current,
    Temperature,
    Amount,
    LuminousIntensity,
}

impl DimensionField {
    /// 按公开 DTO 的字段顺序排列。 / Public DTO field order.
    pub const ALL: [Self; 7] = [
        Self::Mass,
        Self::Length,
        Self::Time,
        Self::Current,
        Self::Temperature,
        Self::Amount,
        Self::LuminousIntensity,
    ];

    /// Python 属性名。 / Python attribute name.
    pub const fn python_name(self) -> &'static str {
        match self {
            Self::Mass => "mass",
            Self::Length => "length",
            Self::Time => "time",
            Self::Current => "current",
            Self::Temperature => "temperature",
            Self::Amount => "amount",
            Self::LuminousIntensity => "luminous_intensity",
        }
    }

    /// Python 基本量纲枚举成员名。 / Python fundamental-dimension enum member name.
    pub const fn python_enum_member(self) -> &'static str {
        match self {
            Self::Mass => "MASS",
            Self::Length => "LENGTH",
            Self::Time => "TIME",
            Self::Current => "CURRENT",
            Self::Temperature => "TEMPERATURE",
            Self::Amount => "AMOUNT",
            Self::LuminousIntensity => "LUMINOUS_INTENSITY",
        }
    }
}

/// 量纲乘法与除法。 / Dimension multiplication and division.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimensionBinaryOperation {
    /// 量纲乘法 / Dimension multiplication.
    Multiply,
    /// 量纲除法 / Dimension division.
    Divide,
}

impl DimensionBinaryOperation {
    /// 对一对指数应用运算。 / Apply the operation to one exponent pair.
    pub fn apply<E: DimensionExponent>(self, left: &E, right: &E) -> Result<E, E::Error> {
        match self {
            Self::Multiply => left.add(right),
            Self::Divide => left.subtract(right),
        }
    }
}

/// 量纲字段使用的宿主数值协议。
/// Host numeric protocol used by dimension fields.
pub trait DimensionExponent: Clone {
    /// 宿主数值运算失败。 / Host numeric-operation failure.
    type Error;

    /// 指数相加。 / Add exponents.
    fn add(&self, other: &Self) -> Result<Self, Self::Error>;

    /// 指数相减。 / Subtract exponents.
    fn subtract(&self, other: &Self) -> Result<Self, Self::Error>;

    /// 指数乘以幂次。 / Multiply an exponent by a power.
    fn multiply(&self, factor: &Self) -> Result<Self, Self::Error>;

    /// 是否等于正负零。 / Whether the exponent is either signed zero.
    fn is_zero(&self) -> Result<bool, Self::Error>;
}

impl DimensionExponent for f64 {
    type Error = Infallible;

    fn add(&self, other: &Self) -> Result<Self, Self::Error> {
        Ok(*self + *other)
    }

    fn subtract(&self, other: &Self) -> Result<Self, Self::Error> {
        Ok(*self - *other)
    }

    fn multiply(&self, factor: &Self) -> Result<Self, Self::Error> {
        Ok(*self * *factor)
    }

    fn is_zero(&self) -> Result<bool, Self::Error> {
        Ok(*self == 0.0)
    }
}

/// 七指数物理量纲。 / Seven-exponent physical dimensions.
#[derive(Debug, Clone, PartialEq)]
pub struct Dimensions<E> {
    /// 质量指数 / Mass exponent.
    pub mass: E,
    /// 长度指数 / Length exponent.
    pub length: E,
    /// 时间指数 / Time exponent.
    pub time: E,
    /// 电流指数 / Electric-current exponent.
    pub current: E,
    /// 温度指数 / Thermodynamic-temperature exponent.
    pub temperature: E,
    /// 物质的量指数 / Amount-of-substance exponent.
    pub amount: E,
    /// 发光强度指数 / Luminous-intensity exponent.
    pub luminous_intensity: E,
}

impl<E> Dimensions<E> {
    /// 从固定顺序的指数数组构建。 / Build from exponents in the canonical order.
    pub fn from_exponents(
        [
            mass,
            length,
            time,
            current,
            temperature,
            amount,
            luminous_intensity,
        ]: [E; 7],
    ) -> Self {
        Self {
            mass,
            length,
            time,
            current,
            temperature,
            amount,
            luminous_intensity,
        }
    }

    /// 按固定顺序返回字段引用。 / Return field references in canonical order.
    pub fn exponents(&self) -> [&E; 7] {
        [
            &self.mass,
            &self.length,
            &self.time,
            &self.current,
            &self.temperature,
            &self.amount,
            &self.luminous_intensity,
        ]
    }

    /// 按基本量纲取得指数。 / Get an exponent by fundamental dimension.
    pub fn get(&self, field: DimensionField) -> &E {
        match field {
            DimensionField::Mass => &self.mass,
            DimensionField::Length => &self.length,
            DimensionField::Time => &self.time,
            DimensionField::Current => &self.current,
            DimensionField::Temperature => &self.temperature,
            DimensionField::Amount => &self.amount,
            DimensionField::LuminousIntensity => &self.luminous_intensity,
        }
    }
}

impl<E: DimensionExponent> Dimensions<E> {
    /// 量纲乘法，逐字段相加。 / Dimension product, adding each field.
    pub fn multiply(&self, other: &Self) -> Result<Self, E::Error> {
        Ok(Self {
            mass: self.mass.add(&other.mass)?,
            length: self.length.add(&other.length)?,
            time: self.time.add(&other.time)?,
            current: self.current.add(&other.current)?,
            temperature: self.temperature.add(&other.temperature)?,
            amount: self.amount.add(&other.amount)?,
            luminous_intensity: self.luminous_intensity.add(&other.luminous_intensity)?,
        })
    }

    /// 量纲除法，逐字段相减。 / Dimension quotient, subtracting each field.
    pub fn divide(&self, other: &Self) -> Result<Self, E::Error> {
        Ok(Self {
            mass: self.mass.subtract(&other.mass)?,
            length: self.length.subtract(&other.length)?,
            time: self.time.subtract(&other.time)?,
            current: self.current.subtract(&other.current)?,
            temperature: self.temperature.subtract(&other.temperature)?,
            amount: self.amount.subtract(&other.amount)?,
            luminous_intensity: self
                .luminous_intensity
                .subtract(&other.luminous_intensity)?,
        })
    }

    /// 量纲幂，逐字段乘以幂次。 / Dimension power, multiplying each field by the power.
    pub fn power(&self, exponent: &E) -> Result<Self, E::Error> {
        Ok(Self {
            mass: self.mass.multiply(exponent)?,
            length: self.length.multiply(exponent)?,
            time: self.time.multiply(exponent)?,
            current: self.current.multiply(exponent)?,
            temperature: self.temperature.multiply(exponent)?,
            amount: self.amount.multiply(exponent)?,
            luminous_intensity: self.luminous_intensity.multiply(exponent)?,
        })
    }

    /// 所有指数均为零时返回真。 / True when every exponent is zero.
    pub fn is_dimensionless(&self) -> Result<bool, E::Error> {
        Ok(self.mass.is_zero()?
            && self.length.is_zero()?
            && self.time.is_zero()?
            && self.current.is_zero()?
            && self.temperature.is_zero()?
            && self.amount.is_zero()?
            && self.luminous_intensity.is_zero()?)
    }
}

#[cfg(test)]
mod tests {
    use super::{DimensionBinaryOperation, DimensionExponent, DimensionField, Dimensions};

    #[test]
    fn canonical_field_order_matches_the_public_dto() {
        assert_eq!(
            DimensionField::ALL.map(DimensionField::python_name),
            [
                "mass",
                "length",
                "time",
                "current",
                "temperature",
                "amount",
                "luminous_intensity",
            ]
        );
    }

    #[test]
    fn multiplication_and_division_add_and_subtract_each_exponent() {
        let force = Dimensions::from_exponents([1.0, 1.0, -2.0, 0.0, 0.0, 0.0, 0.0]);
        let length = Dimensions::from_exponents([0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);

        let work = force.multiply(&length).expect("multiply dimensions");
        assert_eq!(
            work,
            Dimensions::from_exponents([1.0, 2.0, -2.0, 0.0, 0.0, 0.0, 0.0])
        );
        assert_eq!(work.divide(&length).expect("divide dimensions"), force);
    }

    #[test]
    fn fractional_power_and_signed_zero_follow_float_semantics() {
        let length = Dimensions::from_exponents([0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let half = length.power(&0.5).expect("fractional power");
        assert_eq!(half.length, 0.5);

        let dimensionless = Dimensions::from_exponents([-0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(
            dimensionless
                .is_dimensionless()
                .expect("dimensionless check")
        );

        let nan = Dimensions::from_exponents([f64::NAN, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(!nan.is_dimensionless().expect("NaN is not dimensionless"));
    }

    #[test]
    fn operation_enum_uses_the_same_exponent_protocol() {
        assert_eq!(
            DimensionBinaryOperation::Multiply.apply(&2.0, &3.0),
            Ok(5.0)
        );
        assert_eq!(DimensionBinaryOperation::Divide.apply(&2.0, &3.0), Ok(-1.0));
    }

    #[derive(Debug, Clone, Default)]
    struct TraceExponent {
        value: f64,
        trace: std::sync::Arc<std::sync::Mutex<String>>,
    }

    impl DimensionExponent for TraceExponent {
        type Error = std::convert::Infallible;

        fn add(&self, _other: &Self) -> Result<Self, Self::Error> {
            self.trace.lock().expect("trace lock").push('+');
            Ok(self.clone())
        }

        fn subtract(&self, _other: &Self) -> Result<Self, Self::Error> {
            self.trace.lock().expect("trace lock").push('-');
            Ok(self.clone())
        }

        fn multiply(&self, _factor: &Self) -> Result<Self, Self::Error> {
            self.trace.lock().expect("trace lock").push('*');
            Ok(self.clone())
        }

        fn is_zero(&self) -> Result<bool, Self::Error> {
            Ok(self.value == 0.0)
        }
    }

    #[test]
    fn operations_visit_fields_once_in_canonical_order() {
        let trace = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let exponent = TraceExponent {
            value: 0.0,
            trace: trace.clone(),
        };
        let dimensions = Dimensions::from_exponents(std::array::from_fn(|_| exponent.clone()));
        dimensions
            .multiply(&dimensions)
            .expect("multiply traced dimensions");
        assert_eq!(&*trace.lock().expect("trace lock"), "+++++++");
    }
}
