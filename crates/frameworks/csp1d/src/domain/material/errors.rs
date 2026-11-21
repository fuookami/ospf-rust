//! CSP1D 不可变错误收集值 / Immutable CSP1D error collection value

/// 保持消息顺序和上下文的不可变错误集合 /
/// Immutable error collection preserving message order and context
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BareCsp1dErrors {
    /// 有序错误消息 / Ordered error messages
    pub messages: Vec<String>,
    /// 错误上下文 / Error context
    pub context: String,
}

impl BareCsp1dErrors {
    /// 创建空错误集合 / Create an empty error collection
    pub fn create(context: String) -> Self {
        Self {
            messages: Vec::new(),
            context,
        }
    }

    /// 追加一条消息并保持上下文 / Append one message and preserve context
    pub fn add(&self, message: String) -> Self {
        let mut next = self.clone();
        next.messages.push(message);
        next
    }

    /// 按输入顺序合并另一集合，并保留当前上下文 /
    /// Merge another collection in input order while preserving the current context
    pub fn merge(&self, other: &Self) -> Self {
        let mut messages = Vec::with_capacity(self.messages.len() + other.messages.len());
        messages.extend(self.messages.iter().cloned());
        messages.extend(other.messages.iter().cloned());
        Self {
            messages,
            context: self.context.clone(),
        }
    }

    /// 是否存在错误 / Whether any error exists
    pub fn has_errors(&self) -> bool {
        !self.messages.is_empty()
    }

    /// 错误消息数量 / Number of error messages
    pub fn count(&self) -> usize {
        self.messages.len()
    }

    /// 第一条错误消息 / First error message
    pub fn first(&self) -> Option<&str> {
        self.messages.first().map(String::as_str)
    }

    /// 用换行连接全部消息 / Join every message with newlines
    pub fn to_text(&self) -> String {
        self.messages.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collection_preserves_order_context_and_current_identity() {
        let left = BareCsp1dErrors::create("outer".into()).add("first".into());
        let right = BareCsp1dErrors::create("inner".into()).add("second".into());
        let merged = left.merge(&right);

        assert_eq!(merged.messages, ["first", "second"]);
        assert_eq!(merged.context, "outer");
        assert!(merged.has_errors());
        assert_eq!(merged.count(), 2);
        assert_eq!(merged.first(), Some("first"));
        assert_eq!(merged.to_text(), "first\nsecond");
        assert_eq!(left.messages, ["first"]);
    }

    #[test]
    fn empty_collection_matches_public_value_contract() {
        let errors = BareCsp1dErrors::create("context".into());

        assert!(!errors.has_errors());
        assert_eq!(errors.count(), 0);
        assert_eq!(errors.first(), None);
        assert_eq!(errors.to_text(), "");
    }
}
