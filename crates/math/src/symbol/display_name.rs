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

#[cfg(test)]
mod tests {
    use super::{SymbolDisplayNameRuntime, parse_symbol_display_index};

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
}
