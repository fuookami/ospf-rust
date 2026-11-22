//! 符号显示名恢复协议。
//! Symbol display-name restoration protocol.
//!
//! Rust 负责最后分隔符、名称真假和后缀数字判定顺序；宿主只提供字符串与整数协议。
//! Rust owns the last-separator, name-truthiness, and numeric-suffix decision order;
//! the host only provides string and integer protocols.

/// 从显示名恢复索引所需的宿主协议。
/// Host protocol required to restore an index from a display name.
pub trait SymbolDisplayNameRuntime<Text: ?Sized> {
    /// 名称对象。
    /// Name object.
    type Name;

    /// 后缀对象。
    /// Suffix object.
    type Suffix;

    /// 索引对象。
    /// Index object.
    type Index;

    /// 宿主错误。
    /// Host error.
    type Error;

    /// 在最后一个下划线处做三段拆分。
    /// Partition at the last underscore into three parts.
    fn rpartition_underscore(
        &mut self,
        text: &Text,
    ) -> Result<(Self::Name, Self::Suffix), Self::Error>;

    /// 按宿主真假语义判断名称是否非空。
    /// Determine whether the name is truthy using host semantics.
    fn name_is_truthy(&mut self, name: &Self::Name) -> Result<bool, Self::Error>;

    /// 按宿主数字字符语义判断后缀。
    /// Determine whether the suffix is numeric using host semantics.
    fn suffix_is_digit(&mut self, suffix: &Self::Suffix) -> Result<bool, Self::Error>;

    /// 按宿主任意精度整数语义构造索引。
    /// Construct the index through the host's arbitrary-precision integer protocol.
    fn parse_index(&mut self, suffix: Self::Suffix) -> Result<Self::Index, Self::Error>;
}

/// 恢复 `name_index` 形式的索引；名称空或后缀非数字时返回 `None`。
/// Restore an index from `name_index`; return `None` when the name is empty or the
/// suffix is not numeric.
///
/// 协议调用顺序与既有 Python 实现一致：先做 `rpartition`，再判断名称真假；
/// 只有名称为真时才判断后缀，只有两者均满足时才调用整数构造。
/// Protocol calls match the established Python implementation: perform
/// `rpartition`, test name truthiness, test the suffix only for a truthy name,
/// and construct an integer only when both checks pass.
pub fn parse_symbol_display_index<Text: ?Sized, R>(
    text: &Text,
    runtime: &mut R,
) -> Result<Option<(R::Name, R::Index)>, R::Error>
where
    R: SymbolDisplayNameRuntime<Text>,
{
    let (name, suffix) = runtime.rpartition_underscore(text)?;
    if !runtime.name_is_truthy(&name)? || !runtime.suffix_is_digit(&suffix)? {
        return Ok(None);
    }
    let index = runtime.parse_index(suffix)?;
    Ok(Some((name, index)))
}

/// 显示名格式化所需的宿主协议。
/// Host protocol required to format a symbol display name.
pub trait SymbolDisplayNameFormatRuntime<Name: ?Sized, Index: ?Sized> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 按宿主比较协议判断索引是否等于零。
    /// Test whether the index equals zero using host comparison semantics.
    fn index_is_zero(&mut self, index: &Index) -> Result<bool, Self::Error>;

    /// 按宿主格式化协议渲染名称。
    /// Render the name through host formatting semantics.
    fn format_name(&mut self, name: &Name) -> Result<String, Self::Error>;

    /// 按宿主格式化协议渲染索引。
    /// Render the index through host formatting semantics.
    fn format_index(&mut self, index: &Index) -> Result<String, Self::Error>;
}

/// 格式化后的符号显示名。
/// Formatted symbol display name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormattedSymbolDisplayName<Name> {
    /// 索引为零时返回原名称对象。
    /// Return the original name object when the index is zero.
    NameOnly(Name),
    /// 非零索引时返回 `name_index` 文本。
    /// Return `name_index` text for a non-zero index.
    Indexed(String),
}

/// 按既有 Python 语义格式化符号显示名。
/// Format a symbol display name using the established Python semantics.
///
/// 宿主先按既有比较协议判断索引是否为零；为零时保留原名称对象且不调用格式化。
/// 非零时按名称、索引顺序各调用一次宿主格式化协议，再拼接固定下划线。
/// The host first tests whether the index is zero using established comparison
/// semantics. A zero index preserves the original name object and performs no
/// formatting. A non-zero index formats the name and then the index once before
/// joining them with a fixed underscore.
pub fn format_symbol_display_name<Name, Index, R>(
    name: Name,
    index: &Index,
    runtime: &mut R,
) -> Result<FormattedSymbolDisplayName<Name>, R::Error>
where
    R: SymbolDisplayNameFormatRuntime<Name, Index>,
{
    if runtime.index_is_zero(index)? {
        return Ok(FormattedSymbolDisplayName::NameOnly(name));
    }
    let name = runtime.format_name(&name)?;
    let index = runtime.format_index(index)?;
    Ok(FormattedSymbolDisplayName::Indexed(format!(
        "{name}_{index}"
    )))
}

#[cfg(test)]
mod tests {
    use super::{
        FormattedSymbolDisplayName, SymbolDisplayNameFormatRuntime, SymbolDisplayNameRuntime,
        format_symbol_display_name, parse_symbol_display_index,
    };

    #[derive(Default)]
    struct Runtime {
        events: Vec<&'static str>,
        digit: bool,
    }

    impl SymbolDisplayNameRuntime<str> for Runtime {
        type Name = String;
        type Suffix = String;
        type Index = usize;
        type Error = ();

        fn rpartition_underscore(&mut self, text: &str) -> Result<(String, String), ()> {
            self.events.push("rpartition");
            let (name, suffix) = text.rsplit_once('_').unwrap_or(("", text));
            Ok((name.to_string(), suffix.to_string()))
        }

        fn name_is_truthy(&mut self, name: &String) -> Result<bool, ()> {
            self.events.push("name");
            Ok(!name.is_empty())
        }

        fn suffix_is_digit(&mut self, _: &String) -> Result<bool, ()> {
            self.events.push("digit");
            Ok(self.digit)
        }

        fn parse_index(&mut self, suffix: String) -> Result<usize, ()> {
            self.events.push("index");
            Ok(suffix.parse().unwrap())
        }
    }

    #[test]
    fn parses_index_in_protocol_order() {
        let mut runtime = Runtime {
            digit: true,
            ..Runtime::default()
        };
        let parsed = parse_symbol_display_index("y_12", &mut runtime);
        assert_eq!(parsed, Ok(Some(("y".to_string(), 12))));
        assert_eq!(runtime.events, ["rpartition", "name", "digit", "index"]);
    }

    #[test]
    fn empty_name_short_circuits_suffix_check() {
        let mut runtime = Runtime::default();
        let parsed = parse_symbol_display_index("_1", &mut runtime);
        assert_eq!(parsed, Ok(None));
        assert_eq!(runtime.events, ["rpartition", "name"]);
    }

    #[test]
    fn nonnumeric_suffix_short_circuits_index_conversion() {
        let mut runtime = Runtime::default();
        let parsed = parse_symbol_display_index("y_x", &mut runtime);
        assert_eq!(parsed, Ok(None));
        assert_eq!(runtime.events, ["rpartition", "name", "digit"]);
    }

    #[derive(Default)]
    struct FormatRuntime {
        events: Vec<&'static str>,
    }

    impl SymbolDisplayNameFormatRuntime<String, i32> for FormatRuntime {
        type Error = ();

        fn index_is_zero(&mut self, index: &i32) -> Result<bool, ()> {
            self.events.push("index");
            Ok(*index == 0)
        }

        fn format_name(&mut self, name: &String) -> Result<String, ()> {
            self.events.push("name");
            Ok(name.clone())
        }

        fn format_index(&mut self, index: &i32) -> Result<String, ()> {
            self.events.push("value");
            Ok(index.to_string())
        }
    }

    #[test]
    fn zero_index_preserves_name_without_formatting() {
        let mut runtime = FormatRuntime::default();
        let formatted = format_symbol_display_name("x".to_string(), &0, &mut runtime);
        assert_eq!(
            formatted,
            Ok(FormattedSymbolDisplayName::NameOnly("x".to_string()))
        );
        assert_eq!(runtime.events, ["index"]);
    }

    #[test]
    fn nonzero_index_formats_name_then_index() {
        let mut runtime = FormatRuntime::default();
        let formatted = format_symbol_display_name("x".to_string(), &12, &mut runtime);
        assert_eq!(
            formatted,
            Ok(FormattedSymbolDisplayName::Indexed("x_12".to_string()))
        );
        assert_eq!(runtime.events, ["index", "name", "value"]);
    }
}
