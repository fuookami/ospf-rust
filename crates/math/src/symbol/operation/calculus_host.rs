//! 宿主标准多项式微积分协议。
//! Host canonical-polynomial calculus protocol.
//!
//! Rust 负责变量查找、项遍历、求导与积分公式、项构建顺序和空导数回退；宿主只提供
//! Python/外部对象的属性、映射、运算符、工厂、比较及异常协议。
//! Rust owns variable lookup, term traversal, derivative/integral formulas, construction
//! order, and empty-derivative fallback; the host only supplies object property, mapping,
//! operator, factory, comparison, and exception protocols.

/// 标准多项式微积分错误。
/// Canonical-polynomial calculus error.
#[derive(Debug, PartialEq, Eq)]
pub enum CanonicalCalculusError<E> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(E),
    /// 积分变量不在多项式中。
    /// The integration variable is absent from the polynomial.
    VariableNotFound,
}

/// 标准多项式求导与积分所需的宿主协议。
/// Host protocol required for canonical-polynomial differentiation and integration.
pub trait CanonicalCalculusHostRuntime {
    /// 多项式句柄。
    /// Polynomial handle.
    type Polynomial;
    /// 单项式句柄。
    /// Monomial handle.
    type Term;
    /// 符号幂次映射句柄。
    /// Symbol-power mapping handle.
    type Powers;
    /// 符号句柄。
    /// Symbol handle.
    type Symbol;
    /// 幂次句柄。
    /// Power handle.
    type Power;
    /// 系数句柄。
    /// Coefficient handle.
    type Coefficient;
    /// 变量查询句柄。
    /// Variable-query handle.
    type Variable;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 读取多项式的单项式序列。
    /// Read a polynomial's monomial sequence.
    fn polynomial_terms(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Vec<Self::Term>, Self::Error>;

    /// 读取多项式的符号序列。
    /// Read a polynomial's symbol sequence.
    fn polynomial_symbols(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Vec<Self::Symbol>, Self::Error>;

    /// 读取单项式系数。
    /// Read a monomial coefficient.
    fn term_coefficient(&mut self, term: &Self::Term) -> Result<Self::Coefficient, Self::Error>;

    /// 读取单项式符号幂次映射。
    /// Read a monomial's symbol-power mapping.
    fn term_powers(&mut self, term: &Self::Term) -> Result<Self::Powers, Self::Error>;

    /// 按映射迭代顺序读取符号与幂次。
    /// Read symbols and powers in mapping iteration order.
    #[allow(clippy::type_complexity)]
    fn powers_entries(
        &mut self,
        powers: &Self::Powers,
    ) -> Result<Vec<(Self::Symbol, Self::Power)>, Self::Error>;

    /// 判断符号是否匹配查询变量的名称或显示名称。
    /// Check whether a symbol matches the query by name or display name.
    fn symbol_matches_variable(
        &mut self,
        symbol: &Self::Symbol,
        variable: &Self::Variable,
    ) -> Result<bool, Self::Error>;

    /// 判断幂次是否等于零。
    /// Check whether a power is zero.
    fn power_is_zero(&mut self, power: &Self::Power) -> Result<bool, Self::Error>;

    /// 判断幂次是否等于一。
    /// Check whether a power is one.
    fn power_is_one(&mut self, power: &Self::Power) -> Result<bool, Self::Error>;

    /// 按既有顺序把系数乘以目标幂次。
    /// Multiply a coefficient by the target power in the established order.
    fn multiply_coefficient_by_power(
        &mut self,
        coefficient: &Self::Coefficient,
        power: &Self::Power,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 复制符号幂次映射。
    /// Copy a symbol-power mapping.
    fn copy_powers(&mut self, powers: &Self::Powers) -> Result<Self::Powers, Self::Error>;

    /// 从映射中删除目标符号。
    /// Remove the target symbol from a mapping.
    fn remove_power(
        &mut self,
        powers: &mut Self::Powers,
        symbol: &Self::Symbol,
    ) -> Result<(), Self::Error>;

    /// 把幂次减一。
    /// Decrement a power.
    fn decrement_power(&mut self, power: &Self::Power) -> Result<Self::Power, Self::Error>;

    /// 把幂次加一。
    /// Increment a power.
    fn increment_power(&mut self, power: &Self::Power) -> Result<Self::Power, Self::Error>;

    /// 读取目标符号幂次，缺失时返回零。
    /// Read the target power, returning zero when absent.
    fn get_power_or_zero(
        &mut self,
        powers: &Self::Powers,
        symbol: &Self::Symbol,
    ) -> Result<Self::Power, Self::Error>;

    /// 写入目标符号幂次。
    /// Set the target symbol power.
    fn set_power(
        &mut self,
        powers: &mut Self::Powers,
        symbol: &Self::Symbol,
        power: Self::Power,
    ) -> Result<(), Self::Error>;

    /// 按既有幂次除以系数。
    /// Divide a coefficient by an established power.
    fn divide_coefficient_by_power(
        &mut self,
        coefficient: &Self::Coefficient,
        power: &Self::Power,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 使用既有工厂关键字构造单项式。
    /// Construct a monomial through the established factory entry.
    fn build_monomial(
        &mut self,
        coefficient: Self::Coefficient,
        powers: Self::Powers,
    ) -> Result<Self::Term, Self::Error>;

    /// 使用既有工厂入口构造多项式。
    /// Construct a polynomial through the established factory entry.
    fn build_polynomial(&mut self, terms: Vec<Self::Term>)
    -> Result<Self::Polynomial, Self::Error>;

    /// 使用既有工厂入口构造零多项式。
    /// Construct the zero polynomial through the established factory entry.
    fn zero_polynomial(&mut self) -> Result<Self::Polynomial, Self::Error>;
}

/// 按既有单项式顺序对指定变量求导。
/// Differentiate with respect to a variable in the established monomial order.
pub fn differentiate_canonical_polynomial<R>(
    polynomial: &R::Polynomial,
    variable: &R::Variable,
    runtime: &mut R,
) -> Result<R::Polynomial, CanonicalCalculusError<R::Error>>
where
    R: CanonicalCalculusHostRuntime,
{
    let mut result = Vec::new();
    for term in runtime
        .polynomial_terms(polynomial)
        .map_err(CanonicalCalculusError::Host)?
    {
        let powers = runtime
            .term_powers(&term)
            .map_err(CanonicalCalculusError::Host)?;
        let entries = runtime
            .powers_entries(&powers)
            .map_err(CanonicalCalculusError::Host)?;
        let mut target = None;
        for (symbol, power) in entries {
            if runtime
                .symbol_matches_variable(&symbol, variable)
                .map_err(CanonicalCalculusError::Host)?
            {
                target = Some((symbol, power));
                break;
            }
        }
        let Some((target_symbol, target_power)) = target else {
            continue;
        };
        if runtime
            .power_is_zero(&target_power)
            .map_err(CanonicalCalculusError::Host)?
        {
            continue;
        }

        let coefficient = runtime
            .term_coefficient(&term)
            .map_err(CanonicalCalculusError::Host)?;
        let new_coefficient = runtime
            .multiply_coefficient_by_power(&coefficient, &target_power)
            .map_err(CanonicalCalculusError::Host)?;
        let mut new_powers = runtime
            .copy_powers(&powers)
            .map_err(CanonicalCalculusError::Host)?;
        if runtime
            .power_is_one(&target_power)
            .map_err(CanonicalCalculusError::Host)?
        {
            runtime
                .remove_power(&mut new_powers, &target_symbol)
                .map_err(CanonicalCalculusError::Host)?;
        } else {
            let decremented = runtime
                .decrement_power(&target_power)
                .map_err(CanonicalCalculusError::Host)?;
            runtime
                .set_power(&mut new_powers, &target_symbol, decremented)
                .map_err(CanonicalCalculusError::Host)?;
        }
        result.push(
            runtime
                .build_monomial(new_coefficient, new_powers)
                .map_err(CanonicalCalculusError::Host)?,
        );
    }

    if result.is_empty() {
        runtime
            .zero_polynomial()
            .map_err(CanonicalCalculusError::Host)
    } else {
        runtime
            .build_polynomial(result)
            .map_err(CanonicalCalculusError::Host)
    }
}

/// 按既有单项式顺序对指定变量积分。
/// Integrate with respect to a variable in the established monomial order.
pub fn integrate_canonical_polynomial<R>(
    polynomial: &R::Polynomial,
    variable: &R::Variable,
    runtime: &mut R,
) -> Result<R::Polynomial, CanonicalCalculusError<R::Error>>
where
    R: CanonicalCalculusHostRuntime,
{
    let mut target_symbol = None;
    for symbol in runtime
        .polynomial_symbols(polynomial)
        .map_err(CanonicalCalculusError::Host)?
    {
        if runtime
            .symbol_matches_variable(&symbol, variable)
            .map_err(CanonicalCalculusError::Host)?
        {
            target_symbol = Some(symbol);
            break;
        }
    }
    let target_symbol = target_symbol.ok_or(CanonicalCalculusError::VariableNotFound)?;

    let mut result = Vec::new();
    for term in runtime
        .polynomial_terms(polynomial)
        .map_err(CanonicalCalculusError::Host)?
    {
        let powers = runtime
            .term_powers(&term)
            .map_err(CanonicalCalculusError::Host)?;
        let power = runtime
            .get_power_or_zero(&powers, &target_symbol)
            .map_err(CanonicalCalculusError::Host)?;
        let next_power = runtime
            .increment_power(&power)
            .map_err(CanonicalCalculusError::Host)?;
        let coefficient = runtime
            .term_coefficient(&term)
            .map_err(CanonicalCalculusError::Host)?;
        let new_coefficient = runtime
            .divide_coefficient_by_power(&coefficient, &next_power)
            .map_err(CanonicalCalculusError::Host)?;
        let mut new_powers = runtime
            .copy_powers(&powers)
            .map_err(CanonicalCalculusError::Host)?;
        runtime
            .set_power(&mut new_powers, &target_symbol, next_power)
            .map_err(CanonicalCalculusError::Host)?;
        result.push(
            runtime
                .build_monomial(new_coefficient, new_powers)
                .map_err(CanonicalCalculusError::Host)?,
        );
    }
    runtime
        .build_polynomial(result)
        .map_err(CanonicalCalculusError::Host)
}

#[cfg(test)]
mod tests {
    use super::{
        CanonicalCalculusError, CanonicalCalculusHostRuntime, differentiate_canonical_polynomial,
        integrate_canonical_polynomial,
    };

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Symbol {
        X,
        Y,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Term {
        coefficient: i64,
        powers: Vec<(Symbol, i64)>,
    }

    type Polynomial = Vec<Term>;

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
    }

    impl CanonicalCalculusHostRuntime for Runtime {
        type Polynomial = Polynomial;
        type Term = Term;
        type Powers = Vec<(Symbol, i64)>;
        type Symbol = Symbol;
        type Power = i64;
        type Coefficient = i64;
        type Variable = String;
        type Error = ();

        fn polynomial_terms(&mut self, polynomial: &Polynomial) -> Result<Vec<Term>, Self::Error> {
            Ok(polynomial.clone())
        }

        fn polynomial_symbols(
            &mut self,
            polynomial: &Polynomial,
        ) -> Result<Vec<Symbol>, Self::Error> {
            let mut symbols = Vec::new();
            for term in polynomial {
                for (symbol, _) in &term.powers {
                    if !symbols.contains(symbol) {
                        symbols.push(symbol.clone());
                    }
                }
            }
            Ok(symbols)
        }

        fn term_coefficient(&mut self, term: &Term) -> Result<i64, Self::Error> {
            Ok(term.coefficient)
        }

        fn term_powers(&mut self, term: &Term) -> Result<Vec<(Symbol, i64)>, Self::Error> {
            Ok(term.powers.clone())
        }

        fn powers_entries(
            &mut self,
            powers: &Vec<(Symbol, i64)>,
        ) -> Result<Vec<(Symbol, i64)>, Self::Error> {
            Ok(powers.clone())
        }

        fn symbol_matches_variable(
            &mut self,
            symbol: &Symbol,
            variable: &String,
        ) -> Result<bool, Self::Error> {
            Ok(matches!(
                (symbol, variable.as_str()),
                (Symbol::X, "x") | (Symbol::Y, "y")
            ))
        }

        fn power_is_zero(&mut self, power: &i64) -> Result<bool, Self::Error> {
            Ok(*power == 0)
        }

        fn power_is_one(&mut self, power: &i64) -> Result<bool, Self::Error> {
            Ok(*power == 1)
        }

        fn multiply_coefficient_by_power(
            &mut self,
            coefficient: &i64,
            power: &i64,
        ) -> Result<i64, Self::Error> {
            self.events.push(format!("multiply:{coefficient}*{power}"));
            Ok(coefficient * power)
        }

        fn copy_powers(
            &mut self,
            powers: &Vec<(Symbol, i64)>,
        ) -> Result<Vec<(Symbol, i64)>, Self::Error> {
            Ok(powers.clone())
        }

        fn remove_power(
            &mut self,
            powers: &mut Vec<(Symbol, i64)>,
            symbol: &Symbol,
        ) -> Result<(), Self::Error> {
            self.events.push(format!("remove:{powers:?}:{symbol:?}"));
            powers.retain(|(candidate, _)| candidate != symbol);
            Ok(())
        }

        fn decrement_power(&mut self, power: &i64) -> Result<i64, Self::Error> {
            self.events.push(format!("decrement:{power}"));
            Ok(power - 1)
        }

        fn increment_power(&mut self, power: &i64) -> Result<i64, Self::Error> {
            self.events.push(format!("increment:{power}"));
            Ok(power + 1)
        }

        fn get_power_or_zero(
            &mut self,
            powers: &Vec<(Symbol, i64)>,
            symbol: &Symbol,
        ) -> Result<i64, Self::Error> {
            Ok(powers
                .iter()
                .find(|(candidate, _)| candidate == symbol)
                .map_or(0, |(_, power)| *power))
        }

        fn set_power(
            &mut self,
            powers: &mut Vec<(Symbol, i64)>,
            symbol: &Symbol,
            power: i64,
        ) -> Result<(), Self::Error> {
            self.events
                .push(format!("set:{powers:?}:{symbol:?}={power}"));
            if let Some((_, current)) = powers.iter_mut().find(|(candidate, _)| candidate == symbol)
            {
                *current = power;
            } else {
                powers.push((symbol.clone(), power));
            }
            Ok(())
        }

        fn divide_coefficient_by_power(
            &mut self,
            coefficient: &i64,
            power: &i64,
        ) -> Result<i64, Self::Error> {
            self.events.push(format!("divide:{coefficient}/{power}"));
            Ok(coefficient / power)
        }

        fn build_monomial(
            &mut self,
            coefficient: i64,
            powers: Vec<(Symbol, i64)>,
        ) -> Result<Term, Self::Error> {
            self.events
                .push(format!("monomial:{coefficient}:{powers:?}"));
            Ok(Term {
                coefficient,
                powers,
            })
        }

        fn build_polynomial(&mut self, terms: Vec<Term>) -> Result<Polynomial, Self::Error> {
            self.events.push(format!("polynomial:{terms:?}"));
            Ok(terms)
        }

        fn zero_polynomial(&mut self) -> Result<Polynomial, Self::Error> {
            self.events.push("zero".to_string());
            Ok(Vec::new())
        }
    }

    #[test]
    fn differentiation_skips_absent_constant_and_zero_power_terms() {
        let mut runtime = Runtime::default();
        let polynomial = vec![
            Term {
                coefficient: 7,
                powers: vec![],
            },
            Term {
                coefficient: 3,
                powers: vec![(Symbol::X, 2)],
            },
            Term {
                coefficient: 5,
                powers: vec![(Symbol::X, 1)],
            },
            Term {
                coefficient: 11,
                powers: vec![(Symbol::Y, 2)],
            },
        ];

        let result =
            differentiate_canonical_polynomial(&polynomial, &"x".to_string(), &mut runtime)
                .unwrap();

        assert_eq!(
            result,
            vec![
                Term {
                    coefficient: 6,
                    powers: vec![(Symbol::X, 1)],
                },
                Term {
                    coefficient: 5,
                    powers: vec![],
                },
            ]
        );
        assert_eq!(
            runtime.events,
            vec![
                "multiply:3*2",
                "decrement:2",
                "set:[(X, 2)]:X=1",
                "monomial:6:[(X, 1)]",
                "multiply:5*1",
                "remove:[(X, 1)]:X",
                "monomial:5:[]",
                "polynomial:[Term { coefficient: 6, powers: [(X, 1)] }, Term { coefficient: 5, powers: [] }]",
            ]
        );
    }

    #[test]
    fn empty_differentiation_uses_zero_factory() {
        let mut runtime = Runtime::default();

        let result = differentiate_canonical_polynomial(
            &vec![Term {
                coefficient: 2,
                powers: vec![(Symbol::Y, 1)],
            }],
            &"x".to_string(),
            &mut runtime,
        )
        .unwrap();

        assert!(result.is_empty());
        assert_eq!(runtime.events, vec!["zero"]);
    }

    #[test]
    fn integration_finds_variable_then_updates_each_term_in_order() {
        let mut runtime = Runtime::default();
        let polynomial = vec![
            Term {
                coefficient: 3,
                powers: vec![(Symbol::X, 2)],
            },
            Term {
                coefficient: 5,
                powers: vec![],
            },
        ];

        let result =
            integrate_canonical_polynomial(&polynomial, &"x".to_string(), &mut runtime).unwrap();

        assert_eq!(
            result,
            vec![
                Term {
                    coefficient: 1,
                    powers: vec![(Symbol::X, 3)],
                },
                Term {
                    coefficient: 5,
                    powers: vec![(Symbol::X, 1)],
                },
            ]
        );
        assert_eq!(
            runtime.events,
            vec![
                "increment:2",
                "divide:3/3",
                "set:[(X, 2)]:X=3",
                "monomial:1:[(X, 3)]",
                "increment:0",
                "divide:5/1",
                "set:[]:X=1",
                "monomial:5:[(X, 1)]",
                "polynomial:[Term { coefficient: 1, powers: [(X, 3)] }, Term { coefficient: 5, powers: [(X, 1)] }]",
            ]
        );
    }

    #[test]
    fn missing_integration_variable_fails_before_term_traversal() {
        let mut runtime = Runtime::default();
        let result = integrate_canonical_polynomial(
            &vec![Term {
                coefficient: 2,
                powers: vec![(Symbol::X, 1)],
            }],
            &"z".to_string(),
            &mut runtime,
        );

        assert_eq!(result, Err(CanonicalCalculusError::VariableNotFound));
        assert!(runtime.events.is_empty());
    }
}
