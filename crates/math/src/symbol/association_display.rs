//! 符号关联 DTO 的显示与标识协议。
//! Display and identity protocols for symbol-association DTOs.
//!
//! Rust 固定公开字符串形状和宿主回调顺序；宿主只提供两侧格式化协议以及
//! 符号相等协议。
//! Rust fixes the public text shape and host callback order. The host supplies
//! only the two formatting protocols and the symbol equality protocol.

/// 符号关联 DTO 的公开文本形状。
/// Public text shape for a symbol-association DTO.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolAssociationFormat {
    /// `symbol(dimension)`。
    /// `symbol(dimension)`.
    Dimensioned,
    /// `symbol -> identity`。
    /// `symbol -> identity`.
    Identity,
    /// `symbol = quantity`。
    /// `symbol = quantity`.
    Quantity,
}

/// 关联 DTO 格式化所需的宿主协议。
/// Host protocol required to format an association DTO.
pub trait SymbolAssociationFormatRuntime<Symbol: ?Sized, Value: ?Sized> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 按宿主格式化协议渲染符号侧。
    /// Render the symbol side through host formatting semantics.
    fn format_symbol(&mut self, symbol: &Symbol) -> Result<String, Self::Error>;

    /// 按宿主格式化协议渲染关联值。
    /// Render the associated value through host formatting semantics.
    fn format_value(&mut self, value: &Value) -> Result<String, Self::Error>;
}

/// 按既有 Python f-string 顺序格式化符号关联 DTO。
/// Format a symbol-association DTO using established Python f-string order.
///
/// 两侧都以空 format spec 渲染。符号侧成功后才会渲染关联值；任一宿主调用失败
/// 都立即返回，且不会应用 Rust 侧的默认字符串拼接。
/// Both sides render with an empty format spec. The associated value is rendered
/// only after the symbol side succeeds. Any host failure returns immediately
/// without applying Rust-side default concatenation.
pub fn format_symbol_association<Symbol, Value, R>(
    symbol: &Symbol,
    value: &Value,
    format: SymbolAssociationFormat,
    runtime: &mut R,
) -> Result<String, R::Error>
where
    Symbol: ?Sized,
    Value: ?Sized,
    R: SymbolAssociationFormatRuntime<Symbol, Value>,
{
    let symbol = runtime.format_symbol(symbol)?;
    let value = runtime.format_value(value)?;
    Ok(match format {
        SymbolAssociationFormat::Dimensioned => format!("{symbol}({value})"),
        SymbolAssociationFormat::Identity => format!("{symbol} -> {value}"),
        SymbolAssociationFormat::Quantity => format!("{symbol} = {value}"),
    })
}

/// 符号标识匹配所需的宿主协议。
/// Host protocol required for symbol-identity matching.
pub trait SymbolIdentityMatchRuntime<Symbol: ?Sized, Query: ?Sized> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 宿主相等协议的结果。保留原对象，不强制转换为 `bool`。
    /// Result of the host equality protocol. Preserve the original object
    /// without forcing a `bool` conversion.
    type Match;

    /// 按宿主 `==` 协议比较已存符号与查询对象。
    /// Compare the stored symbol and query object through the host `==` protocol.
    fn matches(&mut self, symbol: &Symbol, query: &Query) -> Result<Self::Match, Self::Error>;
}

/// 通过宿主相等协议比较符号标识中的符号。
/// Compare the symbol stored by a symbol identity through the host equality protocol.
///
/// 该函数不解释结果真假，也不复制反射比较规则；Python 最终返回的对象身份由
/// PyO3 边界保留。
/// This function neither interprets truth nor duplicates reflected-comparison
/// rules; the PyO3 boundary preserves the identity of the object returned to
/// Python.
pub fn match_symbol_identity<Symbol, Query, R>(
    symbol: &Symbol,
    query: &Query,
    runtime: &mut R,
) -> Result<R::Match, R::Error>
where
    Symbol: ?Sized,
    Query: ?Sized,
    R: SymbolIdentityMatchRuntime<Symbol, Query>,
{
    runtime.matches(symbol, query)
}

#[cfg(test)]
mod tests {
    use super::{
        SymbolAssociationFormat, SymbolAssociationFormatRuntime, SymbolIdentityMatchRuntime,
        format_symbol_association, match_symbol_identity,
    };

    #[derive(Default)]
    struct FormatRuntime {
        events: Vec<&'static str>,
        fail_value: bool,
    }

    impl SymbolAssociationFormatRuntime<str, str> for FormatRuntime {
        type Error = &'static str;

        fn format_symbol(&mut self, symbol: &str) -> Result<String, Self::Error> {
            self.events.push("symbol");
            Ok(symbol.to_string())
        }

        fn format_value(&mut self, value: &str) -> Result<String, Self::Error> {
            self.events.push("value");
            if self.fail_value {
                return Err("value failed");
            }
            Ok(value.to_string())
        }
    }

    #[test]
    fn formats_each_association_shape_in_protocol_order() {
        for (format, expected) in [
            (SymbolAssociationFormat::Dimensioned, "x(meters)"),
            (SymbolAssociationFormat::Identity, "x -> model.x"),
            (SymbolAssociationFormat::Quantity, "x = 7"),
        ] {
            let mut runtime = FormatRuntime::default();
            let value = match format {
                SymbolAssociationFormat::Dimensioned => "meters",
                SymbolAssociationFormat::Identity => "model.x",
                SymbolAssociationFormat::Quantity => "7",
            };
            let rendered = format_symbol_association("x", value, format, &mut runtime);

            assert_eq!(rendered, Ok(expected.to_string()));
            assert_eq!(runtime.events, ["symbol", "value"]);
        }
    }

    #[test]
    fn value_failure_preserves_host_error_after_symbol_formatting() {
        let mut runtime = FormatRuntime {
            fail_value: true,
            ..FormatRuntime::default()
        };

        let rendered = format_symbol_association(
            "x",
            "value",
            SymbolAssociationFormat::Dimensioned,
            &mut runtime,
        );

        assert_eq!(rendered, Err("value failed"));
        assert_eq!(runtime.events, ["symbol", "value"]);
    }

    #[derive(Default)]
    struct MatchRuntime {
        events: Vec<&'static str>,
    }

    impl SymbolIdentityMatchRuntime<str, str> for MatchRuntime {
        type Error = &'static str;
        type Match = String;

        fn matches(&mut self, symbol: &str, query: &str) -> Result<Self::Match, Self::Error> {
            self.events.push("match");
            Ok(format!("{symbol}:{query}"))
        }
    }

    #[test]
    fn identity_matching_returns_the_raw_host_protocol_result() {
        let mut runtime = MatchRuntime::default();

        let matched = match_symbol_identity("x", "x", &mut runtime);

        assert_eq!(matched, Ok("x:x".to_string()));
        assert_eq!(runtime.events, ["match"]);
    }
}
