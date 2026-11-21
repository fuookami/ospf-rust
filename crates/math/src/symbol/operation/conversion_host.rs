//! 宿主多项式类型转换协议。
//! Host polynomial conversion protocol.
//!
//! Rust 负责类型转换分支、遍历、形状判断、默认系数累加和构造顺序；宿主只提供
//! 属性、映射、迭代、比较、工厂及异常协议。
//! Rust owns conversion branches, traversal, shape checks, default-coefficient
//! accumulation, and construction order; the host supplies property, mapping,
//! iteration, comparison, factory, and exception protocols.

/// 多项式类型转换错误。
/// Polynomial-conversion error.
#[derive(Debug, PartialEq, Eq)]
pub enum PolynomialConversionError<Error, InvalidConversion> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(Error),
    /// 输入形状不能转换到目标类型。
    /// The input shape cannot be converted to the target type.
    Invalid(InvalidConversion),
}

/// 多项式类型转换所需的宿主协议。
/// Host protocol required for polynomial type conversion.
pub trait PolynomialConversionHostRuntime {
    /// 多项式句柄。
    type Polynomial;
    /// 标准单项式句柄。
    type CanonicalTerm;
    /// 线性单项式句柄。
    type LinearTerm;
    /// 二次单项式句柄。
    type QuadraticTerm;
    /// 系数句柄。
    type Coefficient;
    /// 次数句柄。
    type Degree;
    /// 符号幂次映射句柄。
    type Powers;
    /// 符号句柄。
    type Symbol: Clone;
    /// 幂次句柄。
    type Power;
    /// 线性系数映射句柄。
    type LinearTerms;
    /// 宿主迭代器句柄。
    type Cursor;
    /// 不能转换时的宿主错误载荷。
    type InvalidConversion;
    /// 宿主错误。
    type Error;

    /// 读取标准或线性多项式的 `terms` 迭代器。
    /// Open the `terms` iterator of a canonical or linear polynomial.
    fn terms_cursor(&mut self, polynomial: &Self::Polynomial) -> Result<Self::Cursor, Self::Error>;

    /// 读取下一个标准单项式。
    /// Read the next canonical term.
    fn next_canonical_term(
        &mut self,
        cursor: &mut Self::Cursor,
    ) -> Result<Option<Self::CanonicalTerm>, Self::Error>;

    /// 读取下一个线性单项式。
    /// Read the next linear term.
    fn next_linear_term(
        &mut self,
        cursor: &mut Self::Cursor,
    ) -> Result<Option<Self::LinearTerm>, Self::Error>;

    /// 读取二次多项式的 `quadratic_terms` 迭代器。
    /// Open the `quadratic_terms` iterator.
    fn quadratic_terms_cursor(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Self::Cursor, Self::Error>;

    /// 读取下一个二次单项式。
    /// Read the next quadratic term.
    fn next_quadratic_term(
        &mut self,
        cursor: &mut Self::Cursor,
    ) -> Result<Option<Self::QuadraticTerm>, Self::Error>;

    /// 读取一次多项式 `linear_terms.items()` 的迭代器。
    /// Open the once-polynomial `linear_terms.items()` iterator.
    fn quadratic_linear_terms_cursor(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Self::Cursor, Self::Error>;

    /// 读取下一个二次多项式线性项 `(symbol, coefficient)`。
    /// Read the next `(symbol, coefficient)` pair from a quadratic polynomial.
    #[allow(clippy::type_complexity)]
    fn next_quadratic_linear_term(
        &mut self,
        cursor: &mut Self::Cursor,
    ) -> Result<Option<(Self::Symbol, Self::Coefficient)>, Self::Error>;

    /// 判断标准单项式是否为常数项。
    /// Check whether a canonical term is marked constant.
    fn canonical_term_is_constant(
        &mut self,
        term: &Self::CanonicalTerm,
    ) -> Result<bool, Self::Error>;

    /// 读取标准单项式次数。
    /// Read a canonical term degree.
    fn canonical_term_degree(
        &mut self,
        term: &Self::CanonicalTerm,
    ) -> Result<Self::Degree, Self::Error>;

    /// 读取标准单项式幂次映射。
    /// Read a canonical term's powers mapping.
    fn canonical_term_powers(
        &mut self,
        term: &Self::CanonicalTerm,
    ) -> Result<Self::Powers, Self::Error>;

    /// 读取标准单项式系数。
    /// Read a canonical term coefficient.
    fn canonical_term_coefficient(
        &mut self,
        term: &Self::CanonicalTerm,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 读取线性单项式符号。
    /// Read a linear term symbol.
    fn linear_term_symbol(&mut self, term: &Self::LinearTerm) -> Result<Self::Symbol, Self::Error>;

    /// 读取线性单项式系数。
    /// Read a linear term coefficient.
    fn linear_term_coefficient(
        &mut self,
        term: &Self::LinearTerm,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 读取二次单项式左侧符号。
    /// Read a quadratic term's left symbol.
    fn quadratic_term_lhs(
        &mut self,
        term: &Self::QuadraticTerm,
    ) -> Result<Self::Symbol, Self::Error>;

    /// 读取二次单项式右侧符号。
    /// Read a quadratic term's right symbol.
    fn quadratic_term_rhs(
        &mut self,
        term: &Self::QuadraticTerm,
    ) -> Result<Self::Symbol, Self::Error>;

    /// 读取二次单项式系数。
    /// Read a quadratic term coefficient.
    fn quadratic_term_coefficient(
        &mut self,
        term: &Self::QuadraticTerm,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 创建既有 `0.0` 系数初值。
    /// Create the established `0.0` coefficient initial value.
    fn zero_coefficient(&mut self) -> Result<Self::Coefficient, Self::Error>;

    /// 按既有增强赋值顺序累加系数。
    /// Accumulate coefficients using the established augmented-assignment order.
    fn add_coefficients(
        &mut self,
        total: &Self::Coefficient,
        coefficient: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 判断次数是否等于一。
    /// Check whether a degree equals one.
    fn degree_is_one(&mut self, degree: &Self::Degree) -> Result<bool, Self::Error>;

    /// 判断次数是否等于二。
    /// Check whether a degree equals two.
    fn degree_is_two(&mut self, degree: &Self::Degree) -> Result<bool, Self::Error>;

    /// 读取符号幂次映射长度。
    /// Read the symbol-power mapping length.
    fn powers_len(&mut self, powers: &Self::Powers) -> Result<usize, Self::Error>;

    /// 通过映射迭代器读取第一个符号。
    /// Read the first symbol through the mapping iterator.
    fn first_power_symbol(&mut self, powers: &Self::Powers) -> Result<Self::Symbol, Self::Error>;

    /// 按映射 `keys()` 顺序读取符号。
    /// Read symbols in mapping `keys()` order.
    fn power_keys(&mut self, powers: &Self::Powers) -> Result<Vec<Self::Symbol>, Self::Error>;

    /// 按映射 `values()` 顺序读取幂次。
    /// Read powers in mapping `values()` order.
    fn power_values(&mut self, powers: &Self::Powers) -> Result<Vec<Self::Power>, Self::Error>;

    /// 判断幂次是否等于一。
    /// Check whether a power equals one.
    fn power_is_one(&mut self, power: &Self::Power) -> Result<bool, Self::Error>;

    /// 判断幂次是否等于二。
    /// Check whether a power equals two.
    fn power_is_two(&mut self, power: &Self::Power) -> Result<bool, Self::Error>;

    /// 判断常量是否按既有 `!= 0.0` 协议非零。
    /// Check a constant through the established `!= 0.0` protocol.
    fn coefficient_differs_from_zero(
        &mut self,
        coefficient: &Self::Coefficient,
    ) -> Result<bool, Self::Error>;

    /// 创建二次多项式的线性系数映射。
    /// Create the linear-coefficient mapping of a quadratic polynomial.
    fn new_linear_terms(&mut self) -> Result<Self::LinearTerms, Self::Error>;

    /// 读取线性系数，缺失时使用 `0.0`。
    /// Read a linear coefficient, using `0.0` when absent.
    fn linear_coefficient_or_zero(
        &mut self,
        terms: &Self::LinearTerms,
        symbol: &Self::Symbol,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 写入线性系数。
    /// Set a linear coefficient.
    fn set_linear_coefficient(
        &mut self,
        terms: &mut Self::LinearTerms,
        symbol: &Self::Symbol,
        coefficient: Self::Coefficient,
    ) -> Result<(), Self::Error>;

    /// 构造标准到线性的单项式。
    /// Construct a canonical-to-linear monomial.
    fn build_linear_term(
        &mut self,
        coefficient: Self::Coefficient,
        symbol: Self::Symbol,
    ) -> Result<Self::LinearTerm, Self::Error>;

    /// 构造标准到二次的单项式。
    /// Construct a canonical-to-quadratic monomial.
    fn build_quadratic_term(
        &mut self,
        coefficient: Self::Coefficient,
        lhs: Self::Symbol,
        rhs: Self::Symbol,
    ) -> Result<Self::QuadraticTerm, Self::Error>;

    /// 构造线性多项式。
    /// Construct a linear polynomial.
    fn build_linear_polynomial(
        &mut self,
        terms: Vec<Self::LinearTerm>,
        constant: Self::Coefficient,
    ) -> Result<Self::Polynomial, Self::Error>;

    /// 构造二次多项式。
    /// Construct a quadratic polynomial.
    fn build_quadratic_polynomial(
        &mut self,
        quadratic_terms: Vec<Self::QuadraticTerm>,
        linear_terms: Self::LinearTerms,
        constant: Self::Coefficient,
    ) -> Result<Self::Polynomial, Self::Error>;

    /// 读取线性或二次多项式的常数。
    /// Read a linear or quadratic polynomial constant.
    fn polynomial_constant(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 创建空幂次映射。
    /// Create an empty powers mapping.
    fn new_powers(&mut self) -> Result<Self::Powers, Self::Error>;

    /// 按既有 `powers[symbol] = 1` 协议写入一次幂。
    /// Set a unit power using the established `powers[symbol] = 1` protocol.
    fn set_unit_power(
        &mut self,
        powers: &mut Self::Powers,
        symbol: &Self::Symbol,
    ) -> Result<(), Self::Error>;

    /// 通过 `CanonicalMonomial(coefficient=, powers=)` 构造单项式。
    /// Construct through `CanonicalMonomial(coefficient=, powers=)`.
    fn build_canonical_term(
        &mut self,
        coefficient: Self::Coefficient,
        powers: Self::Powers,
    ) -> Result<Self::CanonicalTerm, Self::Error>;

    /// 通过 `CanonicalMonomial.single` 构造单项式。
    /// Construct through `CanonicalMonomial.single`.
    fn build_canonical_single_term(
        &mut self,
        symbol: Self::Symbol,
        coefficient: Self::Coefficient,
    ) -> Result<Self::CanonicalTerm, Self::Error>;

    /// 通过 `CanonicalMonomial.constant` 构造常数项。
    /// Construct through `CanonicalMonomial.constant`.
    fn build_canonical_constant_term(
        &mut self,
        constant: Self::Coefficient,
    ) -> Result<Self::CanonicalTerm, Self::Error>;

    /// 通过 `CanonicalPolynomial(terms=)` 构造多项式。
    /// Construct through `CanonicalPolynomial(terms=)`.
    fn build_canonical_polynomial(
        &mut self,
        terms: Vec<Self::CanonicalTerm>,
    ) -> Result<Self::Polynomial, Self::Error>;

    /// 构造标准到线性转换的既有异常。
    /// Build the established canonical-to-linear conversion error.
    fn invalid_linear_conversion(
        &mut self,
        degree: &Self::Degree,
        term: &Self::CanonicalTerm,
    ) -> Result<Self::InvalidConversion, Self::Error>;

    /// 构造标准到二次转换的次数异常。
    /// Build the established canonical-to-quadratic degree error.
    fn invalid_quadratic_degree(
        &mut self,
        degree: &Self::Degree,
        term: &Self::CanonicalTerm,
    ) -> Result<Self::InvalidConversion, Self::Error>;

    /// 构造标准到二次转换的形状异常。
    /// Build the established canonical-to-quadratic shape error.
    fn invalid_quadratic_shape(
        &mut self,
        term: &Self::CanonicalTerm,
    ) -> Result<Self::InvalidConversion, Self::Error>;
}

/// 将标准多项式转换为线性多项式。
/// Convert a canonical polynomial to a linear polynomial.
pub fn convert_canonical_to_linear<R>(
    source: &R::Polynomial,
    runtime: &mut R,
) -> Result<R::Polynomial, PolynomialConversionError<R::Error, R::InvalidConversion>>
where
    R: PolynomialConversionHostRuntime,
{
    let mut terms = Vec::new();
    let mut constant = runtime
        .zero_coefficient()
        .map_err(PolynomialConversionError::Host)?;
    let mut cursor = runtime
        .terms_cursor(source)
        .map_err(PolynomialConversionError::Host)?;

    while let Some(term) = runtime
        .next_canonical_term(&mut cursor)
        .map_err(PolynomialConversionError::Host)?
    {
        if runtime
            .canonical_term_is_constant(&term)
            .map_err(PolynomialConversionError::Host)?
        {
            let coefficient = runtime
                .canonical_term_coefficient(&term)
                .map_err(PolynomialConversionError::Host)?;
            constant = runtime
                .add_coefficients(&constant, &coefficient)
                .map_err(PolynomialConversionError::Host)?;
            continue;
        }

        let degree = runtime
            .canonical_term_degree(&term)
            .map_err(PolynomialConversionError::Host)?;
        let powers = runtime
            .canonical_term_powers(&term)
            .map_err(PolynomialConversionError::Host)?;
        if runtime
            .degree_is_one(&degree)
            .map_err(PolynomialConversionError::Host)?
            && runtime
                .powers_len(&powers)
                .map_err(PolynomialConversionError::Host)?
                == 1
        {
            let symbol = runtime
                .first_power_symbol(&powers)
                .map_err(PolynomialConversionError::Host)?;
            let coefficient = runtime
                .canonical_term_coefficient(&term)
                .map_err(PolynomialConversionError::Host)?;
            terms.push(
                runtime
                    .build_linear_term(coefficient, symbol)
                    .map_err(PolynomialConversionError::Host)?,
            );
            continue;
        }

        let invalid = runtime
            .invalid_linear_conversion(&degree, &term)
            .map_err(PolynomialConversionError::Host)?;
        return Err(PolynomialConversionError::Invalid(invalid));
    }

    runtime
        .build_linear_polynomial(terms, constant)
        .map_err(PolynomialConversionError::Host)
}

/// 将标准多项式转换为二次多项式。
/// Convert a canonical polynomial to a quadratic polynomial.
pub fn convert_canonical_to_quadratic<R>(
    source: &R::Polynomial,
    runtime: &mut R,
) -> Result<R::Polynomial, PolynomialConversionError<R::Error, R::InvalidConversion>>
where
    R: PolynomialConversionHostRuntime,
{
    let mut quadratic_terms = Vec::new();
    let mut linear_terms = runtime
        .new_linear_terms()
        .map_err(PolynomialConversionError::Host)?;
    let mut constant = runtime
        .zero_coefficient()
        .map_err(PolynomialConversionError::Host)?;
    let mut cursor = runtime
        .terms_cursor(source)
        .map_err(PolynomialConversionError::Host)?;

    while let Some(term) = runtime
        .next_canonical_term(&mut cursor)
        .map_err(PolynomialConversionError::Host)?
    {
        let coefficient = runtime
            .canonical_term_coefficient(&term)
            .map_err(PolynomialConversionError::Host)?;
        if runtime
            .canonical_term_is_constant(&term)
            .map_err(PolynomialConversionError::Host)?
        {
            constant = runtime
                .add_coefficients(&constant, &coefficient)
                .map_err(PolynomialConversionError::Host)?;
            continue;
        }

        let degree = runtime
            .canonical_term_degree(&term)
            .map_err(PolynomialConversionError::Host)?;
        let powers = runtime
            .canonical_term_powers(&term)
            .map_err(PolynomialConversionError::Host)?;
        if runtime
            .degree_is_one(&degree)
            .map_err(PolynomialConversionError::Host)?
            && runtime
                .powers_len(&powers)
                .map_err(PolynomialConversionError::Host)?
                == 1
        {
            let symbol = runtime
                .first_power_symbol(&powers)
                .map_err(PolynomialConversionError::Host)?;
            let current = runtime
                .linear_coefficient_or_zero(&linear_terms, &symbol)
                .map_err(PolynomialConversionError::Host)?;
            let total = runtime
                .add_coefficients(&current, &coefficient)
                .map_err(PolynomialConversionError::Host)?;
            runtime
                .set_linear_coefficient(&mut linear_terms, &symbol, total)
                .map_err(PolynomialConversionError::Host)?;
            continue;
        }

        if runtime
            .degree_is_two(&degree)
            .map_err(PolynomialConversionError::Host)?
        {
            let symbols = runtime
                .power_keys(&powers)
                .map_err(PolynomialConversionError::Host)?;
            let power_values = runtime
                .power_values(&powers)
                .map_err(PolynomialConversionError::Host)?;
            if symbols.len() == 1
                && runtime
                    .power_is_two(&power_values[0])
                    .map_err(PolynomialConversionError::Host)?
            {
                let symbol = symbols[0].clone();
                quadratic_terms.push(
                    runtime
                        .build_quadratic_term(coefficient, symbol.clone(), symbol)
                        .map_err(PolynomialConversionError::Host)?,
                );
                continue;
            }
            if power_values.len() == 2
                && runtime
                    .power_is_one(&power_values[0])
                    .map_err(PolynomialConversionError::Host)?
                && runtime
                    .power_is_one(&power_values[1])
                    .map_err(PolynomialConversionError::Host)?
            {
                quadratic_terms.push(
                    runtime
                        .build_quadratic_term(coefficient, symbols[0].clone(), symbols[1].clone())
                        .map_err(PolynomialConversionError::Host)?,
                );
                continue;
            }
            let invalid = runtime
                .invalid_quadratic_shape(&term)
                .map_err(PolynomialConversionError::Host)?;
            return Err(PolynomialConversionError::Invalid(invalid));
        }

        let invalid = runtime
            .invalid_quadratic_degree(&degree, &term)
            .map_err(PolynomialConversionError::Host)?;
        return Err(PolynomialConversionError::Invalid(invalid));
    }

    runtime
        .build_quadratic_polynomial(quadratic_terms, linear_terms, constant)
        .map_err(PolynomialConversionError::Host)
}

/// 将线性多项式转换为标准多项式。
/// Convert a linear polynomial to a canonical polynomial.
pub fn convert_linear_to_canonical<R>(
    source: &R::Polynomial,
    runtime: &mut R,
) -> Result<R::Polynomial, PolynomialConversionError<R::Error, R::InvalidConversion>>
where
    R: PolynomialConversionHostRuntime,
{
    let mut cursor = runtime
        .terms_cursor(source)
        .map_err(PolynomialConversionError::Host)?;
    let mut terms = Vec::new();

    while let Some(term) = runtime
        .next_linear_term(&mut cursor)
        .map_err(PolynomialConversionError::Host)?
    {
        let symbol = runtime
            .linear_term_symbol(&term)
            .map_err(PolynomialConversionError::Host)?;
        let coefficient = runtime
            .linear_term_coefficient(&term)
            .map_err(PolynomialConversionError::Host)?;
        terms.push(
            runtime
                .build_canonical_single_term(symbol, coefficient)
                .map_err(PolynomialConversionError::Host)?,
        );
    }

    let constant = runtime
        .polynomial_constant(source)
        .map_err(PolynomialConversionError::Host)?;
    if runtime
        .coefficient_differs_from_zero(&constant)
        .map_err(PolynomialConversionError::Host)?
    {
        terms.push(
            runtime
                .build_canonical_constant_term(constant)
                .map_err(PolynomialConversionError::Host)?,
        );
    }
    runtime
        .build_canonical_polynomial(terms)
        .map_err(PolynomialConversionError::Host)
}

/// 将二次多项式转换为标准多项式。
/// Convert a quadratic polynomial to a canonical polynomial.
pub fn convert_quadratic_to_canonical<R>(
    source: &R::Polynomial,
    runtime: &mut R,
) -> Result<R::Polynomial, PolynomialConversionError<R::Error, R::InvalidConversion>>
where
    R: PolynomialConversionHostRuntime,
{
    let mut terms = Vec::new();
    let mut quadratic_cursor = runtime
        .quadratic_terms_cursor(source)
        .map_err(PolynomialConversionError::Host)?;
    while let Some(term) = runtime
        .next_quadratic_term(&mut quadratic_cursor)
        .map_err(PolynomialConversionError::Host)?
    {
        let lhs = runtime
            .quadratic_term_lhs(&term)
            .map_err(PolynomialConversionError::Host)?;
        let rhs = runtime
            .quadratic_term_rhs(&term)
            .map_err(PolynomialConversionError::Host)?;
        let mut powers = runtime
            .new_powers()
            .map_err(PolynomialConversionError::Host)?;
        runtime
            .set_unit_power(&mut powers, &lhs)
            .map_err(PolynomialConversionError::Host)?;
        runtime
            .set_unit_power(&mut powers, &rhs)
            .map_err(PolynomialConversionError::Host)?;
        let coefficient = runtime
            .quadratic_term_coefficient(&term)
            .map_err(PolynomialConversionError::Host)?;
        terms.push(
            runtime
                .build_canonical_term(coefficient, powers)
                .map_err(PolynomialConversionError::Host)?,
        );
    }

    let mut linear_cursor = runtime
        .quadratic_linear_terms_cursor(source)
        .map_err(PolynomialConversionError::Host)?;
    while let Some((symbol, coefficient)) = runtime
        .next_quadratic_linear_term(&mut linear_cursor)
        .map_err(PolynomialConversionError::Host)?
    {
        terms.push(
            runtime
                .build_canonical_single_term(symbol, coefficient)
                .map_err(PolynomialConversionError::Host)?,
        );
    }

    let constant = runtime
        .polynomial_constant(source)
        .map_err(PolynomialConversionError::Host)?;
    if runtime
        .coefficient_differs_from_zero(&constant)
        .map_err(PolynomialConversionError::Host)?
    {
        terms.push(
            runtime
                .build_canonical_constant_term(constant)
                .map_err(PolynomialConversionError::Host)?,
        );
    }
    runtime
        .build_canonical_polynomial(terms)
        .map_err(PolynomialConversionError::Host)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{
        PolynomialConversionError, PolynomialConversionHostRuntime, convert_canonical_to_linear,
        convert_canonical_to_quadratic, convert_linear_to_canonical,
        convert_quadratic_to_canonical,
    };

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct CanonicalTerm {
        coefficient: i64,
        is_constant: bool,
        degree: i64,
        powers: Vec<(String, i64)>,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct LinearTerm {
        coefficient: i64,
        symbol: String,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct QuadraticTerm {
        coefficient: i64,
        lhs: String,
        rhs: String,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Polynomial {
        Canonical(Vec<CanonicalTerm>),
        Linear {
            terms: Vec<LinearTerm>,
            constant: i64,
        },
        Quadratic {
            terms: Vec<QuadraticTerm>,
            linear: Vec<(String, i64)>,
            constant: i64,
        },
    }

    enum Cursor {
        Canonical(VecDeque<CanonicalTerm>),
        Linear(VecDeque<LinearTerm>),
        Quadratic(VecDeque<QuadraticTerm>),
        QuadraticLinear(VecDeque<(String, i64)>),
    }

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
    }

    impl PolynomialConversionHostRuntime for Runtime {
        type Polynomial = Polynomial;
        type CanonicalTerm = CanonicalTerm;
        type LinearTerm = LinearTerm;
        type QuadraticTerm = QuadraticTerm;
        type Coefficient = i64;
        type Degree = i64;
        type Powers = Vec<(String, i64)>;
        type Symbol = String;
        type Power = i64;
        type LinearTerms = Vec<(String, i64)>;
        type Cursor = Cursor;
        type InvalidConversion = String;
        type Error = ();

        fn terms_cursor(&mut self, polynomial: &Polynomial) -> Result<Cursor, ()> {
            self.events.push("terms-cursor".to_string());
            match polynomial {
                Polynomial::Canonical(terms) => Ok(Cursor::Canonical(terms.clone().into())),
                Polynomial::Linear { terms, .. } => Ok(Cursor::Linear(terms.clone().into())),
                Polynomial::Quadratic { .. } => Ok(Cursor::Linear(VecDeque::new())),
            }
        }

        fn next_canonical_term(
            &mut self,
            cursor: &mut Cursor,
        ) -> Result<Option<CanonicalTerm>, ()> {
            self.events.push("next-canonical".to_string());
            let Cursor::Canonical(terms) = cursor else {
                return Err(());
            };
            Ok(terms.pop_front())
        }

        fn next_linear_term(&mut self, cursor: &mut Cursor) -> Result<Option<LinearTerm>, ()> {
            self.events.push("next-linear".to_string());
            let Cursor::Linear(terms) = cursor else {
                return Err(());
            };
            Ok(terms.pop_front())
        }

        fn quadratic_terms_cursor(&mut self, polynomial: &Polynomial) -> Result<Cursor, ()> {
            self.events.push("quadratic-cursor".to_string());
            let Polynomial::Quadratic { terms, .. } = polynomial else {
                return Err(());
            };
            Ok(Cursor::Quadratic(terms.clone().into()))
        }

        fn next_quadratic_term(
            &mut self,
            cursor: &mut Cursor,
        ) -> Result<Option<QuadraticTerm>, ()> {
            self.events.push("next-quadratic".to_string());
            let Cursor::Quadratic(terms) = cursor else {
                return Err(());
            };
            Ok(terms.pop_front())
        }

        fn quadratic_linear_terms_cursor(&mut self, polynomial: &Polynomial) -> Result<Cursor, ()> {
            self.events.push("quadratic-linear-cursor".to_string());
            let Polynomial::Quadratic { linear, .. } = polynomial else {
                return Err(());
            };
            Ok(Cursor::QuadraticLinear(linear.clone().into()))
        }

        fn next_quadratic_linear_term(
            &mut self,
            cursor: &mut Cursor,
        ) -> Result<Option<(String, i64)>, ()> {
            self.events.push("next-quadratic-linear".to_string());
            let Cursor::QuadraticLinear(terms) = cursor else {
                return Err(());
            };
            Ok(terms.pop_front())
        }

        fn canonical_term_is_constant(&mut self, term: &CanonicalTerm) -> Result<bool, ()> {
            self.events.push("is-constant".to_string());
            Ok(term.is_constant)
        }

        fn canonical_term_degree(&mut self, term: &CanonicalTerm) -> Result<i64, ()> {
            self.events.push("degree".to_string());
            Ok(term.degree)
        }

        fn canonical_term_powers(
            &mut self,
            term: &CanonicalTerm,
        ) -> Result<Vec<(String, i64)>, ()> {
            self.events.push("powers".to_string());
            Ok(term.powers.clone())
        }

        fn canonical_term_coefficient(&mut self, term: &CanonicalTerm) -> Result<i64, ()> {
            self.events.push("canonical-coefficient".to_string());
            Ok(term.coefficient)
        }

        fn linear_term_symbol(&mut self, term: &LinearTerm) -> Result<String, ()> {
            self.events.push("linear-symbol".to_string());
            Ok(term.symbol.clone())
        }

        fn linear_term_coefficient(&mut self, term: &LinearTerm) -> Result<i64, ()> {
            self.events.push("linear-coefficient".to_string());
            Ok(term.coefficient)
        }

        fn quadratic_term_lhs(&mut self, term: &QuadraticTerm) -> Result<String, ()> {
            self.events.push("quadratic-lhs".to_string());
            Ok(term.lhs.clone())
        }

        fn quadratic_term_rhs(&mut self, term: &QuadraticTerm) -> Result<String, ()> {
            self.events.push("quadratic-rhs".to_string());
            Ok(term.rhs.clone())
        }

        fn quadratic_term_coefficient(&mut self, term: &QuadraticTerm) -> Result<i64, ()> {
            self.events.push("quadratic-coefficient".to_string());
            Ok(term.coefficient)
        }

        fn zero_coefficient(&mut self) -> Result<i64, ()> {
            self.events.push("zero-coefficient".to_string());
            Ok(0)
        }

        fn add_coefficients(&mut self, total: &i64, coefficient: &i64) -> Result<i64, ()> {
            self.events.push(format!("add:{total}:{coefficient}"));
            Ok(total + coefficient)
        }

        fn degree_is_one(&mut self, degree: &i64) -> Result<bool, ()> {
            self.events.push(format!("degree-one:{degree}"));
            Ok(*degree == 1)
        }

        fn degree_is_two(&mut self, degree: &i64) -> Result<bool, ()> {
            self.events.push(format!("degree-two:{degree}"));
            Ok(*degree == 2)
        }

        fn powers_len(&mut self, powers: &Vec<(String, i64)>) -> Result<usize, ()> {
            self.events.push("powers-len".to_string());
            Ok(powers.len())
        }

        fn first_power_symbol(&mut self, powers: &Vec<(String, i64)>) -> Result<String, ()> {
            self.events.push("first-symbol".to_string());
            Ok(powers[0].0.clone())
        }

        fn power_keys(&mut self, powers: &Vec<(String, i64)>) -> Result<Vec<String>, ()> {
            self.events.push("power-keys".to_string());
            Ok(powers.iter().map(|(symbol, _)| symbol.clone()).collect())
        }

        fn power_values(&mut self, powers: &Vec<(String, i64)>) -> Result<Vec<i64>, ()> {
            self.events.push("power-values".to_string());
            Ok(powers.iter().map(|(_, power)| *power).collect())
        }

        fn power_is_one(&mut self, power: &i64) -> Result<bool, ()> {
            self.events.push(format!("power-one:{power}"));
            Ok(*power == 1)
        }

        fn power_is_two(&mut self, power: &i64) -> Result<bool, ()> {
            self.events.push(format!("power-two:{power}"));
            Ok(*power == 2)
        }

        fn coefficient_differs_from_zero(&mut self, coefficient: &i64) -> Result<bool, ()> {
            self.events.push(format!("nonzero:{coefficient}"));
            Ok(*coefficient != 0)
        }

        fn new_linear_terms(&mut self) -> Result<Vec<(String, i64)>, ()> {
            self.events.push("new-linear-terms".to_string());
            Ok(Vec::new())
        }

        fn linear_coefficient_or_zero(
            &mut self,
            terms: &Vec<(String, i64)>,
            symbol: &String,
        ) -> Result<i64, ()> {
            self.events.push(format!("linear-get:{symbol}"));
            Ok(terms
                .iter()
                .find(|(candidate, _)| candidate == symbol)
                .map_or(0, |(_, coefficient)| *coefficient))
        }

        fn set_linear_coefficient(
            &mut self,
            terms: &mut Vec<(String, i64)>,
            symbol: &String,
            coefficient: i64,
        ) -> Result<(), ()> {
            self.events
                .push(format!("linear-set:{symbol}:{coefficient}"));
            if let Some((_, current)) = terms.iter_mut().find(|(candidate, _)| candidate == symbol)
            {
                *current = coefficient;
            } else {
                terms.push((symbol.clone(), coefficient));
            }
            Ok(())
        }

        fn build_linear_term(
            &mut self,
            coefficient: i64,
            symbol: String,
        ) -> Result<LinearTerm, ()> {
            self.events
                .push(format!("linear-term:{coefficient}:{symbol}"));
            Ok(LinearTerm {
                coefficient,
                symbol,
            })
        }

        fn build_quadratic_term(
            &mut self,
            coefficient: i64,
            lhs: String,
            rhs: String,
        ) -> Result<QuadraticTerm, ()> {
            self.events
                .push(format!("quadratic-term:{coefficient}:{lhs}:{rhs}"));
            Ok(QuadraticTerm {
                coefficient,
                lhs,
                rhs,
            })
        }

        fn build_linear_polynomial(
            &mut self,
            terms: Vec<LinearTerm>,
            constant: i64,
        ) -> Result<Polynomial, ()> {
            self.events.push(format!("linear-polynomial:{constant}"));
            Ok(Polynomial::Linear { terms, constant })
        }

        fn build_quadratic_polynomial(
            &mut self,
            terms: Vec<QuadraticTerm>,
            linear: Vec<(String, i64)>,
            constant: i64,
        ) -> Result<Polynomial, ()> {
            self.events.push(format!("quadratic-polynomial:{constant}"));
            Ok(Polynomial::Quadratic {
                terms,
                linear,
                constant,
            })
        }

        fn polynomial_constant(&mut self, polynomial: &Polynomial) -> Result<i64, ()> {
            self.events.push("constant".to_string());
            match polynomial {
                Polynomial::Linear { constant, .. } | Polynomial::Quadratic { constant, .. } => {
                    Ok(*constant)
                }
                Polynomial::Canonical(_) => Err(()),
            }
        }

        fn new_powers(&mut self) -> Result<Vec<(String, i64)>, ()> {
            self.events.push("new-powers".to_string());
            Ok(Vec::new())
        }

        fn set_unit_power(
            &mut self,
            powers: &mut Vec<(String, i64)>,
            symbol: &String,
        ) -> Result<(), ()> {
            self.events.push(format!("set-unit:{symbol}"));
            if let Some((_, power)) = powers.iter_mut().find(|(candidate, _)| candidate == symbol) {
                *power = 1;
            } else {
                powers.push((symbol.clone(), 1));
            }
            Ok(())
        }

        fn build_canonical_term(
            &mut self,
            coefficient: i64,
            powers: Vec<(String, i64)>,
        ) -> Result<CanonicalTerm, ()> {
            self.events.push(format!("canonical:{coefficient}"));
            Ok(CanonicalTerm {
                coefficient,
                is_constant: powers.is_empty(),
                degree: powers.iter().map(|(_, power)| *power).sum(),
                powers,
            })
        }

        fn build_canonical_single_term(
            &mut self,
            symbol: String,
            coefficient: i64,
        ) -> Result<CanonicalTerm, ()> {
            self.events
                .push(format!("canonical-single:{symbol}:{coefficient}"));
            Ok(CanonicalTerm {
                coefficient,
                is_constant: false,
                degree: 1,
                powers: vec![(symbol, 1)],
            })
        }

        fn build_canonical_constant_term(&mut self, constant: i64) -> Result<CanonicalTerm, ()> {
            self.events.push(format!("canonical-constant:{constant}"));
            Ok(CanonicalTerm {
                coefficient: constant,
                is_constant: true,
                degree: 0,
                powers: Vec::new(),
            })
        }

        fn build_canonical_polynomial(
            &mut self,
            terms: Vec<CanonicalTerm>,
        ) -> Result<Polynomial, ()> {
            self.events.push("canonical-polynomial".to_string());
            Ok(Polynomial::Canonical(terms))
        }

        fn invalid_linear_conversion(
            &mut self,
            degree: &i64,
            term: &CanonicalTerm,
        ) -> Result<String, ()> {
            self.events.push("invalid-linear".to_string());
            Ok(format!("linear:{degree}:{}", term.coefficient))
        }

        fn invalid_quadratic_degree(
            &mut self,
            degree: &i64,
            term: &CanonicalTerm,
        ) -> Result<String, ()> {
            self.events.push("invalid-quadratic-degree".to_string());
            Ok(format!("quadratic-degree:{degree}:{}", term.coefficient))
        }

        fn invalid_quadratic_shape(&mut self, term: &CanonicalTerm) -> Result<String, ()> {
            self.events.push("invalid-quadratic-shape".to_string());
            Ok(format!("quadratic-shape:{}", term.coefficient))
        }
    }

    fn constant(coefficient: i64) -> CanonicalTerm {
        CanonicalTerm {
            coefficient,
            is_constant: true,
            degree: 0,
            powers: Vec::new(),
        }
    }

    fn canonical_term(coefficient: i64, powers: &[(&str, i64)]) -> CanonicalTerm {
        CanonicalTerm {
            coefficient,
            is_constant: false,
            degree: powers.iter().map(|(_, power)| *power).sum(),
            powers: powers
                .iter()
                .map(|(symbol, power)| ((*symbol).to_string(), *power))
                .collect(),
        }
    }

    #[test]
    fn canonical_to_linear_preserves_protocol_and_factory_order() {
        let source = Polynomial::Canonical(vec![constant(2), canonical_term(3, &[("x", 1)])]);
        let mut runtime = Runtime::default();

        let result = convert_canonical_to_linear(&source, &mut runtime).unwrap();

        assert_eq!(
            result,
            Polynomial::Linear {
                terms: vec![LinearTerm {
                    coefficient: 3,
                    symbol: "x".to_string(),
                }],
                constant: 2,
            }
        );
        assert_eq!(
            runtime.events,
            vec![
                "zero-coefficient",
                "terms-cursor",
                "next-canonical",
                "is-constant",
                "canonical-coefficient",
                "add:0:2",
                "next-canonical",
                "is-constant",
                "degree",
                "powers",
                "degree-one:1",
                "powers-len",
                "first-symbol",
                "canonical-coefficient",
                "linear-term:3:x",
                "next-canonical",
                "linear-polynomial:2",
            ]
        );
    }

    #[test]
    fn canonical_to_quadratic_combines_linear_terms_and_builds_cross_terms() {
        let source = Polynomial::Canonical(vec![
            canonical_term(2, &[("x", 1)]),
            canonical_term(5, &[("x", 1), ("y", 1)]),
            canonical_term(3, &[("x", 1)]),
        ]);
        let mut runtime = Runtime::default();

        let result = convert_canonical_to_quadratic(&source, &mut runtime).unwrap();

        assert_eq!(
            result,
            Polynomial::Quadratic {
                terms: vec![QuadraticTerm {
                    coefficient: 5,
                    lhs: "x".to_string(),
                    rhs: "y".to_string(),
                }],
                linear: vec![("x".to_string(), 5)],
                constant: 0,
            }
        );
        assert!(runtime.events.contains(&"add:0:2".to_string()));
        assert!(runtime.events.contains(&"add:2:3".to_string()));
        assert!(runtime.events.contains(&"quadratic-term:5:x:y".to_string()));
    }

    #[test]
    fn reverse_conversions_preserve_items_before_constant() {
        let linear = Polynomial::Linear {
            terms: vec![LinearTerm {
                coefficient: 3,
                symbol: "x".to_string(),
            }],
            constant: 4,
        };
        let quadratic = Polynomial::Quadratic {
            terms: vec![QuadraticTerm {
                coefficient: 5,
                lhs: "x".to_string(),
                rhs: "y".to_string(),
            }],
            linear: vec![("z".to_string(), 2)],
            constant: 7,
        };
        let mut linear_runtime = Runtime::default();
        let mut quadratic_runtime = Runtime::default();

        let linear_result = convert_linear_to_canonical(&linear, &mut linear_runtime).unwrap();
        let quadratic_result =
            convert_quadratic_to_canonical(&quadratic, &mut quadratic_runtime).unwrap();

        assert_eq!(
            linear_result,
            Polynomial::Canonical(vec![
                CanonicalTerm {
                    coefficient: 3,
                    is_constant: false,
                    degree: 1,
                    powers: vec![("x".to_string(), 1)],
                },
                constant(4),
            ])
        );
        assert_eq!(
            quadratic_result,
            Polynomial::Canonical(vec![
                CanonicalTerm {
                    coefficient: 5,
                    is_constant: false,
                    degree: 2,
                    powers: vec![("x".to_string(), 1), ("y".to_string(), 1)],
                },
                CanonicalTerm {
                    coefficient: 2,
                    is_constant: false,
                    degree: 1,
                    powers: vec![("z".to_string(), 1)],
                },
                constant(7),
            ])
        );
        assert!(
            linear_runtime
                .events
                .contains(&"linear-coefficient".to_string())
        );
        assert!(
            quadratic_runtime
                .events
                .contains(&"quadratic-coefficient".to_string())
        );
    }

    #[test]
    fn invalid_shape_stops_before_later_terms_are_read() {
        let source = Polynomial::Canonical(vec![
            canonical_term(1, &[("x", 2)]),
            canonical_term(2, &[("y", 1)]),
        ]);
        let mut runtime = Runtime::default();

        let result = convert_canonical_to_linear(&source, &mut runtime);

        assert_eq!(
            result,
            Err(PolynomialConversionError::Invalid("linear:2:1".to_string()))
        );
        assert_eq!(
            runtime
                .events
                .iter()
                .filter(|event| *event == "next-canonical")
                .count(),
            1
        );
    }
}
