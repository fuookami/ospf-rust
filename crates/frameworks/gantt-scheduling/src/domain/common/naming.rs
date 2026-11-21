//! Gantt 模型名称组合 / Gantt model-name composition.

/// 名称组合所需的宿主格式与拼接协议。
/// Host formatting and joining protocols required for model-name composition.
pub trait QualifiedNameBackend {
    type Object;
    type Error;

    fn text(&self, value: &str) -> Result<Self::Object, Self::Error>;
    fn format(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    fn join(&self, pieces: &[Self::Object]) -> Result<Self::Object, Self::Error>;
}

/// 用下划线连接目标和约束名称 / Join objective and constraint names with underscores.
pub fn qualified_name<B: QualifiedNameBackend>(
    backend: &B,
    prefix: &B::Object,
    parts: &[B::Object],
) -> Result<B::Object, B::Error> {
    let mut pieces = Vec::with_capacity(1 + parts.len() * 2);
    pieces.push(backend.format(prefix)?);
    for part in parts {
        pieces.push(backend.text("_")?);
        pieces.push(backend.format(part)?);
    }
    backend.join(&pieces)
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::{QualifiedNameBackend, qualified_name};

    struct StringBackend;

    impl QualifiedNameBackend for StringBackend {
        type Object = String;
        type Error = Infallible;

        fn text(&self, value: &str) -> Result<Self::Object, Self::Error> {
            Ok(value.to_owned())
        }

        fn format(&self, value: &Self::Object) -> Result<Self::Object, Self::Error> {
            Ok(value.clone())
        }

        fn join(&self, pieces: &[Self::Object]) -> Result<Self::Object, Self::Error> {
            Ok(pieces.concat())
        }
    }

    #[test]
    fn qualified_name_formats_prefix_and_parts_in_order() {
        let backend = StringBackend;
        let parts = vec!["slot".to_owned(), "0.0".to_owned(), "1.0".to_owned()];

        assert_eq!(
            qualified_name(&backend, &"usage".to_owned(), &parts).unwrap(),
            "usage_slot_0.0_1.0"
        );
        assert_eq!(
            qualified_name(&backend, &"objective".to_owned(), &[]).unwrap(),
            "objective"
        );
    }
}
