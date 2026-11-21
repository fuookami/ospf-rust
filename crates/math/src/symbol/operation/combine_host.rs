//! 宿主可变标准多项式组合协议。
//! Host mutable canonical-polynomial combination protocol.
//!
//! Rust 负责空集合分支、零元与单位元初始化、累加顺序及分配乘法遍历；宿主只提供
//! Python/外部对象的真值、迭代、项读取、乘法、加法和多项式构造协议。
//! Rust owns empty-collection branches, identity initialization, accumulation order, and
//! distributive traversal; the host only supplies truthiness, iteration, term access,
//! multiplication, addition, and polynomial construction protocols.

/// 可变多项式组合操作。
/// Mutable polynomial combination operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MutablePolynomialOperation {
    /// 多项式求和。
    /// Polynomial sum.
    Sum,
    /// 多项式乘积。
    /// Polynomial product.
    Product,
}

/// 可变多项式组合错误。
/// Mutable polynomial combination error.
#[derive(Debug, PartialEq, Eq)]
pub enum MutablePolynomialCombineError<E> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(E),
    /// 工厂不受支持，并记录集合是否为空。
    /// Unsupported factory, including whether the collection was empty.
    UnsupportedFactory {
        /// 请求的操作。
        /// Requested operation.
        operation: MutablePolynomialOperation,
        /// 集合是否为空。
        /// Whether the collection was empty.
        empty: bool,
    },
}

/// 可变标准多项式组合所需的宿主协议。
/// Host protocol required for mutable canonical-polynomial combination.
pub trait MutablePolynomialHostRuntime {
    /// 多项式集合句柄。
    /// Polynomial-collection handle.
    type PolynomialCollection;
    /// 多项式句柄。
    /// Polynomial handle.
    type Polynomial;
    /// 单项式句柄。
    /// Monomial handle.
    type Term;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 按公开对象协议读取集合真值。
    /// Read collection truthiness through the public object protocol.
    fn polynomials_are_nonempty(
        &mut self,
        polynomials: &Self::PolynomialCollection,
    ) -> Result<bool, Self::Error>;

    /// 按宿主公开迭代协议收集多项式。
    /// Collect polynomials through the host's public iteration protocol.
    fn into_polynomials(
        &mut self,
        polynomials: Self::PolynomialCollection,
    ) -> Result<Vec<Self::Polynomial>, Self::Error>;

    /// 构造加法零元。
    /// Construct the additive identity.
    fn zero_polynomial(&mut self) -> Result<Self::Polynomial, Self::Error>;

    /// 构造乘法单位元。
    /// Construct the multiplicative identity.
    fn one_polynomial(&mut self) -> Result<Self::Polynomial, Self::Error>;

    /// 按宿主加法协议累加多项式。
    /// Accumulate polynomials through the host addition protocol.
    fn add_polynomials(
        &mut self,
        left: &Self::Polynomial,
        right: &Self::Polynomial,
    ) -> Result<Self::Polynomial, Self::Error>;

    /// 读取多项式当前项序列。
    /// Read a polynomial's current term sequence.
    fn polynomial_terms(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Vec<Self::Term>, Self::Error>;

    /// 按宿主单项式乘法协议相乘。
    /// Multiply terms through the host monomial-multiplication protocol.
    fn multiply_terms(
        &mut self,
        left: &Self::Term,
        right: &Self::Term,
    ) -> Result<Self::Term, Self::Error>;

    /// 使用既有工厂入口构造多项式。
    /// Construct a polynomial through the established factory entry.
    fn build_polynomial(&mut self, terms: Vec<Self::Term>)
    -> Result<Self::Polynomial, Self::Error>;
}

/// 按既有顺序求和多个标准多项式。
/// Sum canonical polynomials in the established order.
pub fn sum_mutable_polynomials<R>(
    polynomials: R::PolynomialCollection,
    factory_supported: bool,
    runtime: &mut R,
) -> Result<R::Polynomial, MutablePolynomialCombineError<R::Error>>
where
    R: MutablePolynomialHostRuntime,
{
    let nonempty = runtime
        .polynomials_are_nonempty(&polynomials)
        .map_err(MutablePolynomialCombineError::Host)?;
    if !factory_supported {
        return Err(MutablePolynomialCombineError::UnsupportedFactory {
            operation: MutablePolynomialOperation::Sum,
            empty: !nonempty,
        });
    }

    let mut result = runtime
        .zero_polynomial()
        .map_err(MutablePolynomialCombineError::Host)?;
    if !nonempty {
        return Ok(result);
    }

    for polynomial in runtime
        .into_polynomials(polynomials)
        .map_err(MutablePolynomialCombineError::Host)?
    {
        result = runtime
            .add_polynomials(&result, &polynomial)
            .map_err(MutablePolynomialCombineError::Host)?;
    }
    Ok(result)
}

/// 按既有分配顺序计算多个标准多项式的乘积。
/// Multiply canonical polynomials in the established distributive order.
pub fn product_mutable_polynomials<R>(
    polynomials: R::PolynomialCollection,
    factory_supported: bool,
    runtime: &mut R,
) -> Result<R::Polynomial, MutablePolynomialCombineError<R::Error>>
where
    R: MutablePolynomialHostRuntime,
{
    let nonempty = runtime
        .polynomials_are_nonempty(&polynomials)
        .map_err(MutablePolynomialCombineError::Host)?;
    if !factory_supported {
        return Err(MutablePolynomialCombineError::UnsupportedFactory {
            operation: MutablePolynomialOperation::Product,
            empty: !nonempty,
        });
    }

    let mut result = runtime
        .one_polynomial()
        .map_err(MutablePolynomialCombineError::Host)?;
    if !nonempty {
        return Ok(result);
    }

    for polynomial in runtime
        .into_polynomials(polynomials)
        .map_err(MutablePolynomialCombineError::Host)?
    {
        result = multiply_polynomials(&result, &polynomial, runtime)?;
    }
    Ok(result)
}

fn multiply_polynomials<R>(
    left: &R::Polynomial,
    right: &R::Polynomial,
    runtime: &mut R,
) -> Result<R::Polynomial, MutablePolynomialCombineError<R::Error>>
where
    R: MutablePolynomialHostRuntime,
{
    let left_terms = runtime
        .polynomial_terms(left)
        .map_err(MutablePolynomialCombineError::Host)?;
    let right_terms = runtime
        .polynomial_terms(right)
        .map_err(MutablePolynomialCombineError::Host)?;
    let mut terms = Vec::new();
    for left_term in left_terms {
        for right_term in &right_terms {
            terms.push(
                runtime
                    .multiply_terms(&left_term, right_term)
                    .map_err(MutablePolynomialCombineError::Host)?,
            );
        }
    }
    runtime
        .build_polynomial(terms)
        .map_err(MutablePolynomialCombineError::Host)
}

#[cfg(test)]
mod tests {
    use super::{
        MutablePolynomialCombineError, MutablePolynomialHostRuntime, MutablePolynomialOperation,
        product_mutable_polynomials, sum_mutable_polynomials,
    };

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Collection {
        truthy: bool,
        polynomials: Vec<Polynomial>,
    }

    type Polynomial = Vec<i64>;

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
    }

    impl MutablePolynomialHostRuntime for Runtime {
        type PolynomialCollection = Collection;
        type Polynomial = Polynomial;
        type Term = i64;
        type Error = ();

        fn polynomials_are_nonempty(
            &mut self,
            polynomials: &Collection,
        ) -> Result<bool, Self::Error> {
            self.events.push("truthiness".to_string());
            Ok(polynomials.truthy)
        }

        fn into_polynomials(
            &mut self,
            polynomials: Collection,
        ) -> Result<Vec<Polynomial>, Self::Error> {
            self.events.push("iterate".to_string());
            Ok(polynomials.polynomials)
        }

        fn zero_polynomial(&mut self) -> Result<Polynomial, Self::Error> {
            self.events.push("zero".to_string());
            Ok(Vec::new())
        }

        fn one_polynomial(&mut self) -> Result<Polynomial, Self::Error> {
            self.events.push("one".to_string());
            Ok(vec![1])
        }

        fn add_polynomials(
            &mut self,
            left: &Polynomial,
            right: &Polynomial,
        ) -> Result<Polynomial, Self::Error> {
            self.events.push(format!("add:{left:?}:{right:?}"));
            Ok(right.clone())
        }

        fn polynomial_terms(&mut self, polynomial: &Polynomial) -> Result<Vec<i64>, Self::Error> {
            self.events.push(format!("terms:{polynomial:?}"));
            Ok(polynomial.clone())
        }

        fn multiply_terms(&mut self, left: &i64, right: &i64) -> Result<i64, Self::Error> {
            self.events.push(format!("multiply:{left}:{right}"));
            Ok(left * 10 + right)
        }

        fn build_polynomial(&mut self, terms: Vec<i64>) -> Result<Polynomial, Self::Error> {
            self.events.push(format!("build:{terms:?}"));
            Ok(terms)
        }
    }

    #[test]
    fn sum_starts_at_zero_then_adds_in_collection_order() {
        let mut runtime = Runtime::default();
        let result = sum_mutable_polynomials(
            Collection {
                truthy: true,
                polynomials: vec![vec![2], vec![3]],
            },
            true,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(result, vec![3]);
        assert_eq!(
            runtime.events,
            vec!["truthiness", "zero", "iterate", "add:[]:[2]", "add:[2]:[3]"]
        );
    }

    #[test]
    fn product_preserves_left_outer_right_inner_order() {
        let mut runtime = Runtime::default();
        let result = product_mutable_polynomials(
            Collection {
                truthy: true,
                polynomials: vec![vec![2, 3], vec![4, 5]],
            },
            true,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(result, vec![124, 125, 134, 135]);
        assert_eq!(
            runtime.events,
            vec![
                "truthiness",
                "one",
                "iterate",
                "terms:[1]",
                "terms:[2, 3]",
                "multiply:1:2",
                "multiply:1:3",
                "build:[12, 13]",
                "terms:[12, 13]",
                "terms:[4, 5]",
                "multiply:12:4",
                "multiply:12:5",
                "multiply:13:4",
                "multiply:13:5",
                "build:[124, 125, 134, 135]",
            ]
        );
    }

    #[test]
    fn empty_collections_return_identities_without_iteration() {
        let mut sum_runtime = Runtime::default();
        let sum = sum_mutable_polynomials(
            Collection {
                truthy: false,
                polynomials: vec![vec![9]],
            },
            true,
            &mut sum_runtime,
        )
        .unwrap();

        assert!(sum.is_empty());
        assert_eq!(sum_runtime.events, vec!["truthiness", "zero"]);

        let mut product_runtime = Runtime::default();
        let product = product_mutable_polynomials(
            Collection {
                truthy: false,
                polynomials: vec![vec![9]],
            },
            true,
            &mut product_runtime,
        )
        .unwrap();

        assert_eq!(product, vec![1]);
        assert_eq!(product_runtime.events, vec!["truthiness", "one"]);
    }

    #[test]
    fn unsupported_factory_is_checked_after_collection_truthiness() {
        let mut runtime = Runtime::default();
        let result = sum_mutable_polynomials(
            Collection {
                truthy: false,
                polynomials: vec![vec![1]],
            },
            false,
            &mut runtime,
        );

        assert_eq!(
            result,
            Err(MutablePolynomialCombineError::UnsupportedFactory {
                operation: MutablePolynomialOperation::Sum,
                empty: true,
            })
        );
        assert_eq!(runtime.events, vec!["truthiness"]);
    }
}
