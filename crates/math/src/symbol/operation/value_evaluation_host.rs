//! 多项式与单项式值求值的宿主编排协议。
//! Host orchestration protocol for polynomial and monomial value evaluation.
//!
//! Rust 负责求值顺序、迭代、缺省绑定、原位累加/相乘和失败短路；宿主只提供可迭代对象、
//! 属性、映射、幂、乘法、原位运算及容器协议。标准多项式求和委托给宿主 `builtins.sum`，
//! 从而保留 CPython 的浮点补偿求和语义。
//! Rust owns evaluation order, iteration, default bindings, in-place accumulation or
//! multiplication, and failure short-circuiting. The host supplies only iterable, property,
//! mapping, power, multiplication, in-place-operation, and container protocols. Canonical
//! polynomial summation delegates to the host `builtins.sum` so CPython's compensated float
//! summation semantics remain intact.

/// 多项式或单项式值求值编排错误。
/// Polynomial or monomial value-evaluation orchestration error.
#[derive(Debug, PartialEq, Eq)]
pub enum PolynomialValueEvaluationError<E> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(E),
}

/// 多项式与单项式值求值所需的宿主协议。
/// Host protocol required for polynomial and monomial value evaluation.
pub trait PolynomialValueEvaluationHostRuntime {
    /// 宿主对象句柄。
    /// Host-object handle.
    type Object;
    /// 标准单项式幂次项迭代器句柄。
    /// Canonical-monomial power-entry cursor handle.
    type PowerCursor;
    /// 标准单项式幂次项句柄。
    /// Canonical-monomial power-entry handle.
    type PowerEntry;
    /// 多项式项迭代器句柄。
    /// Polynomial-term cursor handle.
    type TermCursor;
    /// 多项式项句柄。
    /// Polynomial-term handle.
    type Term;
    /// 线性字典项迭代器句柄。
    /// Linear-mapping-entry cursor handle.
    type LinearEntryCursor;
    /// 线性字典项句柄。
    /// Linear-mapping-entry handle.
    type LinearEntry;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 按宿主引用计数语义克隆对象句柄。
    /// Clone an object handle with host reference-counting semantics.
    fn clone_object(&mut self, object: &Self::Object) -> Result<Self::Object, Self::Error>;

    /// 读取单项式系数。
    /// Read a monomial coefficient.
    fn monomial_coefficient(
        &mut self,
        monomial: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 准备标准单项式所需的幂、原位乘法和零值协议。
    /// Prepare the power, in-place multiplication, and zero protocols for a canonical monomial.
    fn prepare_canonical_monomial(&mut self) -> Result<(), Self::Error>;

    /// 打开标准单项式的幂次项迭代器。
    /// Open the canonical-monomial power-entry cursor.
    fn power_entry_cursor(
        &mut self,
        monomial: &Self::Object,
    ) -> Result<Self::PowerCursor, Self::Error>;

    /// 读取下一个幂次项。
    /// Read the next power entry.
    fn next_power_entry(
        &mut self,
        cursor: &mut Self::PowerCursor,
    ) -> Result<Option<Self::PowerEntry>, Self::Error>;

    /// 读取幂次项的符号。
    /// Read the symbol of a power entry.
    fn power_entry_symbol(&mut self, entry: &Self::PowerEntry)
    -> Result<Self::Object, Self::Error>;

    /// 读取幂次项的指数。
    /// Read the exponent of a power entry.
    fn power_entry_exponent(
        &mut self,
        entry: &Self::PowerEntry,
    ) -> Result<Self::Object, Self::Error>;

    /// 通过准备阶段取得的零值读取绑定或缺省值。
    /// Read a binding or the prepared zero default.
    fn binding_or_zero(
        &mut self,
        bindings: &Self::Object,
        symbol: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 对绑定值应用幂协议。
    /// Apply the power protocol to a binding value.
    fn power(
        &mut self,
        value: &Self::Object,
        exponent: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 对标准单项式应用已准备的原位乘法协议。
    /// Apply the prepared in-place multiplication protocol for a canonical monomial.
    fn multiply_in_place(
        &mut self,
        lhs: Self::Object,
        rhs: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 应用普通乘法协议。
    /// Apply the ordinary multiplication protocol.
    fn multiply(
        &mut self,
        lhs: &Self::Object,
        rhs: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 通过宿主 `builtins.sum` 汇总标准多项式项。
    /// Sum canonical-polynomial terms through the host `builtins.sum`.
    fn sum_canonical_polynomial(
        &mut self,
        terms: &Self::Object,
        bindings: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 准备线性多项式所需的原位加法与零值协议。
    /// Prepare the in-place addition and zero protocols for a linear polynomial.
    fn prepare_linear_polynomial(&mut self) -> Result<(), Self::Error>;

    /// 打开多项式项迭代器。
    /// Open a polynomial-term cursor.
    fn term_cursor(&mut self, terms: &Self::Object) -> Result<Self::TermCursor, Self::Error>;

    /// 读取下一个多项式项。
    /// Read the next polynomial term.
    fn next_term(
        &mut self,
        cursor: &mut Self::TermCursor,
    ) -> Result<Option<Self::Term>, Self::Error>;

    /// 读取线性项的符号。
    /// Read the symbol of a linear term.
    fn term_symbol(&mut self, term: &Self::Term) -> Result<Self::Object, Self::Error>;

    /// 使用一个绑定值求线性项。
    /// Evaluate a linear term with one binding value.
    fn evaluate_unary_term(
        &mut self,
        term: &Self::Term,
        value: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 对多项式结果应用已准备的原位加法协议。
    /// Apply the prepared in-place addition protocol to a polynomial result.
    fn add_in_place(
        &mut self,
        result: Self::Object,
        contribution: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 准备二次多项式所需的原位加法、乘法和零值协议。
    /// Prepare the in-place addition, multiplication, and zero protocols for a quadratic
    /// polynomial.
    fn prepare_quadratic_polynomial(&mut self) -> Result<(), Self::Error>;

    /// 读取二次项的左侧符号。
    /// Read the left symbol of a quadratic term.
    fn quadratic_term_lhs(&mut self, term: &Self::Term) -> Result<Self::Object, Self::Error>;

    /// 读取二次项的右侧符号。
    /// Read the right symbol of a quadratic term.
    fn quadratic_term_rhs(&mut self, term: &Self::Term) -> Result<Self::Object, Self::Error>;

    /// 使用左右绑定值求二次项。
    /// Evaluate a quadratic term with left and right binding values.
    fn evaluate_binary_term(
        &mut self,
        term: &Self::Term,
        lhs: &Self::Object,
        rhs: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;

    /// 打开线性项字典项迭代器。
    /// Open the linear-term mapping-entry cursor.
    fn linear_entry_cursor(
        &mut self,
        linear_terms: &Self::Object,
    ) -> Result<Self::LinearEntryCursor, Self::Error>;

    /// 读取下一个线性项字典项。
    /// Read the next linear-term mapping entry.
    fn next_linear_entry(
        &mut self,
        cursor: &mut Self::LinearEntryCursor,
    ) -> Result<Option<Self::LinearEntry>, Self::Error>;

    /// 拆解线性项字典项的符号与系数。
    /// Split a linear-term mapping entry into its symbol and coefficient.
    fn linear_entry_parts(
        &mut self,
        entry: Self::LinearEntry,
    ) -> Result<(Self::Object, Self::Object), Self::Error>;

    /// 通过准备阶段取得的零值提取当前对象。
    /// Retrieve the zero object prepared by the latest preparation call.
    fn prepared_zero(&mut self) -> Result<Self::Object, Self::Error>;
}

/// 按既有顺序求标准单项式。
/// Evaluate a canonical monomial in the established order.
pub fn evaluate_canonical_monomial<R>(
    monomial: &R::Object,
    bindings: &R::Object,
    runtime: &mut R,
) -> Result<R::Object, PolynomialValueEvaluationError<R::Error>>
where
    R: PolynomialValueEvaluationHostRuntime,
{
    let mut result = runtime
        .monomial_coefficient(monomial)
        .map_err(PolynomialValueEvaluationError::Host)?;
    runtime
        .prepare_canonical_monomial()
        .map_err(PolynomialValueEvaluationError::Host)?;
    let mut cursor = runtime
        .power_entry_cursor(monomial)
        .map_err(PolynomialValueEvaluationError::Host)?;
    while let Some(entry) = runtime
        .next_power_entry(&mut cursor)
        .map_err(PolynomialValueEvaluationError::Host)?
    {
        let symbol = runtime
            .power_entry_symbol(&entry)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let exponent = runtime
            .power_entry_exponent(&entry)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let value = runtime
            .binding_or_zero(bindings, &symbol)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let factor = runtime
            .power(&value, &exponent)
            .map_err(PolynomialValueEvaluationError::Host)?;
        result = runtime
            .multiply_in_place(result, &factor)
            .map_err(PolynomialValueEvaluationError::Host)?;
    }
    Ok(result)
}

/// 按既有顺序求线性单项式。
/// Evaluate a linear monomial in the established order.
pub fn evaluate_linear_monomial<R>(
    monomial: &R::Object,
    value: &R::Object,
    runtime: &mut R,
) -> Result<R::Object, PolynomialValueEvaluationError<R::Error>>
where
    R: PolynomialValueEvaluationHostRuntime,
{
    let coefficient = runtime
        .monomial_coefficient(monomial)
        .map_err(PolynomialValueEvaluationError::Host)?;
    runtime
        .multiply(&coefficient, value)
        .map_err(PolynomialValueEvaluationError::Host)
}

/// 按既有顺序求二次单项式。
/// Evaluate a quadratic monomial in the established order.
pub fn evaluate_quadratic_monomial<R>(
    monomial: &R::Object,
    lhs: &R::Object,
    rhs: &R::Object,
    runtime: &mut R,
) -> Result<R::Object, PolynomialValueEvaluationError<R::Error>>
where
    R: PolynomialValueEvaluationHostRuntime,
{
    let coefficient = runtime
        .monomial_coefficient(monomial)
        .map_err(PolynomialValueEvaluationError::Host)?;
    let scaled = runtime
        .multiply(&coefficient, lhs)
        .map_err(PolynomialValueEvaluationError::Host)?;
    runtime
        .multiply(&scaled, rhs)
        .map_err(PolynomialValueEvaluationError::Host)
}

/// 通过既有宿主的 `builtins.sum` 求标准多项式。
/// Evaluate a canonical polynomial through the established host `builtins.sum`.
pub fn evaluate_canonical_polynomial<R>(
    terms: &R::Object,
    bindings: &R::Object,
    runtime: &mut R,
) -> Result<R::Object, PolynomialValueEvaluationError<R::Error>>
where
    R: PolynomialValueEvaluationHostRuntime,
{
    runtime
        .sum_canonical_polynomial(terms, bindings)
        .map_err(PolynomialValueEvaluationError::Host)
}

/// 按线性项输入顺序求线性多项式。
/// Evaluate a linear polynomial in linear-term input order.
pub fn evaluate_linear_polynomial<R>(
    terms: &R::Object,
    constant: &R::Object,
    bindings: &R::Object,
    runtime: &mut R,
) -> Result<R::Object, PolynomialValueEvaluationError<R::Error>>
where
    R: PolynomialValueEvaluationHostRuntime,
{
    runtime
        .prepare_linear_polynomial()
        .map_err(PolynomialValueEvaluationError::Host)?;
    let mut result = runtime
        .clone_object(constant)
        .map_err(PolynomialValueEvaluationError::Host)?;
    let mut cursor = runtime
        .term_cursor(terms)
        .map_err(PolynomialValueEvaluationError::Host)?;
    while let Some(term) = runtime
        .next_term(&mut cursor)
        .map_err(PolynomialValueEvaluationError::Host)?
    {
        let symbol = runtime
            .term_symbol(&term)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let value = runtime
            .binding_or_zero(bindings, &symbol)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let contribution = runtime
            .evaluate_unary_term(&term, &value)
            .map_err(PolynomialValueEvaluationError::Host)?;
        result = runtime
            .add_in_place(result, &contribution)
            .map_err(PolynomialValueEvaluationError::Host)?;
    }
    Ok(result)
}

/// 按二次项、线性字典项和常数项顺序求二次多项式。
/// Evaluate a quadratic polynomial in quadratic, linear-mapping, and constant order.
pub fn evaluate_quadratic_polynomial<R>(
    quadratic_terms: &R::Object,
    linear_terms: &R::Object,
    constant: &R::Object,
    bindings: &R::Object,
    runtime: &mut R,
) -> Result<R::Object, PolynomialValueEvaluationError<R::Error>>
where
    R: PolynomialValueEvaluationHostRuntime,
{
    runtime
        .prepare_quadratic_polynomial()
        .map_err(PolynomialValueEvaluationError::Host)?;
    let mut result = runtime
        .clone_object(constant)
        .map_err(PolynomialValueEvaluationError::Host)?;
    let mut quadratic_cursor = runtime
        .term_cursor(quadratic_terms)
        .map_err(PolynomialValueEvaluationError::Host)?;
    while let Some(term) = runtime
        .next_term(&mut quadratic_cursor)
        .map_err(PolynomialValueEvaluationError::Host)?
    {
        let lhs_symbol = runtime
            .quadratic_term_lhs(&term)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let rhs_symbol = runtime
            .quadratic_term_rhs(&term)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let lhs = runtime
            .binding_or_zero(bindings, &lhs_symbol)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let rhs = runtime
            .binding_or_zero(bindings, &rhs_symbol)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let contribution = runtime
            .evaluate_binary_term(&term, &lhs, &rhs)
            .map_err(PolynomialValueEvaluationError::Host)?;
        result = runtime
            .add_in_place(result, &contribution)
            .map_err(PolynomialValueEvaluationError::Host)?;
    }

    let mut linear_cursor = runtime
        .linear_entry_cursor(linear_terms)
        .map_err(PolynomialValueEvaluationError::Host)?;
    while let Some(entry) = runtime
        .next_linear_entry(&mut linear_cursor)
        .map_err(PolynomialValueEvaluationError::Host)?
    {
        let (symbol, coefficient) = runtime
            .linear_entry_parts(entry)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let value = runtime
            .binding_or_zero(bindings, &symbol)
            .map_err(PolynomialValueEvaluationError::Host)?;
        let contribution = runtime
            .multiply(&coefficient, &value)
            .map_err(PolynomialValueEvaluationError::Host)?;
        result = runtime
            .add_in_place(result, &contribution)
            .map_err(PolynomialValueEvaluationError::Host)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{
        PolynomialValueEvaluationError, PolynomialValueEvaluationHostRuntime,
        evaluate_canonical_monomial, evaluate_canonical_polynomial, evaluate_linear_monomial,
        evaluate_linear_polynomial, evaluate_quadratic_monomial, evaluate_quadratic_polynomial,
    };

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
        power_entries: Vec<(String, i32)>,
        terms: Vec<String>,
        linear_entries: Vec<(String, i32)>,
        prepared_zero: Option<f64>,
        fail_after: Option<usize>,
    }

    impl Runtime {
        fn event(&mut self, event: impl Into<String>) -> Result<(), String> {
            if self.fail_after == Some(self.events.len()) {
                return Err("host failure".to_owned());
            }
            self.events.push(event.into());
            Ok(())
        }
    }

    impl PolynomialValueEvaluationHostRuntime for Runtime {
        type Object = String;
        type PowerCursor = VecDeque<(String, i32)>;
        type PowerEntry = (String, i32);
        type TermCursor = VecDeque<String>;
        type Term = String;
        type LinearEntryCursor = VecDeque<(String, i32)>;
        type LinearEntry = (String, i32);
        type Error = String;

        fn clone_object(&mut self, object: &Self::Object) -> Result<Self::Object, String> {
            Ok(object.clone())
        }

        fn monomial_coefficient(&mut self, monomial: &String) -> Result<String, String> {
            self.event(format!("coefficient:{monomial}"))?;
            Ok(monomial.clone())
        }

        fn prepare_canonical_monomial(&mut self) -> Result<(), String> {
            self.prepared_zero = Some(0.0);
            self.event("prepare-canonical-monomial")
        }

        fn power_entry_cursor(&mut self, _monomial: &String) -> Result<Self::PowerCursor, String> {
            self.event("power-cursor")?;
            Ok(self.power_entries.clone().into())
        }

        fn next_power_entry(
            &mut self,
            cursor: &mut Self::PowerCursor,
        ) -> Result<Option<Self::PowerEntry>, String> {
            let Some(entry) = cursor.pop_front() else {
                return Ok(None);
            };
            self.event(format!("next-power:{}", entry.0))?;
            Ok(Some(entry))
        }

        fn power_entry_symbol(&mut self, entry: &Self::PowerEntry) -> Result<String, String> {
            Ok(entry.0.clone())
        }

        fn power_entry_exponent(&mut self, entry: &Self::PowerEntry) -> Result<String, String> {
            Ok(entry.1.to_string())
        }

        fn binding_or_zero(
            &mut self,
            _bindings: &String,
            symbol: &String,
        ) -> Result<String, String> {
            self.event(format!("get:{symbol}"))?;
            Ok(format!("{symbol}-value"))
        }

        fn power(&mut self, value: &String, exponent: &String) -> Result<String, String> {
            self.event(format!("pow:{value}:{exponent}"))?;
            Ok(format!("{value}^{exponent}"))
        }

        fn multiply_in_place(&mut self, lhs: String, rhs: &String) -> Result<String, String> {
            self.event(format!("imul:{lhs}:{rhs}"))?;
            Ok(rhs.clone())
        }

        fn multiply(&mut self, lhs: &String, rhs: &String) -> Result<String, String> {
            self.event(format!("mul:{lhs}:{rhs}"))?;
            Ok(format!("{lhs}*{rhs}"))
        }

        fn sum_canonical_polynomial(
            &mut self,
            terms: &String,
            bindings: &String,
        ) -> Result<String, String> {
            self.event(format!("sum:{terms}:{bindings}"))?;
            Ok(format!("sum:{terms}:{bindings}"))
        }

        fn prepare_linear_polynomial(&mut self) -> Result<(), String> {
            self.prepared_zero = Some(0.0);
            self.event("prepare-linear-polynomial")
        }

        fn term_cursor(&mut self, terms: &String) -> Result<Self::TermCursor, String> {
            self.event(format!("term-cursor:{terms}"))?;
            Ok(self.terms.clone().into())
        }

        fn next_term(
            &mut self,
            cursor: &mut Self::TermCursor,
        ) -> Result<Option<Self::Term>, String> {
            let Some(term) = cursor.pop_front() else {
                return Ok(None);
            };
            self.event(format!("next-term:{term}"))?;
            Ok(Some(term))
        }

        fn term_symbol(&mut self, term: &String) -> Result<String, String> {
            Ok(term.clone())
        }

        fn evaluate_unary_term(&mut self, term: &String, value: &String) -> Result<String, String> {
            self.event(format!("evaluate:{term}:{value}"))?;
            Ok(format!("contribution-{term}"))
        }

        fn add_in_place(
            &mut self,
            result: String,
            contribution: &String,
        ) -> Result<String, String> {
            self.event(format!("iadd:{result}:{contribution}"))?;
            Ok(contribution.clone())
        }

        fn prepare_quadratic_polynomial(&mut self) -> Result<(), String> {
            self.prepared_zero = Some(0.0);
            self.event("prepare-quadratic-polynomial")
        }

        fn quadratic_term_lhs(&mut self, term: &String) -> Result<String, String> {
            Ok(format!("lhs-{term}"))
        }

        fn quadratic_term_rhs(&mut self, term: &String) -> Result<String, String> {
            Ok(format!("rhs-{term}"))
        }

        fn evaluate_binary_term(
            &mut self,
            term: &String,
            lhs: &String,
            rhs: &String,
        ) -> Result<String, String> {
            self.event(format!("evaluate-quadratic:{term}:{lhs}:{rhs}"))?;
            Ok(format!("quadratic-{term}"))
        }

        fn linear_entry_cursor(
            &mut self,
            linear_terms: &String,
        ) -> Result<Self::LinearEntryCursor, String> {
            self.event(format!("linear-cursor:{linear_terms}"))?;
            Ok(self.linear_entries.clone().into())
        }

        fn next_linear_entry(
            &mut self,
            cursor: &mut Self::LinearEntryCursor,
        ) -> Result<Option<Self::LinearEntry>, String> {
            let Some(entry) = cursor.pop_front() else {
                return Ok(None);
            };
            self.event(format!("next-linear:{}", entry.0))?;
            Ok(Some(entry))
        }

        fn linear_entry_parts(
            &mut self,
            entry: Self::LinearEntry,
        ) -> Result<(String, String), String> {
            Ok((entry.0, entry.1.to_string()))
        }

        fn prepared_zero(&mut self) -> Result<String, String> {
            Ok(self.prepared_zero.unwrap_or_default().to_string())
        }
    }

    #[test]
    fn canonical_monomial_uses_rust_order_and_stops_after_failure() {
        let mut runtime = Runtime {
            power_entries: vec![("x".to_owned(), 2), ("y".to_owned(), 3)],
            fail_after: Some(5),
            ..Runtime::default()
        };

        let error = evaluate_canonical_monomial(
            &"coefficient".to_owned(),
            &"bindings".to_owned(),
            &mut runtime,
        )
        .unwrap_err();

        assert_eq!(
            error,
            PolynomialValueEvaluationError::Host("host failure".to_owned())
        );
        assert_eq!(
            runtime.events,
            [
                "coefficient:coefficient",
                "prepare-canonical-monomial",
                "power-cursor",
                "next-power:x",
                "get:x",
            ]
        );
    }

    #[test]
    fn linear_polynomial_uses_bound_order_and_stops_after_iadd_failure() {
        let mut runtime = Runtime {
            terms: vec!["x".to_owned(), "y".to_owned()],
            fail_after: Some(5),
            ..Runtime::default()
        };

        assert_eq!(
            evaluate_linear_polynomial(
                &"terms".to_owned(),
                &"constant".to_owned(),
                &"bindings".to_owned(),
                &mut runtime,
            ),
            Err(PolynomialValueEvaluationError::Host(
                "host failure".to_owned()
            ))
        );
        assert_eq!(
            runtime.events,
            [
                "prepare-linear-polynomial",
                "term-cursor:terms",
                "next-term:x",
                "get:x",
                "evaluate:x:x-value",
            ]
        );
    }

    #[test]
    fn quadratic_polynomial_preserves_quadratic_then_linear_domain_order() {
        let mut runtime = Runtime {
            terms: vec!["xy".to_owned()],
            linear_entries: vec![("x".to_owned(), 4)],
            ..Runtime::default()
        };

        let result = evaluate_quadratic_polynomial(
            &"quadratic".to_owned(),
            &"linear".to_owned(),
            &"constant".to_owned(),
            &"bindings".to_owned(),
            &mut runtime,
        )
        .unwrap();

        assert_eq!(result, "4*x-value");
        assert_eq!(
            runtime.events,
            [
                "prepare-quadratic-polynomial",
                "term-cursor:quadratic",
                "next-term:xy",
                "get:lhs-xy",
                "get:rhs-xy",
                "evaluate-quadratic:xy:lhs-xy-value:rhs-xy-value",
                "iadd:constant:quadratic-xy",
                "linear-cursor:linear",
                "next-linear:x",
                "get:x",
                "mul:4:x-value",
                "iadd:quadratic-xy:4*x-value",
            ]
        );
    }

    #[test]
    fn monomial_multiplication_and_canonical_sum_use_host_protocols() {
        let mut runtime = Runtime::default();

        assert_eq!(
            evaluate_linear_monomial(&"coefficient".to_owned(), &"x".to_owned(), &mut runtime),
            Ok("coefficient*x".to_owned())
        );
        assert_eq!(
            evaluate_quadratic_monomial(
                &"coefficient".to_owned(),
                &"x".to_owned(),
                &"y".to_owned(),
                &mut runtime,
            ),
            Ok("coefficient*x*y".to_owned())
        );
        assert_eq!(
            evaluate_canonical_polynomial(
                &"terms".to_owned(),
                &"bindings".to_owned(),
                &mut runtime,
            ),
            Ok("sum:terms:bindings".to_owned())
        );
        assert_eq!(
            runtime.events,
            [
                "coefficient:coefficient",
                "mul:coefficient:x",
                "coefficient:coefficient",
                "mul:coefficient:x",
                "mul:coefficient*x:y",
                "sum:terms:bindings"
            ]
        );
    }
}
