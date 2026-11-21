//! 宿主标准多项式规范化协议。
//! Host canonical-polynomial normalization protocol.
//!
//! Rust 负责同类项分组、合并顺序、零项过滤和稳定次数排序；宿主只提供任意系数、
//! 幂次键、工厂构造与比较协议。
//! Rust owns like-term grouping, merge order, zero filtering, and stable degree sorting;
//! the host only supplies arbitrary coefficients, power keys, factory construction, and
//! comparison protocols.

use std::collections::HashMap;

/// 宿主幂次项。
/// Host power entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalPolynomialPowerEntry<Name, Power> {
    /// 符号名。合并时来自 `display_name`，规范状态检查时来自 `name`。
    /// Symbol name. Combination uses `display_name`; canonical-state checks use `name`.
    pub name: Name,
    /// 对应幂次。
    /// Corresponding power.
    pub power: Power,
}

/// 标准多项式规范化所需的宿主协议。
/// Host protocol required for canonical-polynomial normalization.
///
/// 系数、幂次、名称、次数和键都保持宿主句柄。Rust 只决定读取顺序、分组、合并、
/// 阈值判断和排序；相等、哈希与数值运算均通过本 trait 执行。
/// Coefficients, powers, names, degrees, and keys retain host handles. Rust decides read
/// order, grouping, accumulation, threshold decisions, and sorting; equality, hashing, and
/// numeric operations execute through this trait.
pub trait CanonicalPolynomialHostRuntime {
    /// 单项式句柄。
    /// Monomial handle.
    type Term;
    /// 系数句柄。
    /// Coefficient handle.
    type Coefficient;
    /// 符号幂次映射句柄。
    /// Symbol-power mapping handle.
    type Powers;
    /// 新建单项式句柄。
    /// Constructed monomial handle.
    type Monomial;
    /// 多项式句柄。
    /// Polynomial handle.
    type Polynomial;
    /// 规范状态检查中的名称/幂次项句柄。
    /// Name/power entry handle used by the canonical-state check.
    type NormalizationEntry;
    /// 次数句柄。
    /// Degree handle.
    type Degree;
    /// 同类项键句柄。
    /// Like-term key handle.
    type Key;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 读取单项式的系数。
    /// Read a term coefficient.
    fn term_coefficient(&mut self, term: &Self::Term) -> Result<Self::Coefficient, Self::Error>;

    /// 读取单项式的符号幂次映射。
    /// Read a term's symbol-power mapping.
    fn term_powers(&mut self, term: &Self::Term) -> Result<Self::Powers, Self::Error>;

    /// 读取单项式次数。
    /// Read a term degree.
    fn term_degree(&mut self, term: &Self::Term) -> Result<Self::Degree, Self::Error>;

    /// 读取新建单项式次数。
    /// Read a constructed monomial degree.
    fn monomial_degree(&mut self, term: &Self::Monomial) -> Result<Self::Degree, Self::Error>;

    /// 按历史上的两次读取顺序构造合并键。
    /// Build the combination key using the established two-pass read order.
    fn combination_key(&mut self, powers: &Self::Powers) -> Result<Self::Key, Self::Error>;

    /// 按规范键读取符号名与幂次。
    /// Read symbol names and powers for the canonical key.
    #[allow(clippy::type_complexity)]
    fn normalization_entries(
        &mut self,
        powers: &Self::Powers,
    ) -> Result<Vec<Self::NormalizationEntry>, Self::Error>;

    /// 判断两个幂次项在宿主键排序中是否严格小于。
    /// Check whether one power entry is strictly less under host key ordering.
    fn power_entry_is_less(
        &mut self,
        left: &Self::NormalizationEntry,
        right: &Self::NormalizationEntry,
    ) -> Result<bool, Self::Error>;

    /// 从 Rust 已决定的幂次项顺序构造规范键。
    /// Build the canonical key from the Rust-decided power-entry order.
    #[allow(clippy::type_complexity)]
    fn normalization_key(
        &mut self,
        entries: Vec<Self::NormalizationEntry>,
    ) -> Result<Self::Key, Self::Error>;

    /// 通过宿主哈希协议计算键哈希。
    /// Compute a key hash through the host protocol.
    fn key_hash(&mut self, key: &Self::Key) -> Result<u64, Self::Error>;

    /// 通过宿主相等协议比较键。
    /// Compare keys through the host equality protocol.
    fn keys_equal(&mut self, left: &Self::Key, right: &Self::Key) -> Result<bool, Self::Error>;

    /// 累加两个系数，并采用增强赋值的返回值。
    /// Accumulate two coefficients and use the augmented-assignment return value.
    fn accumulate_coefficient(
        &mut self,
        total: &Self::Coefficient,
        coefficient: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 按既有绝对值和固定阈值判断零系数。
    /// Check a zero coefficient using the established absolute value and fixed threshold.
    fn coefficient_is_zero(&mut self, coefficient: &Self::Coefficient)
    -> Result<bool, Self::Error>;

    /// 使用既有工厂关键字构造单项式。
    /// Construct a monomial with established factory keywords.
    fn build_monomial(
        &mut self,
        coefficient: Self::Coefficient,
        powers: Self::Powers,
    ) -> Result<Self::Monomial, Self::Error>;

    /// 使用既有工厂关键字构造多项式。
    /// Construct a polynomial with established factory keywords.
    fn build_polynomial(
        &mut self,
        terms: Vec<Self::Monomial>,
    ) -> Result<Self::Polynomial, Self::Error>;

    /// 调用多项式工厂的零值入口。
    /// Invoke the polynomial factory's zero entry.
    fn zero_polynomial(&mut self) -> Result<Self::Polynomial, Self::Error>;

    /// 读取多项式的单项式序列。
    /// Read a polynomial's monomial sequence.
    fn polynomial_terms(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Vec<Self::Monomial>, Self::Error>;

    /// 判断前一次数是否严格小于后一次数。
    /// Check whether the former degree is strictly less than the latter.
    fn degree_is_less(
        &mut self,
        left: &Self::Degree,
        right: &Self::Degree,
    ) -> Result<bool, Self::Error>;
}

struct CombinedGroup<Powers, Coefficient, Key> {
    powers: Powers,
    coefficient: Coefficient,
    key: Key,
}

/// 合并标准多项式中的同类项。
/// Combine like terms in a canonical polynomial.
pub fn combine_canonical_polynomial<R>(
    terms: Vec<R::Term>,
    runtime: &mut R,
) -> Result<R::Polynomial, R::Error>
where
    R: CanonicalPolynomialHostRuntime,
{
    let combined = combine_terms(terms, runtime)?;
    if combined.is_empty() {
        runtime.zero_polynomial()
    } else {
        runtime.build_polynomial(combined)
    }
}

/// 合并同类项并按次数稳定降序排列。
/// Combine like terms and stably sort them by descending degree.
pub fn normalize_canonical_polynomial<R>(
    terms: Vec<R::Term>,
    runtime: &mut R,
) -> Result<R::Polynomial, R::Error>
where
    R: CanonicalPolynomialHostRuntime,
{
    let combined = combine_canonical_polynomial(terms, runtime)?;
    let mut terms = Vec::new();
    for term in runtime.polynomial_terms(&combined)? {
        let degree = runtime.monomial_degree(&term)?;
        terms.push((degree, term));
    }

    stable_sort_descending_by_degree(&mut terms, runtime)?;
    runtime.build_polynomial(terms.into_iter().map(|(_, term)| term).collect())
}

/// 检查标准多项式是否满足既有规范化合同。
/// Check whether a canonical polynomial satisfies the established normalization contract.
pub fn is_normalized_canonical_polynomial<R>(
    terms: Vec<R::Term>,
    runtime: &mut R,
) -> Result<bool, R::Error>
where
    R: CanonicalPolynomialHostRuntime,
{
    let mut seen_keys = HashMap::<u64, Vec<R::Key>>::new();
    let mut previous_degree = None;

    for term in &terms {
        let coefficient = runtime.term_coefficient(term)?;
        if runtime.coefficient_is_zero(&coefficient)? {
            return Ok(false);
        }
    }

    for term in terms {
        let powers = runtime.term_powers(&term)?;
        let mut entries = runtime.normalization_entries(&powers)?;
        stable_sort_power_entries(&mut entries, runtime)?;
        let key = runtime.normalization_key(entries)?;
        let hash = runtime.key_hash(&key)?;
        if let Some(keys) = seen_keys.get(&hash) {
            for previous in keys {
                if runtime.keys_equal(previous, &key)? {
                    return Ok(false);
                }
            }
        }
        seen_keys.entry(hash).or_default().push(key);

        let degree = runtime.term_degree(&term)?;
        if let Some(previous) = previous_degree.as_ref() {
            if runtime.degree_is_less(previous, &degree)? {
                return Ok(false);
            }
        }
        previous_degree = Some(degree);
    }

    Ok(true)
}

fn combine_terms<R>(terms: Vec<R::Term>, runtime: &mut R) -> Result<Vec<R::Monomial>, R::Error>
where
    R: CanonicalPolynomialHostRuntime,
{
    let mut groups = Vec::<CombinedGroup<R::Powers, R::Coefficient, R::Key>>::new();
    let mut buckets = HashMap::<u64, Vec<usize>>::new();

    for term in terms {
        let powers = runtime.term_powers(&term)?;
        let key = runtime.combination_key(&powers)?;
        let hash = runtime.key_hash(&key)?;
        let coefficient = runtime.term_coefficient(&term)?;

        let mut existing = None;
        if let Some(indices) = buckets.get(&hash) {
            for index in indices {
                if runtime.keys_equal(&groups[*index].key, &key)? {
                    existing = Some(*index);
                    break;
                }
            }
        }

        if let Some(index) = existing {
            groups[index].coefficient =
                runtime.accumulate_coefficient(&groups[index].coefficient, &coefficient)?;
        } else {
            let index = groups.len();
            groups.push(CombinedGroup {
                powers,
                coefficient,
                key,
            });
            buckets.entry(hash).or_default().push(index);
        }
    }

    let mut result = Vec::with_capacity(groups.len());
    for group in groups {
        if runtime.coefficient_is_zero(&group.coefficient)? {
            continue;
        }
        result.push(runtime.build_monomial(group.coefficient, group.powers)?);
    }
    Ok(result)
}

fn stable_sort_power_entries<R>(
    entries: &mut [R::NormalizationEntry],
    runtime: &mut R,
) -> Result<(), R::Error>
where
    R: CanonicalPolynomialHostRuntime,
{
    for index in 1..entries.len() {
        let mut cursor = index;
        while cursor > 0 && runtime.power_entry_is_less(&entries[cursor], &entries[cursor - 1])? {
            entries.swap(cursor, cursor - 1);
            cursor -= 1;
        }
    }
    Ok(())
}

fn stable_sort_descending_by_degree<R>(
    terms: &mut [(R::Degree, R::Monomial)],
    runtime: &mut R,
) -> Result<(), R::Error>
where
    R: CanonicalPolynomialHostRuntime,
{
    for index in 1..terms.len() {
        let mut cursor = index;
        while cursor > 0 && runtime.degree_is_less(&terms[cursor - 1].0, &terms[cursor].0)? {
            terms.swap(cursor, cursor - 1);
            cursor -= 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        CanonicalPolynomialHostRuntime, CanonicalPolynomialPowerEntry,
        combine_canonical_polynomial, is_normalized_canonical_polynomial,
        normalize_canonical_polynomial,
    };

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Symbol {
        name: String,
        display_name: String,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Term {
        coefficient: i64,
        powers: Vec<(Symbol, i64)>,
    }

    impl Term {
        fn new(coefficient: i64, powers: &[(Symbol, i64)]) -> Self {
            Self {
                coefficient,
                powers: powers.to_vec(),
            }
        }

        fn degree(&self) -> i64 {
            self.powers.iter().map(|(_, power)| *power).sum()
        }
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Polynomial {
        terms: Vec<Term>,
    }

    type TestKey = Vec<(String, i64)>;

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
    }

    impl CanonicalPolynomialHostRuntime for Runtime {
        type Term = Term;
        type Coefficient = i64;
        type Powers = Vec<(Symbol, i64)>;
        type Monomial = Term;
        type Polynomial = Polynomial;
        type NormalizationEntry = CanonicalPolynomialPowerEntry<String, i64>;
        type Degree = i64;
        type Key = TestKey;
        type Error = ();

        fn term_coefficient(&mut self, term: &Self::Term) -> Result<i64, ()> {
            Ok(term.coefficient)
        }

        fn term_powers(&mut self, term: &Self::Term) -> Result<Self::Powers, Self::Error> {
            Ok(term.powers.clone())
        }

        fn term_degree(&mut self, term: &Self::Term) -> Result<i64, ()> {
            Ok(term.degree())
        }

        fn monomial_degree(&mut self, term: &Self::Monomial) -> Result<i64, ()> {
            Ok(term.degree())
        }

        fn combination_key(&mut self, powers: &Self::Powers) -> Result<Self::Key, ()> {
            Ok(powers
                .iter()
                .map(|(symbol, power)| (symbol.display_name.clone(), *power))
                .collect())
        }

        fn normalization_entries(
            &mut self,
            powers: &Self::Powers,
        ) -> Result<Vec<CanonicalPolynomialPowerEntry<String, i64>>, ()> {
            Ok(powers
                .iter()
                .map(|(symbol, power)| CanonicalPolynomialPowerEntry {
                    name: symbol.name.clone(),
                    power: *power,
                })
                .collect())
        }

        fn power_entry_is_less(
            &mut self,
            left: &CanonicalPolynomialPowerEntry<String, i64>,
            right: &CanonicalPolynomialPowerEntry<String, i64>,
        ) -> Result<bool, ()> {
            Ok((&left.name, left.power) < (&right.name, right.power))
        }

        fn normalization_key(
            &mut self,
            entries: Vec<CanonicalPolynomialPowerEntry<String, i64>>,
        ) -> Result<TestKey, ()> {
            Ok(entries
                .into_iter()
                .map(|entry| (entry.name, entry.power))
                .collect())
        }

        fn key_hash(&mut self, _: &TestKey) -> Result<u64, ()> {
            // A constant hash exercises collision checks while preserving all semantics.
            Ok(0)
        }

        fn keys_equal(&mut self, left: &TestKey, right: &TestKey) -> Result<bool, ()> {
            Ok(left == right)
        }

        fn accumulate_coefficient(&mut self, total: &i64, coefficient: &i64) -> Result<i64, ()> {
            self.events.push(format!("iadd:{coefficient}"));
            Ok(total + coefficient)
        }

        fn coefficient_is_zero(&mut self, coefficient: &i64) -> Result<bool, ()> {
            self.events.push("zero-check".to_string());
            Ok(*coefficient == 0)
        }

        fn build_monomial(
            &mut self,
            coefficient: i64,
            powers: Vec<(Symbol, i64)>,
        ) -> Result<Term, ()> {
            Ok(Term {
                coefficient,
                powers,
            })
        }

        fn build_polynomial(&mut self, terms: Vec<Term>) -> Result<Polynomial, ()> {
            Ok(Polynomial { terms })
        }

        fn zero_polynomial(&mut self) -> Result<Polynomial, ()> {
            self.events.push("zero".to_string());
            Ok(Polynomial { terms: Vec::new() })
        }

        fn polynomial_terms(&mut self, polynomial: &Polynomial) -> Result<Vec<Term>, ()> {
            Ok(polynomial.terms.clone())
        }

        fn degree_is_less(&mut self, left: &i64, right: &i64) -> Result<bool, ()> {
            Ok(left < right)
        }
    }

    fn symbol(name: &str) -> Symbol {
        Symbol {
            name: name.to_string(),
            display_name: name.to_string(),
        }
    }

    #[test]
    fn combines_in_first_seen_order_and_filters_zero_after_all_terms() {
        let x = symbol("x");
        let y = symbol("y");
        let terms = vec![
            Term::new(2, &[(x.clone(), 1)]),
            Term::new(3, &[(y.clone(), 1)]),
            Term::new(-2, &[(x.clone(), 1)]),
        ];
        let mut runtime = Runtime::default();

        let result = combine_canonical_polynomial(terms, &mut runtime).unwrap();

        assert_eq!(result.terms, vec![Term::new(3, &[(y, 1)])]);
        assert_eq!(runtime.events, vec!["iadd:-2", "zero-check", "zero-check"]);
    }

    #[test]
    fn normalizes_with_stable_descending_degrees() {
        let x = symbol("x");
        let y = symbol("y");
        let terms = vec![
            Term::new(1, &[(x.clone(), 1)]),
            Term::new(2, &[(x.clone(), 2)]),
            Term::new(3, &[(y.clone(), 2)]),
        ];
        let mut runtime = Runtime::default();

        let result = normalize_canonical_polynomial(terms, &mut runtime).unwrap();

        assert_eq!(result.terms[0].degree(), 2);
        assert_eq!(result.terms[0].coefficient, 2);
        assert_eq!(result.terms[1].degree(), 2);
        assert_eq!(result.terms[1].coefficient, 3);
        assert_eq!(result.terms[2].degree(), 1);
    }

    #[test]
    fn rejects_zero_duplicate_and_ascending_degree_terms() {
        let x0 = symbol("x");
        let x1 = Symbol {
            name: "x".to_string(),
            display_name: "x_1".to_string(),
        };
        let y = symbol("y");
        let mut runtime = Runtime::default();

        assert!(
            !is_normalized_canonical_polynomial(
                vec![Term::new(0, &[(x0.clone(), 1)])],
                &mut runtime
            )
            .unwrap()
        );
        assert!(
            !is_normalized_canonical_polynomial(
                vec![Term::new(1, &[(x0.clone(), 1)]), Term::new(2, &[(x1, 1)]),],
                &mut runtime
            )
            .unwrap()
        );
        assert!(
            !is_normalized_canonical_polynomial(
                vec![Term::new(1, &[(x0.clone(), 1)]), Term::new(2, &[(y, 2)]),],
                &mut runtime
            )
            .unwrap()
        );
        assert!(
            is_normalized_canonical_polynomial(
                vec![Term::new(2, &[(x0.clone(), 2)]), Term::new(1, &[(x0, 1)]),],
                &mut runtime
            )
            .unwrap()
        );
    }

    #[test]
    fn empty_combination_uses_zero_factory() {
        let mut runtime = Runtime::default();

        let result = combine_canonical_polynomial(Vec::<Term>::new(), &mut runtime).unwrap();

        assert!(result.terms.is_empty());
        assert_eq!(runtime.events, vec!["zero"]);
    }
}
