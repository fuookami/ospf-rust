//! 宿主列表控制流。 / Host-list control flow.
//!
//! 本模块负责嵌套展平、横向转置和顺序分块；宿主运行时仅提供值、迭代器、
//! 真值、长度、切片及递归边界协议。
//! This module owns nested flattening, transverse transposition, and ordered chunking.
//! Host runtimes only supply values, iterators, truthiness, length, slicing, and recursion
//! boundary protocols.

/// 宿主列表控制流协议。
/// Host list-control protocol.
///
/// 实现方保留宿主对象身份、容器类型、异常和执行顺序。Rust 只决定控制流和结果发布位置。
/// Implementors retain host object identity, container types, errors, and execution order.
/// Rust decides only control flow and result publication.
pub trait HostListRuntime {
    /// 宿主值或对象句柄。
    /// Host value or object handle.
    type Value;

    /// 宿主迭代器。
    /// Host iterator.
    type Iterator;

    /// 宿主分块起始位置迭代器。
    /// Host iterator over chunk starts.
    type ChunkStarts;

    /// 宿主协议错误。
    /// Host protocol error.
    type Error;

    /// 判断值是否属于宿主列表类型。
    /// Check whether a value belongs to the host list type.
    fn is_list(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;

    /// 按宿主迭代协议创建迭代器。
    /// Create an iterator through the host iteration protocol.
    fn iterate(&mut self, value: &Self::Value) -> Result<Self::Iterator, Self::Error>;

    /// 按宿主迭代协议推进一次。
    /// Advance a host iterator once.
    fn next(&mut self, iterator: &mut Self::Iterator) -> Result<Option<Self::Value>, Self::Error>;

    /// 创建宿主列表容器。
    /// Create a host list container.
    fn new_list(&mut self) -> Result<Self::Value, Self::Error>;

    /// 向宿主列表追加一个现有对象引用。
    /// Append an existing object reference to a host list.
    fn append(&mut self, list: &mut Self::Value, value: &Self::Value) -> Result<(), Self::Error>;

    /// 按宿主真值协议判断值。
    /// Evaluate a value through the host truth protocol.
    fn truth(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;

    /// 进入一次宿主递归调用边界。
    /// Enter one host recursion boundary.
    fn enter_recursion(&mut self) -> Result<(), Self::Error>;

    /// 离开一次宿主递归调用边界。
    /// Leave one host recursion boundary.
    fn leave_recursion(&mut self);

    /// 判断分块大小是否不大于零。
    /// Check whether a chunk size is less than or equal to zero.
    fn chunk_size_non_positive(&mut self, size: &Self::Value) -> Result<bool, Self::Error>;

    /// 按宿主长度协议取得序列长度。
    /// Obtain sequence length through the host length protocol.
    fn sequence_length(&mut self, items: &Self::Value) -> Result<usize, Self::Error>;

    /// 按宿主范围协议创建分块起始位置迭代器。
    /// Create chunk starts through the host range protocol.
    fn chunk_starts(
        &mut self,
        length: usize,
        size: &Self::Value,
    ) -> Result<Self::ChunkStarts, Self::Error>;

    /// 推进一次分块起始位置迭代器。
    /// Advance the chunk-start iterator once.
    fn next_chunk_start(
        &mut self,
        starts: &mut Self::ChunkStarts,
    ) -> Result<Option<usize>, Self::Error>;

    /// 按宿主切片协议读取一个分块。
    /// Read one chunk through the host slicing protocol.
    fn slice_chunk(
        &mut self,
        items: &Self::Value,
        start: usize,
        size: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 深度优先展平宿主列表。
/// Depth-first flatten a host list.
///
/// 只有 [`HostListRuntime::is_list`] 认可的值会继续展开；其他值按原对象引用追加。
/// 每次进入嵌套列表都经过宿主递归边界，失败时不发布部分结果。
/// Only values accepted by [`HostListRuntime::is_list`] are expanded; all other values are
/// appended by their original object reference. Every nested list crosses the host recursion
/// boundary, and partial results are not published on failure.
pub fn flatten_host_list<R>(runtime: &mut R, nested: R::Value) -> Result<R::Value, R::Error>
where
    R: HostListRuntime,
{
    let mut output = runtime.new_list()?;
    runtime.enter_recursion()?;
    let root = match runtime.iterate(&nested) {
        Ok(iterator) => iterator,
        Err(error) => {
            runtime.leave_recursion();
            return Err(error);
        }
    };
    let mut frames = vec![root];
    let result = loop {
        let Some(iterator) = frames.last_mut() else {
            break Ok(());
        };
        let item = match runtime.next(iterator) {
            Ok(item) => item,
            Err(error) => break Err(error),
        };
        match item {
            Some(item) => {
                let is_list = match runtime.is_list(&item) {
                    Ok(is_list) => is_list,
                    Err(error) => break Err(error),
                };
                if !is_list {
                    if let Err(error) = runtime.append(&mut output, &item) {
                        break Err(error);
                    }
                    continue;
                }
                if let Err(error) = runtime.enter_recursion() {
                    break Err(error);
                }
                match runtime.iterate(&item) {
                    Ok(iterator) => frames.push(iterator),
                    Err(error) => {
                        runtime.leave_recursion();
                        break Err(error);
                    }
                }
            }
            None => {
                frames.pop();
                runtime.leave_recursion();
            }
        }
    };
    if result.is_err() {
        for _ in 0..frames.len() {
            runtime.leave_recursion();
        }
    }
    result?;
    Ok(output)
}

/// 横向转置宿主二维序列。
/// Transpose a host two-dimensional sequence.
///
/// 真值判断、外层迭代和每行迭代器创建均遵循宿主顺序。任一行耗尽后，
/// 当前未完成的结果行丢弃，并停止推进其余行，行为等价于非严格 `zip`。
/// Truth evaluation, outer iteration, and row-iterator creation all follow host order. Once any
/// row is exhausted, the unfinished output row is discarded and later rows stop advancing,
/// matching non-strict `zip`.
pub fn transpose_host_matrix<R>(runtime: &mut R, matrix: R::Value) -> Result<R::Value, R::Error>
where
    R: HostListRuntime,
{
    if !runtime.truth(&matrix)? {
        return runtime.new_list();
    }

    let mut matrix_iterator = runtime.iterate(&matrix)?;
    let mut row_iterators = Vec::new();
    while let Some(row) = runtime.next(&mut matrix_iterator)? {
        row_iterators.push(runtime.iterate(&row)?);
    }
    if row_iterators.is_empty() {
        return runtime.new_list();
    }

    let mut output = runtime.new_list()?;
    loop {
        let mut row = runtime.new_list()?;
        for iterator in &mut row_iterators {
            let Some(value) = runtime.next(iterator)? else {
                return Ok(output);
            };
            runtime.append(&mut row, &value)?;
        }
        runtime.append(&mut output, &row)?;
    }
}

/// 按宿主序列协议顺序分块。
/// Chunk a sequence in order through the host sequence protocol.
///
/// 非正大小在读取长度前返回空列表；正大小先读取长度，再创建宿主范围。
/// 每个结果块保留宿主切片返回的原始类型和对象身份。
/// A non-positive size returns an empty list before length is read. A positive size reads length
/// before creating the host range. Every result chunk preserves the host slice's original type
/// and object identities.
pub fn chunk_host_list<R>(
    runtime: &mut R,
    items: R::Value,
    size: R::Value,
) -> Result<R::Value, R::Error>
where
    R: HostListRuntime,
{
    if runtime.chunk_size_non_positive(&size)? {
        return runtime.new_list();
    }

    let length = runtime.sequence_length(&items)?;
    let mut starts = runtime.chunk_starts(length, &size)?;
    let mut output = runtime.new_list()?;
    while let Some(start) = runtime.next_chunk_start(&mut starts)? {
        let chunk = runtime.slice_chunk(&items, start, &size)?;
        runtime.append(&mut output, &chunk)?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Value {
        Leaf(i32),
        List(Vec<Value>),
    }

    #[derive(Default)]
    struct Runtime {
        depth: usize,
        max_depth: usize,
        entered: usize,
    }

    impl HostListRuntime for Runtime {
        type Value = Value;
        type Iterator = std::vec::IntoIter<Value>;
        type ChunkStarts = std::vec::IntoIter<usize>;
        type Error = ();

        fn is_list(&mut self, value: &Self::Value) -> Result<bool, Self::Error> {
            Ok(matches!(value, Value::List(_)))
        }

        fn iterate(&mut self, value: &Self::Value) -> Result<Self::Iterator, Self::Error> {
            match value {
                Value::List(values) => Ok(values.clone().into_iter()),
                Value::Leaf(_) => Err(()),
            }
        }

        fn next(
            &mut self,
            iterator: &mut Self::Iterator,
        ) -> Result<Option<Self::Value>, Self::Error> {
            Ok(iterator.next())
        }

        fn new_list(&mut self) -> Result<Self::Value, Self::Error> {
            Ok(Value::List(Vec::new()))
        }

        fn append(
            &mut self,
            list: &mut Self::Value,
            value: &Self::Value,
        ) -> Result<(), Self::Error> {
            let Value::List(values) = list else {
                return Err(());
            };
            values.push(value.clone());
            Ok(())
        }

        fn truth(&mut self, value: &Self::Value) -> Result<bool, Self::Error> {
            match value {
                Value::List(values) => Ok(!values.is_empty()),
                Value::Leaf(integer) => Ok(*integer != 0),
            }
        }

        fn enter_recursion(&mut self) -> Result<(), Self::Error> {
            if self.depth >= self.max_depth {
                return Err(());
            }
            self.depth += 1;
            self.entered += 1;
            Ok(())
        }

        fn leave_recursion(&mut self) {
            self.depth -= 1;
        }

        fn chunk_size_non_positive(&mut self, size: &Self::Value) -> Result<bool, Self::Error> {
            let Value::Leaf(size) = size else {
                return Err(());
            };
            Ok(*size <= 0)
        }

        fn sequence_length(&mut self, items: &Self::Value) -> Result<usize, Self::Error> {
            match items {
                Value::List(values) => Ok(values.len()),
                Value::Leaf(_) => Err(()),
            }
        }

        fn chunk_starts(
            &mut self,
            length: usize,
            size: &Self::Value,
        ) -> Result<Self::ChunkStarts, Self::Error> {
            let Value::Leaf(size) = size else {
                return Err(());
            };
            let size = usize::try_from(*size).map_err(|_| ())?;
            Ok((0..length).step_by(size).collect::<Vec<_>>().into_iter())
        }

        fn next_chunk_start(
            &mut self,
            starts: &mut Self::ChunkStarts,
        ) -> Result<Option<usize>, Self::Error> {
            Ok(starts.next())
        }

        fn slice_chunk(
            &mut self,
            items: &Self::Value,
            start: usize,
            size: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            let Value::List(values) = items else {
                return Err(());
            };
            let Value::Leaf(size) = size else {
                return Err(());
            };
            let end = start.saturating_add(usize::try_from(*size).map_err(|_| ())?);
            Ok(Value::List(values[start..end.min(values.len())].to_vec()))
        }
    }

    #[test]
    fn flatten_is_depth_first_and_leaves_non_lists_opaque() {
        let mut runtime = Runtime {
            max_depth: 32,
            ..Runtime::default()
        };
        let input = Value::List(vec![
            Value::Leaf(1),
            Value::List(vec![Value::Leaf(2), Value::List(vec![Value::Leaf(3)])]),
            Value::Leaf(4),
        ]);
        let output = flatten_host_list(&mut runtime, input).unwrap();
        assert_eq!(
            output,
            Value::List(vec![
                Value::Leaf(1),
                Value::Leaf(2),
                Value::Leaf(3),
                Value::Leaf(4)
            ])
        );
        assert_eq!(runtime.depth, 0);
        assert_eq!(runtime.entered, 3);
    }

    #[test]
    fn transpose_stops_at_shortest_row() {
        let mut runtime = Runtime {
            max_depth: 32,
            ..Runtime::default()
        };
        let input = Value::List(vec![
            Value::List(vec![Value::Leaf(1), Value::Leaf(2), Value::Leaf(3)]),
            Value::List(vec![Value::Leaf(4), Value::Leaf(5)]),
        ]);
        let output = transpose_host_matrix(&mut runtime, input).unwrap();
        assert_eq!(
            output,
            Value::List(vec![
                Value::List(vec![Value::Leaf(1), Value::Leaf(4)]),
                Value::List(vec![Value::Leaf(2), Value::Leaf(5)]),
            ])
        );
    }

    #[test]
    fn chunk_keeps_host_slices_and_short_last_chunk() {
        let mut runtime = Runtime {
            max_depth: 32,
            ..Runtime::default()
        };
        let input = Value::List(vec![
            Value::Leaf(1),
            Value::Leaf(2),
            Value::Leaf(3),
            Value::Leaf(4),
            Value::Leaf(5),
        ]);
        let output = chunk_host_list(&mut runtime, input, Value::Leaf(2)).unwrap();
        assert_eq!(
            output,
            Value::List(vec![
                Value::List(vec![Value::Leaf(1), Value::Leaf(2)]),
                Value::List(vec![Value::Leaf(3), Value::Leaf(4)]),
                Value::List(vec![Value::Leaf(5)]),
            ])
        );
    }

    #[test]
    fn recursion_failure_unwinds_every_active_boundary() {
        let mut runtime = Runtime {
            max_depth: 2,
            ..Runtime::default()
        };
        let input = Value::List(vec![Value::List(vec![Value::List(vec![Value::Leaf(1)])])]);
        assert_eq!(flatten_host_list(&mut runtime, input), Err(()));
        assert_eq!(runtime.depth, 0);
    }
}
