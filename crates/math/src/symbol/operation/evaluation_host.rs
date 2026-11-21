//! 多项式字符串绑定与求值编排。
//! Polynomial string-binding and evaluation orchestration.
//!
//! Rust 负责符号遍历、显示名到内部名的绑定选择、缺失绑定跳过、数值转换顺序和求值调用。
//! 宿主只提供属性、映射、迭代、数值转换、容器和求值协议。
//! Rust owns symbol traversal, display-name/internal-name binding selection, missing-binding
//! skipping, conversion order, and the evaluation call; the host supplies only property,
//! mapping, iteration, numeric-conversion, container, and evaluation protocols.

/// 多项式绑定或求值编排错误。
/// Polynomial binding or evaluation orchestration error.
#[derive(Debug, PartialEq, Eq)]
pub enum PolynomialEvaluationError<E> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(E),
}

/// 字符串绑定方式多项式求值所需的宿主协议。
/// Host protocol required for polynomial evaluation through string bindings.
pub trait PolynomialEvaluationHostRuntime {
    /// 输入多项式句柄。
    /// Input-polynomial handle.
    type Polynomial;
    /// 符号集合句柄。
    /// Symbol-collection handle.
    type Symbols;
    /// 单个符号句柄。
    /// Single-symbol handle.
    type Symbol;
    /// 绑定映射句柄。
    /// Binding-mapping handle.
    type Bindings;
    /// 绑定键句柄。
    /// Binding-key handle.
    type Key;
    /// 原始绑定值句柄。
    /// Raw binding-value handle.
    type BindingValue;
    /// 转换后的数值句柄。
    /// Converted numeric-value handle.
    type NumericValue;
    /// 求值结果句柄。
    /// Evaluation-result handle.
    type Value;
    /// 已解析符号绑定映射句柄。
    /// Resolved symbol-binding mapping handle.
    type ResolvedBindings;
    /// 符号迭代器句柄。
    /// Symbol-cursor handle.
    type SymbolCursor;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 读取多项式公开的符号集合。
    /// Read the polynomial's public symbol collection.
    fn polynomial_symbols(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Self::Symbols, Self::Error>;

    /// 创建已解析绑定映射。
    /// Create the resolved-binding mapping.
    fn new_resolved_bindings(&mut self) -> Result<Self::ResolvedBindings, Self::Error>;

    /// 打开符号迭代器。
    /// Open the symbol iterator.
    fn symbol_cursor(&mut self, symbols: &Self::Symbols)
    -> Result<Self::SymbolCursor, Self::Error>;

    /// 读取下一个符号。
    /// Read the next symbol.
    fn next_symbol(
        &mut self,
        cursor: &mut Self::SymbolCursor,
    ) -> Result<Option<Self::Symbol>, Self::Error>;

    /// 读取符号显示名。
    /// Read the symbol display name.
    fn display_name(&mut self, symbol: &Self::Symbol) -> Result<Self::Key, Self::Error>;

    /// 读取符号内部名。
    /// Read the symbol internal name.
    fn variable_name(&mut self, symbol: &Self::Symbol) -> Result<Self::Key, Self::Error>;

    /// 检查绑定映射是否包含键。
    /// Check whether the binding mapping contains a key.
    fn bindings_contains(
        &mut self,
        bindings: &Self::Bindings,
        key: &Self::Key,
    ) -> Result<bool, Self::Error>;

    /// 读取绑定映射中的值。
    /// Read a value from the binding mapping.
    fn binding_value(
        &mut self,
        bindings: &Self::Bindings,
        key: &Self::Key,
    ) -> Result<Self::BindingValue, Self::Error>;

    /// 按既有 `float` 边界转换绑定值。
    /// Convert a binding value through the established `float` boundary.
    fn convert_binding_value(
        &mut self,
        value: Self::BindingValue,
    ) -> Result<Self::NumericValue, Self::Error>;

    /// 把转换后的数值写入已解析绑定映射。
    /// Insert a converted value into the resolved-binding mapping.
    fn set_resolved_binding(
        &mut self,
        resolved: &mut Self::ResolvedBindings,
        symbol: &Self::Symbol,
        value: Self::NumericValue,
    ) -> Result<(), Self::Error>;

    /// 使用已解析绑定求值多项式。
    /// Evaluate the polynomial with resolved bindings.
    fn evaluate(
        &mut self,
        polynomial: &Self::Polynomial,
        bindings: &Self::ResolvedBindings,
    ) -> Result<Self::Value, Self::Error>;
}

fn resolve_bindings<R>(
    symbols: &R::Symbols,
    bindings: &R::Bindings,
    runtime: &mut R,
) -> Result<R::ResolvedBindings, PolynomialEvaluationError<R::Error>>
where
    R: PolynomialEvaluationHostRuntime,
{
    let mut resolved = runtime
        .new_resolved_bindings()
        .map_err(PolynomialEvaluationError::Host)?;
    let mut cursor = runtime
        .symbol_cursor(symbols)
        .map_err(PolynomialEvaluationError::Host)?;
    while let Some(symbol) = runtime
        .next_symbol(&mut cursor)
        .map_err(PolynomialEvaluationError::Host)?
    {
        let display_name = runtime
            .display_name(&symbol)
            .map_err(PolynomialEvaluationError::Host)?;
        let source = if runtime
            .bindings_contains(bindings, &display_name)
            .map_err(PolynomialEvaluationError::Host)?
        {
            Some(display_name)
        } else {
            let name = runtime
                .variable_name(&symbol)
                .map_err(PolynomialEvaluationError::Host)?;
            runtime
                .bindings_contains(bindings, &name)
                .map_err(PolynomialEvaluationError::Host)?
                .then_some(name)
        };
        if let Some(source) = source {
            let value = runtime
                .binding_value(bindings, &source)
                .map_err(PolynomialEvaluationError::Host)?;
            let value = runtime
                .convert_binding_value(value)
                .map_err(PolynomialEvaluationError::Host)?;
            runtime
                .set_resolved_binding(&mut resolved, &symbol, value)
                .map_err(PolynomialEvaluationError::Host)?;
        }
    }
    Ok(resolved)
}

/// 读取多项式符号并从字符串绑定构造符号值映射。
/// Read polynomial symbols and build a symbol-value mapping from string bindings.
pub fn evaluate_polynomial<R>(
    polynomial: &R::Polynomial,
    bindings: &R::Bindings,
    runtime: &mut R,
) -> Result<R::Value, PolynomialEvaluationError<R::Error>>
where
    R: PolynomialEvaluationHostRuntime,
{
    let symbols = runtime
        .polynomial_symbols(polynomial)
        .map_err(PolynomialEvaluationError::Host)?;
    evaluate_polynomial_with_symbols(polynomial, &symbols, bindings, runtime)
}

/// 使用已取得的符号集合构造绑定并求值。
/// Build bindings from an existing symbol collection and evaluate.
pub fn evaluate_polynomial_with_symbols<R>(
    polynomial: &R::Polynomial,
    symbols: &R::Symbols,
    bindings: &R::Bindings,
    runtime: &mut R,
) -> Result<R::Value, PolynomialEvaluationError<R::Error>>
where
    R: PolynomialEvaluationHostRuntime,
{
    let resolved = resolve_bindings(symbols, bindings, runtime)?;
    runtime
        .evaluate(polynomial, &resolved)
        .map_err(PolynomialEvaluationError::Host)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        PolynomialEvaluationError, PolynomialEvaluationHostRuntime, evaluate_polynomial,
        evaluate_polynomial_with_symbols,
    };

    #[derive(Clone, Debug)]
    struct TestSymbol {
        name: String,
        display_name: String,
    }

    #[derive(Default)]
    struct Runtime {
        symbols: Vec<TestSymbol>,
        events: Vec<String>,
        fail_contains: Option<String>,
    }

    impl PolynomialEvaluationHostRuntime for Runtime {
        type Polynomial = ();
        type Symbols = Vec<TestSymbol>;
        type Symbol = TestSymbol;
        type Bindings = HashMap<String, i32>;
        type Key = String;
        type BindingValue = i32;
        type NumericValue = i64;
        type Value = i64;
        type ResolvedBindings = Vec<(String, i64)>;
        type SymbolCursor = std::vec::IntoIter<TestSymbol>;
        type Error = String;

        fn polynomial_symbols(&mut self, _: &()) -> Result<Self::Symbols, Self::Error> {
            self.events.push("symbols".to_string());
            Ok(self.symbols.clone())
        }

        fn new_resolved_bindings(&mut self) -> Result<Self::ResolvedBindings, Self::Error> {
            self.events.push("new-bindings".to_string());
            Ok(Vec::new())
        }

        fn symbol_cursor(
            &mut self,
            symbols: &Self::Symbols,
        ) -> Result<Self::SymbolCursor, Self::Error> {
            self.events.push("symbol-cursor".to_string());
            Ok(symbols.clone().into_iter())
        }

        fn next_symbol(
            &mut self,
            cursor: &mut Self::SymbolCursor,
        ) -> Result<Option<Self::Symbol>, Self::Error> {
            Ok(cursor.next())
        }

        fn display_name(&mut self, symbol: &Self::Symbol) -> Result<Self::Key, Self::Error> {
            self.events.push(format!("display-name:{}", symbol.name));
            Ok(symbol.display_name.clone())
        }

        fn variable_name(&mut self, symbol: &Self::Symbol) -> Result<Self::Key, Self::Error> {
            self.events.push(format!("name:{}", symbol.name));
            Ok(symbol.name.clone())
        }

        fn bindings_contains(
            &mut self,
            bindings: &Self::Bindings,
            key: &Self::Key,
        ) -> Result<bool, Self::Error> {
            self.events.push(format!("contains:{key}"));
            if self.fail_contains.as_ref() == Some(key) {
                return Err("contains-failed".to_string());
            }
            Ok(bindings.contains_key(key))
        }

        fn binding_value(
            &mut self,
            bindings: &Self::Bindings,
            key: &Self::Key,
        ) -> Result<Self::BindingValue, Self::Error> {
            self.events.push(format!("value:{key}"));
            Ok(bindings[key])
        }

        fn convert_binding_value(
            &mut self,
            value: Self::BindingValue,
        ) -> Result<Self::NumericValue, Self::Error> {
            self.events.push(format!("convert:{value}"));
            Ok(i64::from(value))
        }

        fn set_resolved_binding(
            &mut self,
            resolved: &mut Self::ResolvedBindings,
            symbol: &Self::Symbol,
            value: Self::NumericValue,
        ) -> Result<(), Self::Error> {
            self.events.push(format!("set:{}:{value}", symbol.name));
            resolved.push((symbol.name.clone(), value));
            Ok(())
        }

        fn evaluate(
            &mut self,
            _: &Self::Polynomial,
            bindings: &Self::ResolvedBindings,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("evaluate".to_string());
            Ok(bindings.iter().map(|(_, value)| *value).sum())
        }
    }

    fn symbol(name: &str, display_name: &str) -> TestSymbol {
        TestSymbol {
            name: name.to_string(),
            display_name: display_name.to_string(),
        }
    }

    #[test]
    fn display_name_wins_without_reading_the_internal_name() {
        let mut runtime = Runtime {
            symbols: vec![symbol("x", "x_1")],
            ..Runtime::default()
        };
        let bindings = HashMap::from([("x_1".to_string(), 3), ("x".to_string(), 4)]);

        let result = evaluate_polynomial(&(), &bindings, &mut runtime).unwrap();

        assert_eq!(result, 3);
        assert!(!runtime.events.iter().any(|event| event == "name:x"));
        assert_eq!(
            runtime.events,
            vec![
                "symbols",
                "new-bindings",
                "symbol-cursor",
                "display-name:x",
                "contains:x_1",
                "value:x_1",
                "convert:3",
                "set:x:3",
                "evaluate",
            ]
        );
    }

    #[test]
    fn internal_name_is_the_fallback_and_missing_bindings_are_skipped() {
        let mut runtime = Runtime {
            symbols: vec![symbol("x", "x_1"), symbol("y", "y_1")],
            ..Runtime::default()
        };
        let bindings = HashMap::from([("x".to_string(), 4)]);

        let result = evaluate_polynomial_with_symbols(
            &(),
            &runtime.symbols.clone(),
            &bindings,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(result, 4);
        assert_eq!(
            runtime.events,
            vec![
                "new-bindings",
                "symbol-cursor",
                "display-name:x",
                "contains:x_1",
                "name:x",
                "contains:x",
                "value:x",
                "convert:4",
                "set:x:4",
                "display-name:y",
                "contains:y_1",
                "name:y",
                "contains:y",
                "evaluate",
            ]
        );
    }

    #[test]
    fn binding_failure_stops_before_later_symbols_and_evaluation() {
        let mut runtime = Runtime {
            symbols: vec![symbol("x", "x_1"), symbol("y", "y_1")],
            fail_contains: Some("x_1".to_string()),
            ..Runtime::default()
        };
        let bindings = HashMap::from([("x_1".to_string(), 3)]);

        let result = evaluate_polynomial(&(), &bindings, &mut runtime);

        assert_eq!(
            result,
            Err(PolynomialEvaluationError::Host(
                "contains-failed".to_string()
            ))
        );
        assert_eq!(
            runtime.events,
            vec![
                "symbols",
                "new-bindings",
                "symbol-cursor",
                "display-name:x",
                "contains:x_1",
            ]
        );
    }
}
