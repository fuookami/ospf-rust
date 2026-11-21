//! 字典映射和多维数组分组的宿主协议。 / Host protocols for map conversion and grouping.

/// 将宿主字典映射为矩阵时需要保留的对象协议。
/// Host object protocols required while mapping a host dictionary to a matrix.
pub trait HostMapMatrixRuntime {
    /// 源映射。 / Source mapping.
    type Mapping;

    /// 行键序列。 / Row-key sequence.
    type Sequence;

    /// 宿主构建的键索引。 / Host-built key index.
    type Index;

    /// 二维矩阵。 / Two-dimensional matrix.
    type Matrix;

    /// 映射键。 / Mapping key.
    type Key;

    /// 映射值。 / Mapping value.
    type Value;

    /// 映射条目迭代器。 / Mapping-entry iterator.
    type EntryIterator;

    /// 已发布矩阵。 / Published matrix.
    type Output;

    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 创建映射条目迭代器。 / Create the mapping-entry iterator.
    fn begin_entries(
        &mut self,
        mapping: &Self::Mapping,
    ) -> Result<Self::EntryIterator, Self::Error>;

    /// 读取下一个映射条目。 / Read the next mapping entry.
    fn next_entry(
        &mut self,
        iterator: &mut Self::EntryIterator,
    ) -> Result<Option<(Self::Key, Self::Value)>, Self::Error>;

    /// 按宿主协议读取序列长度。 / Read a sequence length through the host protocol.
    fn sequence_len(&mut self, sequence: &Self::Sequence) -> Result<usize, Self::Error>;

    /// 按宿主键协议构建带最后位置优先语义的索引。
    /// Build an index with last-position-wins semantics through host key protocols.
    fn build_index(&mut self, sequence: &Self::Sequence) -> Result<Self::Index, Self::Error>;

    /// 判断键是否是可解包的二元元组。 / Whether a key is an unpackable two-item tuple.
    fn is_pair_key(&mut self, key: &Self::Key) -> Result<bool, Self::Error>;

    /// 读取二元键的行键。 / Read the row key of a pair key.
    fn pair_row(&mut self, key: &Self::Key) -> Result<Self::Key, Self::Error>;

    /// 读取二元键的列键。 / Read the column key of a pair key.
    fn pair_column(&mut self, key: &Self::Key) -> Result<Self::Key, Self::Error>;

    /// 查询索引位置。 / Look up an index position.
    fn index_of(
        &mut self,
        index: &Self::Index,
        key: &Self::Key,
    ) -> Result<Option<usize>, Self::Error>;

    /// 分配以宿主默认值填充的矩阵。 / Allocate a matrix filled with a host default value.
    fn allocate_matrix(
        &mut self,
        rows: usize,
        cols: usize,
        default: &Self::Value,
    ) -> Result<Self::Matrix, Self::Error>;

    /// 按宿主赋值协议写入单元。 / Write a cell through the host assignment protocol.
    fn set_cell(
        &mut self,
        matrix: &mut Self::Matrix,
        row: usize,
        column: usize,
        value: Self::Value,
    ) -> Result<(), Self::Error>;

    /// 发布完整矩阵。 / Publish the complete matrix.
    fn publish_matrix(&mut self, matrix: Self::Matrix) -> Result<Self::Output, Self::Error>;
}

/// 按映射条目顺序将二元键写入矩阵。 / Write pair keys to a matrix in mapping-entry order.
pub fn map_host_to_matrix<H>(
    host: &mut H,
    mapping: &H::Mapping,
    rows: &H::Sequence,
    cols: &H::Sequence,
    default: &H::Value,
) -> Result<H::Output, H::Error>
where
    H: HostMapMatrixRuntime,
{
    let row_count = host.sequence_len(rows)?;
    let col_count = host.sequence_len(cols)?;
    let mut matrix = host.allocate_matrix(row_count, col_count, default)?;
    let row_index = host.build_index(rows)?;
    let col_index = host.build_index(cols)?;
    let mut entries = host.begin_entries(mapping)?;

    while let Some((key, value)) = host.next_entry(&mut entries)? {
        if !host.is_pair_key(&key)? {
            continue;
        }
        let row_key = host.pair_row(&key)?;
        let Some(row) = host.index_of(&row_index, &row_key)? else {
            continue;
        };
        let column_key = host.pair_column(&key)?;
        let Some(column) = host.index_of(&col_index, &column_key)? else {
            continue;
        };
        host.set_cell(&mut matrix, row, column, value)?;
    }

    host.publish_matrix(matrix)
}

/// 将宿主可迭代对象按回调结果分组时需要保留的对象协议。
/// Host object protocols required while grouping an iterable by a callback result.
pub trait HostGroupArrayRuntime {
    /// 源可迭代对象。 / Source iterable.
    type Items;

    /// 源条目迭代器。 / Source-item iterator.
    type ItemIterator;

    /// 源条目。 / Source item.
    type Item;

    /// 分组键。 / Group key.
    type Key;

    /// 分组回调。 / Grouping callback.
    type KeyFunction;

    /// 插入有序的可变分组。 / Mutable insertion-ordered grouping.
    type Grouping;

    /// 分组迭代器。 / Grouping iterator.
    type GroupIterator;

    /// 一组源条目。 / Values in one group.
    type Values;

    /// 由一组源条目发布的数组。 / Array published from one value group.
    type Array;

    /// 结果映射。 / Result mapping.
    type Output;

    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 为源可迭代对象创建迭代器。 / Create an iterator for the source iterable.
    fn begin_items(&mut self, items: &Self::Items) -> Result<Self::ItemIterator, Self::Error>;

    /// 读取下一个源条目。 / Read the next source item.
    fn next_item(
        &mut self,
        iterator: &mut Self::ItemIterator,
    ) -> Result<Option<Self::Item>, Self::Error>;

    /// 对每个源条目恰好调用一次分组回调。 / Call the grouping callback exactly once per item.
    fn group_key(
        &mut self,
        callback: &Self::KeyFunction,
        item: &Self::Item,
    ) -> Result<Self::Key, Self::Error>;

    /// 创建空的有序分组容器。 / Create an empty insertion-ordered grouping.
    fn new_grouping(&mut self) -> Result<Self::Grouping, Self::Error>;

    /// 判断分组键是否存在。 / Whether a group key exists.
    fn group_contains(
        &mut self,
        grouping: &Self::Grouping,
        key: &Self::Key,
    ) -> Result<bool, Self::Error>;

    /// 插入一个空分组。 / Insert an empty group.
    fn insert_empty_group(
        &mut self,
        grouping: &mut Self::Grouping,
        key: &Self::Key,
    ) -> Result<(), Self::Error>;

    /// 将源条目追加到已有分组。 / Append a source item to an existing group.
    fn append_group(
        &mut self,
        grouping: &mut Self::Grouping,
        key: &Self::Key,
        item: Self::Item,
    ) -> Result<(), Self::Error>;

    /// 按插入顺序迭代分组。 / Iterate groups in insertion order.
    fn begin_groups(
        &mut self,
        grouping: &Self::Grouping,
    ) -> Result<Self::GroupIterator, Self::Error>;

    /// 读取下一个分组。 / Read the next group.
    fn next_group(
        &mut self,
        iterator: &mut Self::GroupIterator,
    ) -> Result<Option<(Self::Key, Self::Values)>, Self::Error>;

    /// 将一组值转换为宿主数组。 / Convert a value group to a host array.
    fn values_to_array(&mut self, values: &Self::Values) -> Result<Self::Array, Self::Error>;

    /// 创建空结果映射。 / Create an empty result mapping.
    fn new_output(&mut self) -> Result<Self::Output, Self::Error>;

    /// 按分组顺序写入结果数组。 / Write a result array in grouping order.
    fn insert_output(
        &mut self,
        output: &mut Self::Output,
        key: Self::Key,
        values: Self::Array,
    ) -> Result<(), Self::Error>;

    /// 发布完整结果映射。 / Publish the complete result mapping.
    fn publish_output(&mut self, output: Self::Output) -> Result<Self::Output, Self::Error>;
}

/// 按首次出现顺序分组并在全部转换成功后发布结果。
/// Group in first-seen order and publish only after every conversion succeeds.
pub fn group_host_to_array<H>(
    host: &mut H,
    items: &H::Items,
    key_function: &H::KeyFunction,
) -> Result<H::Output, H::Error>
where
    H: HostGroupArrayRuntime,
{
    let mut source = host.begin_items(items)?;
    let mut grouping = host.new_grouping()?;

    while let Some(item) = host.next_item(&mut source)? {
        let key = host.group_key(key_function, &item)?;
        if !host.group_contains(&grouping, &key)? {
            host.insert_empty_group(&mut grouping, &key)?;
        }
        host.append_group(&mut grouping, &key, item)?;
    }

    let mut groups = host.begin_groups(&grouping)?;
    let mut output = host.new_output()?;
    while let Some((key, values)) = host.next_group(&mut groups)? {
        let array = host.values_to_array(&values)?;
        host.insert_output(&mut output, key, array)?;
    }
    host.publish_output(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Key {
        Pair(i32, i32),
        Invalid,
    }

    struct MapHost {
        entries: Vec<(Key, i32)>,
        rows: Vec<i32>,
        cols: Vec<i32>,
        events: Vec<String>,
        published: bool,
    }

    impl HostMapMatrixRuntime for MapHost {
        type Mapping = ();
        type Sequence = ();
        type Index = Vec<(i32, usize)>;
        type Matrix = Vec<i32>;
        type Key = Key;
        type Value = i32;
        type EntryIterator = usize;
        type Output = Vec<i32>;
        type Error = String;

        fn begin_entries(&mut self, _: &()) -> Result<usize, Self::Error> {
            self.events.push("entries".to_string());
            Ok(0)
        }

        fn next_entry(&mut self, iterator: &mut usize) -> Result<Option<(Key, i32)>, Self::Error> {
            self.events.push("next".to_string());
            let value = self.entries.get(*iterator).cloned();
            *iterator += usize::from(value.is_some());
            Ok(value)
        }

        fn sequence_len(&mut self, sequence: &()) -> Result<usize, Self::Error> {
            let length = if self.events.iter().any(|event| event == "rows-length") {
                self.cols.len()
            } else {
                self.rows.len()
            };
            self.events.push(if length == self.rows.len() {
                "rows-length".to_string()
            } else {
                "cols-length".to_string()
            });
            Ok(length)
        }

        fn build_index(&mut self, _: &()) -> Result<Self::Index, Self::Error> {
            let values = if self.events.iter().any(|event| event == "row-index") {
                self.cols.clone()
            } else {
                self.rows.clone()
            };
            let label = if values.len() == self.rows.len() && self.rows != self.cols {
                "row-index"
            } else if !self.events.iter().any(|event| event == "row-index") {
                "row-index"
            } else {
                "col-index"
            };
            self.events.push(label.to_string());
            let mut index = Vec::new();
            for (position, key) in values.into_iter().enumerate() {
                if let Some((_, current)) = index.iter_mut().find(|(value, _)| *value == key) {
                    *current = position;
                } else {
                    index.push((key, position));
                }
            }
            Ok(index)
        }

        fn is_pair_key(&mut self, key: &Key) -> Result<bool, Self::Error> {
            self.events
                .push(format!("pair-check:{key:?}").to_ascii_lowercase());
            Ok(matches!(key, Key::Pair(_, _)))
        }

        fn pair_row(&mut self, key: &Key) -> Result<Key, Self::Error> {
            self.events.push("pair-row".to_string());
            match key {
                Key::Pair(row, _) => Ok(Key::Pair(*row, i32::MIN)),
                Key::Invalid => Err("invalid pair".to_string()),
            }
        }

        fn pair_column(&mut self, key: &Key) -> Result<Key, Self::Error> {
            self.events.push("pair-column".to_string());
            match key {
                Key::Pair(_, column) => Ok(Key::Pair(*column, i32::MIN)),
                Key::Invalid => Err("invalid pair".to_string()),
            }
        }

        fn index_of(
            &mut self,
            index: &Self::Index,
            key: &Key,
        ) -> Result<Option<usize>, Self::Error> {
            let Key::Pair(value, _) = key else {
                return Ok(None);
            };
            self.events.push(format!("lookup:{value}"));
            Ok(index
                .iter()
                .find(|(candidate, _)| candidate == value)
                .map(|(_, position)| *position))
        }

        fn allocate_matrix(
            &mut self,
            rows: usize,
            cols: usize,
            default: &i32,
        ) -> Result<Self::Matrix, Self::Error> {
            self.events.push(format!("allocate:{rows}x{cols}"));
            Ok(vec![*default; rows * cols])
        }

        fn set_cell(
            &mut self,
            matrix: &mut Self::Matrix,
            row: usize,
            column: usize,
            value: i32,
        ) -> Result<(), Self::Error> {
            self.events.push(format!("set:{row}:{column}:{value}"));
            matrix[row * self.cols.len() + column] = value;
            Ok(())
        }

        fn publish_matrix(&mut self, matrix: Self::Matrix) -> Result<Self::Output, Self::Error> {
            self.events.push("publish".to_string());
            self.published = true;
            Ok(matrix)
        }
    }

    fn map_host(entries: Vec<(Key, i32)>) -> MapHost {
        MapHost {
            entries,
            rows: vec![1, 2, 1],
            cols: vec![10],
            events: Vec::new(),
            published: false,
        }
    }

    #[test]
    fn map_order_ignores_invalid_keys_and_uses_last_duplicate_position() {
        let mut host = map_host(vec![
            (Key::Pair(1, 10), 3),
            (Key::Invalid, 9),
            (Key::Pair(2, 10), 4),
        ]);

        let result = map_host_to_matrix(&mut host, &(), &(), &(), &0);
        assert_eq!(result, Ok(vec![0, 4, 3]), "events={:?}", host.events);
        assert!(host.published);
        assert_eq!(
            host.events,
            [
                "rows-length",
                "cols-length",
                "allocate:3x1",
                "row-index",
                "col-index",
                "entries",
                "next",
                "pair-check:pair(1, 10)",
                "pair-row",
                "lookup:1",
                "pair-column",
                "lookup:10",
                "set:2:0:3",
                "next",
                "pair-check:invalid",
                "next",
                "pair-check:pair(2, 10)",
                "pair-row",
                "lookup:2",
                "pair-column",
                "lookup:10",
                "set:1:0:4",
                "next",
                "publish",
            ]
        );
    }

    struct GroupHost {
        items: Vec<i32>,
        events: Vec<String>,
        fail_conversion: bool,
        published: bool,
    }

    impl HostGroupArrayRuntime for GroupHost {
        type Items = ();
        type ItemIterator = usize;
        type Item = i32;
        type Key = i32;
        type KeyFunction = ();
        type Grouping = Vec<(i32, Vec<i32>)>;
        type GroupIterator = std::vec::IntoIter<(i32, Vec<i32>)>;
        type Values = Vec<i32>;
        type Array = Vec<i32>;
        type Output = Vec<(i32, Vec<i32>)>;
        type Error = String;

        fn begin_items(&mut self, _: &()) -> Result<usize, Self::Error> {
            self.events.push("items".to_string());
            Ok(0)
        }

        fn next_item(&mut self, iterator: &mut usize) -> Result<Option<i32>, Self::Error> {
            let value = self.items.get(*iterator).copied();
            *iterator += usize::from(value.is_some());
            Ok(value)
        }

        fn group_key(&mut self, _: &(), item: &i32) -> Result<i32, Self::Error> {
            self.events.push(format!("key:{item}"));
            Ok(item % 2)
        }

        fn new_grouping(&mut self) -> Result<Self::Grouping, Self::Error> {
            self.events.push("new-grouping".to_string());
            Ok(Vec::new())
        }

        fn group_contains(
            &mut self,
            grouping: &Self::Grouping,
            key: &i32,
        ) -> Result<bool, Self::Error> {
            self.events.push(format!("contains:{key}"));
            Ok(grouping.iter().any(|(candidate, _)| candidate == key))
        }

        fn insert_empty_group(
            &mut self,
            grouping: &mut Self::Grouping,
            key: &i32,
        ) -> Result<(), Self::Error> {
            self.events.push(format!("insert:{key}"));
            grouping.push((*key, Vec::new()));
            Ok(())
        }

        fn append_group(
            &mut self,
            grouping: &mut Self::Grouping,
            key: &i32,
            item: i32,
        ) -> Result<(), Self::Error> {
            self.events.push(format!("append:{key}:{item}"));
            let (_, values) = grouping
                .iter_mut()
                .find(|(candidate, _)| candidate == key)
                .ok_or_else(|| "missing group".to_string())?;
            values.push(item);
            Ok(())
        }

        fn begin_groups(
            &mut self,
            grouping: &Self::Grouping,
        ) -> Result<Self::GroupIterator, Self::Error> {
            self.events.push("groups".to_string());
            Ok(grouping.clone().into_iter())
        }

        fn next_group(
            &mut self,
            iterator: &mut Self::GroupIterator,
        ) -> Result<Option<(i32, Vec<i32>)>, Self::Error> {
            Ok(iterator.next())
        }

        fn values_to_array(&mut self, values: &Vec<i32>) -> Result<Vec<i32>, Self::Error> {
            if self.fail_conversion {
                Err("conversion failed".to_string())
            } else {
                Ok(values.clone())
            }
        }

        fn new_output(&mut self) -> Result<Self::Output, Self::Error> {
            Ok(Vec::new())
        }

        fn insert_output(
            &mut self,
            output: &mut Self::Output,
            key: i32,
            values: Vec<i32>,
        ) -> Result<(), Self::Error> {
            output.push((key, values));
            Ok(())
        }

        fn publish_output(&mut self, output: Self::Output) -> Result<Self::Output, Self::Error> {
            self.published = true;
            Ok(output)
        }
    }

    #[test]
    fn grouping_preserves_first_seen_order_and_callback_protocol() {
        let mut host = GroupHost {
            items: vec![1, 2, 3],
            events: Vec::new(),
            fail_conversion: false,
            published: false,
        };
        assert_eq!(
            group_host_to_array(&mut host, &(), &()),
            Ok(vec![(1, vec![1, 3]), (0, vec![2])])
        );
        assert!(host.published);
        assert_eq!(
            host.events,
            [
                "items",
                "new-grouping",
                "key:1",
                "contains:1",
                "insert:1",
                "append:1:1",
                "key:2",
                "contains:0",
                "insert:0",
                "append:0:2",
                "key:3",
                "contains:1",
                "append:1:3",
                "groups",
            ]
        );
    }
}
