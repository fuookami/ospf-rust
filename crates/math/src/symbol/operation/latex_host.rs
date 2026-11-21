//! 宿主标准多项式 LaTeX 编排协议。
//! Host canonical-polynomial LaTeX orchestration protocol.
//!
//! Rust 负责零多项式判断、项遍历、系数分支、幂次格式、符号连接、首项判定和包装
//! 文本；宿主只提供 Python/外部对象的属性、排序、映射、比较、算术及字符串协议。
//! Rust owns zero-polynomial checks, term traversal, coefficient branches, power
//! formatting, symbol joining, first-term decisions, and wrappers; the host supplies
//! object property, ordering, mapping, comparison, arithmetic, and string protocols.

/// 标准多项式 LaTeX 渲染错误。
/// Canonical-polynomial LaTeX rendering error.
#[derive(Debug, PartialEq, Eq)]
pub enum CanonicalLatexError<E> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(E),
}

/// 标准多项式 LaTeX 编排所需的宿主协议。
/// Host protocol required for canonical-polynomial LaTeX orchestration.
pub trait CanonicalLatexHostRuntime {
    /// 多项式句柄。
    /// Polynomial handle.
    type Polynomial;
    /// 单项式句柄。
    /// Monomial handle.
    type Term;
    /// 符号幂次项句柄。
    /// Symbol-power entry handle.
    type PowerEntry;
    /// 任意宿主数值句柄。
    /// Arbitrary host numeric-value handle.
    type Value;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 按既有 `is_zero` 真值协议判断多项式是否为零。
    /// Check polynomial zero state through the established `is_zero` truthiness protocol.
    fn polynomial_is_zero(&mut self, polynomial: &Self::Polynomial) -> Result<bool, Self::Error>;

    /// 按既有列表排序协议返回次数降序的项。
    /// Return terms in descending-degree order through the established list-sort protocol.
    fn terms_in_descending_degree_order(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Vec<Self::Term>, Self::Error>;

    /// 读取单项式系数。
    /// Read a term coefficient.
    fn term_coefficient(&mut self, term: &Self::Term) -> Result<Self::Value, Self::Error>;

    /// 按既有 `powers.items()` 顺序读取符号幂次项。
    /// Read symbol-power entries in the established `powers.items()` order.
    fn term_power_entries(
        &mut self,
        term: &Self::Term,
    ) -> Result<Vec<Self::PowerEntry>, Self::Error>;

    /// 读取符号的 `display_name` 并转换为字符串。
    /// Read a symbol's `display_name` and convert it to a string.
    fn power_entry_display_name(&mut self, entry: &Self::PowerEntry)
    -> Result<String, Self::Error>;

    /// 读取幂次值。
    /// Read the power value.
    fn power_entry_power(&mut self, entry: &Self::PowerEntry) -> Result<Self::Value, Self::Error>;

    /// 创建既有整数 `1`。
    /// Create the established integer `1`.
    fn integer_one(&mut self) -> Result<Self::Value, Self::Error>;

    /// 创建既有浮点 `1.0`。
    /// Create the established float `1.0`.
    fn float_one(&mut self) -> Result<Self::Value, Self::Error>;

    /// 创建既有浮点 `0.0`。
    /// Create the established float `0.0`.
    fn float_zero(&mut self) -> Result<Self::Value, Self::Error>;

    /// 创建既有 LaTeX 零系数容差 `1e-15`。
    /// Create the established LaTeX coefficient tolerance `1e-15`.
    fn latex_tolerance(&mut self) -> Result<Self::Value, Self::Error>;

    /// 通过宿主相等协议比较值。
    /// Compare values through the host equality protocol.
    fn values_equal(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<bool, Self::Error>;

    /// 通过宿主严格小于协议比较值。
    /// Compare values through the host strict-less protocol.
    fn values_less(&mut self, left: &Self::Value, right: &Self::Value)
    -> Result<bool, Self::Error>;

    /// 通过宿主严格大于协议比较值。
    /// Compare values through the host strict-greater protocol.
    fn values_greater(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<bool, Self::Error>;

    /// 按既有 `abs(value)` 协议取绝对值。
    /// Apply absolute value through the established `abs(value)` protocol.
    fn value_absolute(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;

    /// 按既有 `left - right` 协议相减。
    /// Subtract through the established `left - right` protocol.
    fn value_subtract(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    /// 按既有 `left + right` 协议相加。
    /// Add through the established `left + right` protocol.
    fn value_add(
        &mut self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;

    /// 按既有 `str(value)` 协议格式化。
    /// Format through the established `str(value)` protocol.
    fn value_text(&mut self, value: &Self::Value) -> Result<String, Self::Error>;
}

/// 按既有顺序和数值协议渲染标准多项式。
/// Render a canonical polynomial using the established order and numeric protocols.
pub fn render_canonical_latex<R>(
    polynomial: &R::Polynomial,
    runtime: &mut R,
) -> Result<String, CanonicalLatexError<R::Error>>
where
    R: CanonicalLatexHostRuntime,
{
    if runtime
        .polynomial_is_zero(polynomial)
        .map_err(CanonicalLatexError::Host)?
    {
        return Ok("0".to_owned());
    }

    let terms = runtime
        .terms_in_descending_degree_order(polynomial)
        .map_err(CanonicalLatexError::Host)?;
    let mut parts = Vec::new();
    for (index, term) in terms.iter().enumerate() {
        let coefficient = runtime
            .term_coefficient(term)
            .map_err(CanonicalLatexError::Host)?;
        let absolute = runtime
            .value_absolute(&coefficient)
            .map_err(CanonicalLatexError::Host)?;
        let tolerance = runtime
            .latex_tolerance()
            .map_err(CanonicalLatexError::Host)?;
        if runtime
            .values_less(&absolute, &tolerance)
            .map_err(CanonicalLatexError::Host)?
        {
            continue;
        }
        parts.push(render_canonical_latex_term(
            term,
            index == 0 && parts.is_empty(),
            runtime,
        )?);
    }

    Ok(if parts.is_empty() {
        "0".to_owned()
    } else {
        parts.join(" ")
    })
}

/// 使用既有包装格式渲染行内 LaTeX。
/// Render inline LaTeX using the established wrapper format.
pub fn render_inline_latex<R>(
    polynomial: &R::Polynomial,
    runtime: &mut R,
) -> Result<String, CanonicalLatexError<R::Error>>
where
    R: CanonicalLatexHostRuntime,
{
    Ok(format!(
        "${}$",
        render_canonical_latex(polynomial, runtime)?
    ))
}

/// 使用既有包装格式渲染展示 LaTeX。
/// Render display LaTeX using the established wrapper format.
pub fn render_display_latex<R>(
    polynomial: &R::Polynomial,
    runtime: &mut R,
) -> Result<String, CanonicalLatexError<R::Error>>
where
    R: CanonicalLatexHostRuntime,
{
    Ok(format!(
        "$$\n{}\n$$",
        render_canonical_latex(polynomial, runtime)?
    ))
}

fn render_canonical_latex_term<R>(
    term: &R::Term,
    is_first: bool,
    runtime: &mut R,
) -> Result<String, CanonicalLatexError<R::Error>>
where
    R: CanonicalLatexHostRuntime,
{
    let coefficient = runtime
        .term_coefficient(term)
        .map_err(CanonicalLatexError::Host)?;
    let entries = runtime
        .term_power_entries(term)
        .map_err(CanonicalLatexError::Host)?;
    let integer_one = runtime.integer_one().map_err(CanonicalLatexError::Host)?;
    let mut parts = Vec::with_capacity(entries.len());
    for entry in entries {
        let name = runtime
            .power_entry_display_name(&entry)
            .map_err(CanonicalLatexError::Host)?;
        let power = runtime
            .power_entry_power(&entry)
            .map_err(CanonicalLatexError::Host)?;
        if runtime
            .values_equal(&power, &integer_one)
            .map_err(CanonicalLatexError::Host)?
        {
            parts.push(name);
        } else {
            parts.push(format!(
                "{name}^{{{}}}",
                runtime
                    .value_text(&power)
                    .map_err(CanonicalLatexError::Host)?
            ));
        }
    }
    let variable = parts.join(" ");

    if parts.is_empty() {
        if is_first {
            let float_one = runtime.float_one().map_err(CanonicalLatexError::Host)?;
            return if runtime
                .values_equal(&coefficient, &float_one)
                .map_err(CanonicalLatexError::Host)?
            {
                Ok("1".to_owned())
            } else {
                runtime
                    .value_text(&coefficient)
                    .map_err(CanonicalLatexError::Host)
            };
        }
        let float_zero = runtime.float_zero().map_err(CanonicalLatexError::Host)?;
        if runtime
            .values_greater(&coefficient, &float_zero)
            .map_err(CanonicalLatexError::Host)?
        {
            return Ok(format!(
                "+ {}",
                runtime
                    .value_text(&coefficient)
                    .map_err(CanonicalLatexError::Host)?
            ));
        }
        let absolute = runtime
            .value_absolute(&coefficient)
            .map_err(CanonicalLatexError::Host)?;
        return Ok(format!(
            "- {}",
            runtime
                .value_text(&absolute)
                .map_err(CanonicalLatexError::Host)?
        ));
    }

    let float_one = runtime.float_one().map_err(CanonicalLatexError::Host)?;
    let coefficient_minus_one = runtime
        .value_subtract(&coefficient, &float_one)
        .map_err(CanonicalLatexError::Host)?;
    let absolute_minus_one = runtime
        .value_absolute(&coefficient_minus_one)
        .map_err(CanonicalLatexError::Host)?;
    let tolerance = runtime
        .latex_tolerance()
        .map_err(CanonicalLatexError::Host)?;
    if runtime
        .values_less(&absolute_minus_one, &tolerance)
        .map_err(CanonicalLatexError::Host)?
    {
        return Ok(if is_first {
            variable
        } else {
            format!("+ {variable}")
        });
    }

    let float_one = runtime.float_one().map_err(CanonicalLatexError::Host)?;
    let coefficient_plus_one = runtime
        .value_add(&coefficient, &float_one)
        .map_err(CanonicalLatexError::Host)?;
    let absolute_plus_one = runtime
        .value_absolute(&coefficient_plus_one)
        .map_err(CanonicalLatexError::Host)?;
    let tolerance = runtime
        .latex_tolerance()
        .map_err(CanonicalLatexError::Host)?;
    if runtime
        .values_less(&absolute_plus_one, &tolerance)
        .map_err(CanonicalLatexError::Host)?
    {
        return Ok(if is_first {
            format!("-{variable}")
        } else {
            format!("- {variable}")
        });
    }

    if is_first {
        let float_zero = runtime.float_zero().map_err(CanonicalLatexError::Host)?;
        if runtime
            .values_less(&coefficient, &float_zero)
            .map_err(CanonicalLatexError::Host)?
        {
            let absolute = runtime
                .value_absolute(&coefficient)
                .map_err(CanonicalLatexError::Host)?;
            return Ok(format!(
                "-{} {variable}",
                runtime
                    .value_text(&absolute)
                    .map_err(CanonicalLatexError::Host)?
            ));
        }
        return Ok(format!(
            "{} {variable}",
            runtime
                .value_text(&coefficient)
                .map_err(CanonicalLatexError::Host)?
        ));
    }

    let float_zero = runtime.float_zero().map_err(CanonicalLatexError::Host)?;
    if runtime
        .values_greater(&coefficient, &float_zero)
        .map_err(CanonicalLatexError::Host)?
    {
        return Ok(format!(
            "+ {} {variable}",
            runtime
                .value_text(&coefficient)
                .map_err(CanonicalLatexError::Host)?
        ));
    }
    let absolute = runtime
        .value_absolute(&coefficient)
        .map_err(CanonicalLatexError::Host)?;
    Ok(format!(
        "- {} {variable}",
        runtime
            .value_text(&absolute)
            .map_err(CanonicalLatexError::Host)?
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        CanonicalLatexHostRuntime, render_canonical_latex, render_display_latex,
        render_inline_latex,
    };

    #[derive(Clone, Debug, PartialEq)]
    struct Term {
        degree: i64,
        coefficient: f64,
        powers: Vec<(String, i64)>,
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Polynomial {
        is_zero: bool,
        terms: Vec<Term>,
    }

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
    }

    impl CanonicalLatexHostRuntime for Runtime {
        type Polynomial = Polynomial;
        type Term = Term;
        type PowerEntry = (String, i64);
        type Value = f64;
        type Error = ();

        fn polynomial_is_zero(&mut self, polynomial: &Polynomial) -> Result<bool, ()> {
            self.events.push("zero-check".to_string());
            Ok(polynomial.is_zero)
        }

        fn terms_in_descending_degree_order(
            &mut self,
            polynomial: &Polynomial,
        ) -> Result<Vec<Term>, ()> {
            self.events.push("sort".to_string());
            let mut terms = polynomial.terms.clone();
            terms.sort_by_key(|term| std::cmp::Reverse(term.degree));
            Ok(terms)
        }

        fn term_coefficient(&mut self, term: &Term) -> Result<f64, ()> {
            self.events.push(format!("coefficient:{}", term.degree));
            Ok(term.coefficient)
        }

        fn term_power_entries(&mut self, term: &Term) -> Result<Vec<(String, i64)>, ()> {
            Ok(term.powers.clone())
        }

        fn power_entry_display_name(&mut self, entry: &(String, i64)) -> Result<String, ()> {
            Ok(entry.0.clone())
        }

        fn power_entry_power(&mut self, entry: &(String, i64)) -> Result<f64, ()> {
            Ok(entry.1 as f64)
        }

        fn integer_one(&mut self) -> Result<f64, ()> {
            Ok(1.0)
        }

        fn float_one(&mut self) -> Result<f64, ()> {
            self.events.push("float-one".to_string());
            Ok(1.0)
        }

        fn float_zero(&mut self) -> Result<f64, ()> {
            self.events.push("float-zero".to_string());
            Ok(0.0)
        }

        fn latex_tolerance(&mut self) -> Result<f64, ()> {
            Ok(1e-15)
        }

        fn values_equal(&mut self, left: &f64, right: &f64) -> Result<bool, ()> {
            Ok(left == right)
        }

        fn values_less(&mut self, left: &f64, right: &f64) -> Result<bool, ()> {
            Ok(left < right)
        }

        fn values_greater(&mut self, left: &f64, right: &f64) -> Result<bool, ()> {
            Ok(left > right)
        }

        fn value_absolute(&mut self, value: &f64) -> Result<f64, ()> {
            Ok(value.abs())
        }

        fn value_subtract(&mut self, left: &f64, right: &f64) -> Result<f64, ()> {
            Ok(left - right)
        }

        fn value_add(&mut self, left: &f64, right: &f64) -> Result<f64, ()> {
            Ok(left + right)
        }

        fn value_text(&mut self, value: &f64) -> Result<String, ()> {
            Ok(value.to_string())
        }
    }

    #[test]
    fn renders_in_degree_order_and_preserves_filtered_first_index() {
        let polynomial = Polynomial {
            is_zero: false,
            terms: vec![
                Term {
                    degree: 1,
                    coefficient: 3.0,
                    powers: vec![("x".to_string(), 1)],
                },
                Term {
                    degree: 2,
                    coefficient: 1.0,
                    powers: vec![("x".to_string(), 2)],
                },
                Term {
                    degree: 3,
                    coefficient: 0.0,
                    powers: vec![("x".to_string(), 3)],
                },
                Term {
                    degree: 0,
                    coefficient: -2.0,
                    powers: vec![],
                },
            ],
        };
        let mut runtime = Runtime::default();

        let result = render_canonical_latex(&polynomial, &mut runtime).unwrap();

        assert_eq!(result, "+ x^{2} + 3 x - 2");
        assert_eq!(
            runtime.events.first().map(String::as_str),
            Some("zero-check")
        );
        assert_eq!(runtime.events.get(1).map(String::as_str), Some("sort"));
    }

    #[test]
    fn zero_polynomial_stops_before_sorting() {
        let polynomial = Polynomial {
            is_zero: true,
            terms: vec![Term {
                degree: 1,
                coefficient: 1.0,
                powers: vec![("x".to_string(), 1)],
            }],
        };
        let mut runtime = Runtime::default();

        assert_eq!(
            render_canonical_latex(&polynomial, &mut runtime).unwrap(),
            "0"
        );
        assert_eq!(runtime.events, vec!["zero-check"]);
    }

    #[test]
    fn wrappers_are_owned_by_rust() {
        let polynomial = Polynomial {
            is_zero: false,
            terms: vec![Term {
                degree: 1,
                coefficient: 2.0,
                powers: vec![("x".to_string(), 1)],
            }],
        };

        assert_eq!(
            render_inline_latex(&polynomial, &mut Runtime::default()).unwrap(),
            "$2 x$"
        );
        assert_eq!(
            render_display_latex(&polynomial, &mut Runtime::default()).unwrap(),
            "$$\n2 x\n$$"
        );
    }
}
