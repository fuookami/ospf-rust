//! 有序命名值提取 / Ordered named-value extraction.

/// 支持缺省值的命名值来源。
/// Named-value source with optional lookup results.
pub trait NamedValueSource<K, V> {
    /// 来源失败 / Source failure.
    type Error;

    /// 查询一个值 / Look up one value.
    fn get(&mut self, key: &K) -> Result<Option<V>, Self::Error>;
}

/// 按输入键顺序提取值，并用工厂为每个缺失键创建缺省值。
/// Extract values in input-key order and create each missing default with a factory.
pub fn extract_ordered_values<I, K, V, S, E, F>(
    keys: I,
    source: &mut S,
    mut default: F,
) -> Result<Vec<(K, V)>, E>
where
    I: IntoIterator<Item = Result<K, E>>,
    S: NamedValueSource<K, V, Error = E>,
    F: FnMut() -> V,
{
    let mut values = Vec::new();
    for key in keys {
        let key = key?;
        let value = source.get(&key)?.unwrap_or_else(|| default());
        values.push((key, value));
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Source {
        values: HashMap<String, i32>,
        calls: Vec<String>,
    }

    impl NamedValueSource<String, i32> for Source {
        type Error = ();

        fn get(&mut self, key: &String) -> Result<Option<i32>, Self::Error> {
            self.calls.push(key.clone());
            Ok(self.values.get(key).copied())
        }
    }

    #[test]
    fn extraction_preserves_input_order_and_ignores_extra_values() {
        let mut source = Source {
            values: HashMap::from([("second".to_string(), 2), ("extra".to_string(), 9)]),
            calls: Vec::new(),
        };
        let values = extract_ordered_values(
            [Ok("first".to_string()), Ok("second".to_string())],
            &mut source,
            || 0,
        )
        .unwrap();

        assert_eq!(
            values,
            vec![("first".to_string(), 0), ("second".to_string(), 2),]
        );
        assert_eq!(source.calls, ["first", "second"]);
    }

    #[test]
    fn empty_input_does_not_query_source() {
        let mut source = Source::default();
        let values =
            extract_ordered_values(Vec::<Result<String, ()>>::new(), &mut source, || 0).unwrap();
        assert!(values.is_empty());
        assert!(source.calls.is_empty());
    }

    #[test]
    fn key_iteration_error_is_propagated() {
        let mut source = Source::default();
        let error = extract_ordered_values([Err::<String, ()>(())], &mut source, || 0).unwrap_err();
        assert_eq!(error, ());
        assert!(source.calls.is_empty());
    }
}
