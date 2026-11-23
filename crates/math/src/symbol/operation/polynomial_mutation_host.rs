//! 宿主可变多项式容器变更协议。
//! Host mutable-polynomial container mutation protocol.
//!
//! Rust 负责容器操作、常数重置和线性系数累加的分支与调用顺序；宿主只提供列表、
//! 映射和 Python 数值协议。Rust owns container operations, constant reset, and the
//! branch/call order for linear-coefficient accumulation; the host supplies only list,
//! mapping, and Python numeric protocols.

/// 多项式容器变更错误。
/// Polynomial-container mutation error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolynomialMutationError<E> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(E),
}

/// 可变多项式容器所需的宿主协议。
/// Host protocol required by mutable-polynomial containers.
pub trait PolynomialMutationHostRuntime {
    /// 项容器句柄。
    /// Term-container handle.
    type Terms;
    /// 线性项映射句柄。
    /// Linear-term mapping handle.
    type Mapping;
    /// 项句柄。
    /// Term handle.
    type Term;
    /// 映射键句柄。
    /// Mapping-key handle.
    type Key;
    /// 数值句柄。
    /// Numeric handle.
    type Value;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 按宿主列表协议追加项。
    /// Append a term through the host list protocol.
    fn append_term(&mut self, terms: &Self::Terms, term: Self::Term) -> Result<(), Self::Error>;

    /// 按宿主列表协议移除首个相等项。
    /// Remove the first equal term through the host list protocol.
    fn remove_term(&mut self, terms: &Self::Terms, term: &Self::Term) -> Result<(), Self::Error>;

    /// 清空项容器。
    /// Clear the term container.
    fn clear_terms(&mut self, terms: &Self::Terms) -> Result<(), Self::Error>;

    /// 清空线性项映射。
    /// Clear the linear-term mapping.
    fn clear_mapping(&mut self, mapping: &Self::Mapping) -> Result<(), Self::Error>;

    /// 创建公开常数的零点。
    /// Create the public zero constant.
    fn zero_constant(&mut self) -> Result<Self::Value, Self::Error>;

    /// 按既有原位加法协议累加常数。
    /// Accumulate a constant through the established in-place-addition protocol.
    fn add_constant_value(
        &mut self,
        current: &Self::Value,
        value: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    /// 按既有映射协议读取系数，缺失时返回公开零值。
    /// Read a coefficient through the established mapping protocol, using the public
    /// zero when absent.
    fn linear_coefficient_or_zero(
        &mut self,
        mapping: &Self::Mapping,
        key: &Self::Key,
    ) -> Result<Self::Value, Self::Error>;

    /// 按既有数值加法协议相加线性系数。
    /// Add linear coefficients through the established numeric-addition protocol.
    fn add_linear_coefficient_value(
        &mut self,
        current: &Self::Value,
        coefficient: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    /// 按既有映射协议写入线性系数。
    /// Publish a linear coefficient through the established mapping protocol.
    fn set_linear_coefficient(
        &mut self,
        mapping: &Self::Mapping,
        key: Self::Key,
        value: Self::Value,
    ) -> Result<(), Self::Error>;
}

/// 向可变多项式追加一项。
/// Append one term to a mutable polynomial.
pub fn add_polynomial_term<R>(
    terms: &R::Terms,
    term: R::Term,
    runtime: &mut R,
) -> Result<(), PolynomialMutationError<R::Error>>
where
    R: PolynomialMutationHostRuntime,
{
    runtime
        .append_term(terms, term)
        .map_err(PolynomialMutationError::Host)
}

/// 从可变多项式移除首个相等项。
/// Remove the first equal term from a mutable polynomial.
pub fn remove_polynomial_term<R>(
    terms: &R::Terms,
    term: &R::Term,
    runtime: &mut R,
) -> Result<(), PolynomialMutationError<R::Error>>
where
    R: PolynomialMutationHostRuntime,
{
    runtime
        .remove_term(terms, term)
        .map_err(PolynomialMutationError::Host)
}

/// 清空标准多项式的全部项。
/// Clear every term from a canonical polynomial.
pub fn clear_canonical_polynomial<R>(
    terms: &R::Terms,
    runtime: &mut R,
) -> Result<(), PolynomialMutationError<R::Error>>
where
    R: PolynomialMutationHostRuntime,
{
    runtime
        .clear_terms(terms)
        .map_err(PolynomialMutationError::Host)
}

/// 清空线性多项式并返回新的公开零常数。
/// Clear a linear polynomial and return its new public zero constant.
pub fn clear_linear_polynomial<R>(
    terms: &R::Terms,
    runtime: &mut R,
) -> Result<R::Value, PolynomialMutationError<R::Error>>
where
    R: PolynomialMutationHostRuntime,
{
    runtime
        .clear_terms(terms)
        .map_err(PolynomialMutationError::Host)?;
    runtime
        .zero_constant()
        .map_err(PolynomialMutationError::Host)
}

/// 清空二次多项式并返回新的公开零常数。
/// Clear a quadratic polynomial and return its new public zero constant.
pub fn clear_quadratic_polynomial<R>(
    quadratic_terms: &R::Terms,
    linear_terms: &R::Mapping,
    runtime: &mut R,
) -> Result<R::Value, PolynomialMutationError<R::Error>>
where
    R: PolynomialMutationHostRuntime,
{
    runtime
        .clear_terms(quadratic_terms)
        .map_err(PolynomialMutationError::Host)?;
    runtime
        .clear_mapping(linear_terms)
        .map_err(PolynomialMutationError::Host)?;
    runtime
        .zero_constant()
        .map_err(PolynomialMutationError::Host)
}

/// 按原位加法协议累加多项式常数。
/// Accumulate a polynomial constant through the in-place-addition protocol.
pub fn add_polynomial_constant<R>(
    current: &R::Value,
    value: &R::Value,
    runtime: &mut R,
) -> Result<R::Value, PolynomialMutationError<R::Error>>
where
    R: PolynomialMutationHostRuntime,
{
    runtime
        .add_constant_value(current, value)
        .map_err(PolynomialMutationError::Host)
}

/// 读取、相加并写回一项线性系数。
/// Read, add, and publish one linear coefficient.
pub fn accumulate_linear_coefficient<R>(
    mapping: &R::Mapping,
    key: R::Key,
    coefficient: &R::Value,
    runtime: &mut R,
) -> Result<(), PolynomialMutationError<R::Error>>
where
    R: PolynomialMutationHostRuntime,
{
    let current = runtime
        .linear_coefficient_or_zero(mapping, &key)
        .map_err(PolynomialMutationError::Host)?;
    let value = runtime
        .add_linear_coefficient_value(&current, coefficient)
        .map_err(PolynomialMutationError::Host)?;
    runtime
        .set_linear_coefficient(mapping, key, value)
        .map_err(PolynomialMutationError::Host)
}

#[cfg(test)]
mod tests {
    use super::{
        PolynomialMutationError, PolynomialMutationHostRuntime, accumulate_linear_coefficient,
        add_polynomial_constant, add_polynomial_term, clear_linear_polynomial,
        clear_quadratic_polynomial, remove_polynomial_term,
    };

    #[derive(Default)]
    struct Runtime {
        events: Vec<&'static str>,
        fail_at: Option<&'static str>,
    }

    impl Runtime {
        fn record(&mut self, event: &'static str) -> Result<(), &'static str> {
            self.events.push(event);
            if self.fail_at == Some(event) {
                Err(event)
            } else {
                Ok(())
            }
        }
    }

    impl PolynomialMutationHostRuntime for Runtime {
        type Terms = String;
        type Mapping = String;
        type Term = &'static str;
        type Key = &'static str;
        type Value = i64;
        type Error = &'static str;

        fn append_term(&mut self, _terms: &String, _term: Self::Term) -> Result<(), Self::Error> {
            self.record("append")
        }

        fn remove_term(
            &mut self,
            _terms: &String,
            _term: &&'static str,
        ) -> Result<(), Self::Error> {
            self.record("remove")
        }

        fn clear_terms(&mut self, _terms: &String) -> Result<(), Self::Error> {
            self.record("clear-terms")
        }

        fn clear_mapping(&mut self, _mapping: &String) -> Result<(), Self::Error> {
            self.record("clear-mapping")
        }

        fn zero_constant(&mut self) -> Result<Self::Value, Self::Error> {
            self.record("zero-constant")?;
            Ok(0)
        }

        fn add_constant_value(
            &mut self,
            current: &Self::Value,
            value: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.record("add-constant")?;
            Ok(current + value)
        }

        fn linear_coefficient_or_zero(
            &mut self,
            _mapping: &Self::Mapping,
            _key: &Self::Key,
        ) -> Result<Self::Value, Self::Error> {
            self.record("read-coefficient")?;
            Ok(2)
        }

        fn add_linear_coefficient_value(
            &mut self,
            current: &Self::Value,
            coefficient: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.record("add-coefficient")?;
            Ok(current + coefficient)
        }

        fn set_linear_coefficient(
            &mut self,
            _mapping: &Self::Mapping,
            _key: Self::Key,
            _value: Self::Value,
        ) -> Result<(), Self::Error> {
            self.record("set-coefficient")
        }
    }

    #[test]
    fn term_mutation_preserves_host_operation() {
        let mut runtime = Runtime::default();
        add_polynomial_term(&String::new(), "x", &mut runtime).unwrap();
        remove_polynomial_term(&String::new(), &"x", &mut runtime).unwrap();
        assert_eq!(runtime.events, ["append", "remove"]);
    }

    #[test]
    fn clearing_polynomials_preserves_order_and_failure_point() {
        let mut linear = Runtime::default();
        assert_eq!(
            clear_linear_polynomial(&String::new(), &mut linear).unwrap(),
            0
        );
        assert_eq!(linear.events, ["clear-terms", "zero-constant"]);

        let mut quadratic = Runtime {
            fail_at: Some("clear-mapping"),
            ..Runtime::default()
        };
        assert_eq!(
            clear_quadratic_polynomial(&String::new(), &String::new(), &mut quadratic),
            Err(PolynomialMutationError::Host("clear-mapping"))
        );
        assert_eq!(quadratic.events, ["clear-terms", "clear-mapping"]);
    }

    #[test]
    fn constants_and_linear_coefficients_use_distinct_numeric_protocols() {
        let mut runtime = Runtime::default();
        assert_eq!(add_polynomial_constant(&3, &4, &mut runtime).unwrap(), 7);
        accumulate_linear_coefficient(&String::new(), "x", &4, &mut runtime).unwrap();
        assert_eq!(
            runtime.events,
            [
                "add-constant",
                "read-coefficient",
                "add-coefficient",
                "set-coefficient",
            ]
        );

        let mut failing = Runtime {
            fail_at: Some("add-coefficient"),
            ..Runtime::default()
        };
        assert_eq!(
            accumulate_linear_coefficient(&String::new(), "x", &4, &mut failing),
            Err(PolynomialMutationError::Host("add-coefficient"))
        );
        assert_eq!(failing.events, ["read-coefficient", "add-coefficient"]);
    }
}
