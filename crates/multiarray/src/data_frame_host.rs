//! 宿主数据帧的控制流边界 / Host data-frame control-flow boundary.
//!
//! Rust 负责列顺序、补空、覆盖、行数和逐行发布；宿主只实现序列、字符串键、
//! 字典、对象身份和异常协议。
//! Rust owns column order, null padding, replacement, row counts, and row publication;
//! the host supplies sequence, string-key, dictionary, identity, and exception protocols.

/// Python 兼容数据帧的宿主协议。
/// Host protocol for a Python-compatible data frame.
pub trait HostDataFrameRuntime {
    type Name;
    type Values;
    type StoredValues;
    type Columns;
    type Iterator;
    type Row;
    type Rows;
    type Value;
    type Error;

    fn clone_name(&mut self, name: &Self::Name) -> Result<Self::Name, Self::Error>;
    fn collect_values(&mut self, values: &Self::Values) -> Result<Self::StoredValues, Self::Error>;
    fn clone_columns(&mut self, columns: &Self::Columns) -> Result<Self::Columns, Self::Error>;
    fn value_count(&mut self, values: &Self::StoredValues) -> Result<usize, Self::Error>;
    fn value_at(
        &mut self,
        values: &Self::StoredValues,
        index: usize,
    ) -> Result<Self::Value, Self::Error>;
    fn null_value(&mut self) -> Result<Self::Value, Self::Error>;
    fn clone_value(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    fn push_null(
        &mut self,
        values: &mut Self::StoredValues,
        count: usize,
    ) -> Result<(), Self::Error>;
    fn new_columns(&mut self) -> Result<Self::Columns, Self::Error>;
    fn column_count(&mut self, columns: &Self::Columns) -> Result<usize, Self::Error>;
    fn find_column(
        &mut self,
        columns: &Self::Columns,
        name: &Self::Name,
    ) -> Result<Option<usize>, Self::Error>;
    fn column_at(
        &mut self,
        columns: &Self::Columns,
        index: usize,
    ) -> Result<(Self::Name, Self::StoredValues), Self::Error>;
    fn replace_column(
        &mut self,
        columns: &mut Self::Columns,
        index: usize,
        values: Self::StoredValues,
    ) -> Result<(), Self::Error>;
    fn insert_column(
        &mut self,
        columns: &mut Self::Columns,
        name: Self::Name,
        values: Self::StoredValues,
    ) -> Result<(), Self::Error>;
    fn begin_columns(&mut self, columns: &Self::Columns) -> Result<Self::Iterator, Self::Error>;
    fn next_column(
        &mut self,
        iterator: &mut Self::Iterator,
    ) -> Result<Option<(Self::Name, Self::StoredValues)>, Self::Error>;
    fn new_row(&mut self) -> Result<Self::Row, Self::Error>;
    fn insert_row_value(
        &mut self,
        row: &mut Self::Row,
        name: Self::Name,
        value: Self::Value,
    ) -> Result<(), Self::Error>;
    fn new_rows(&mut self) -> Result<Self::Rows, Self::Error>;
    fn push_row(&mut self, rows: &mut Self::Rows, row: Self::Row) -> Result<(), Self::Error>;
    fn publish_rows(&mut self, rows: Self::Rows) -> Result<Self::Rows, Self::Error>;
}

/// Rust 持有的宿主数据帧状态。
/// Host data-frame state held by Rust.
pub struct HostDataFrame<Name, Values, Columns> {
    columns: Columns,
    row_count: usize,
    marker: core::marker::PhantomData<(Name, Values)>,
}

impl<Name, Values, Columns> HostDataFrame<Name, Values, Columns> {
    /// 创建空数据帧；所有可变业务状态由 Rust 持有。
    /// Create an empty data frame; Rust owns all mutable business state.
    pub fn new<R>(runtime: &mut R) -> Result<Self, R::Error>
    where
        R: HostDataFrameRuntime<Name = Name, StoredValues = Values, Columns = Columns>,
    {
        Ok(Self {
            columns: runtime.new_columns()?,
            row_count: 0,
            marker: core::marker::PhantomData,
        })
    }

    /// 读取数据帧行数。
    /// Read the data-frame row count.
    pub fn row_count(&self) -> usize {
        self.row_count
    }

    /// 读取 Rust 持有的列存储，供 GC 和快照复制使用。
    /// Read Rust-owned column storage for GC traversal and snapshot cloning.
    pub fn stored_columns(&self) -> &Columns {
        &self.columns
    }

    /// 复制一个独立的宿主状态快照。
    /// Clone an independent host-state snapshot.
    pub fn snapshot<R>(&self, runtime: &mut R) -> Result<Self, R::Error>
    where
        R: HostDataFrameRuntime<Name = Name, StoredValues = Values, Columns = Columns>,
    {
        Ok(Self {
            columns: runtime.clone_columns(&self.columns)?,
            row_count: self.row_count,
            marker: core::marker::PhantomData,
        })
    }

    /// 添加或替换一列，保持 Python 基线的补空与列位置语义。
    /// Add or replace a column while preserving baseline null padding and column position.
    pub fn add_column<R>(
        &mut self,
        runtime: &mut R,
        name: R::Name,
        values: &R::Values,
    ) -> Result<(), R::Error>
    where
        R: HostDataFrameRuntime<Name = Name, StoredValues = Values, Columns = Columns>,
    {
        let mut values = runtime.collect_values(values)?;
        let incoming_rows = runtime.value_count(&values)?;
        if self.row_count > 0 && incoming_rows < self.row_count {
            runtime.push_null(&mut values, self.row_count - incoming_rows)?;
        } else if self.row_count == 0 && incoming_rows > 0 {
            let count = runtime.column_count(&self.columns)?;
            for index in 0..count {
                let (_, mut column) = runtime.column_at(&self.columns, index)?;
                let length = runtime.value_count(&column)?;
                if length < incoming_rows {
                    runtime.push_null(&mut column, incoming_rows - length)?;
                }
                runtime.replace_column(&mut self.columns, index, column)?;
            }
            self.row_count = incoming_rows;
        }

        match runtime.find_column(&self.columns, &name)? {
            Some(index) => runtime.replace_column(&mut self.columns, index, values),
            None => runtime.insert_column(&mut self.columns, name, values),
        }
    }

    /// 读取列顺序快照。
    /// Read a column-order snapshot.
    pub fn columns<R>(&self, runtime: &mut R) -> Result<Vec<R::Name>, R::Error>
    where
        R: HostDataFrameRuntime<Name = Name, StoredValues = Values, Columns = Columns>,
    {
        let count = runtime.column_count(&self.columns)?;
        let mut names = Vec::new();
        for index in 0..count {
            let (name, _) = runtime.column_at(&self.columns, index)?;
            names.push(name);
        }
        Ok(names)
    }

    /// 按列名和行索引读取单元格；缺失列、负行和越界均由 Rust 决定为 None。
    /// Read a cell by name and row; Rust maps missing columns, negative rows, and out-of-range rows to None.
    pub fn get<R>(
        &self,
        runtime: &mut R,
        name: &R::Name,
        row: isize,
    ) -> Result<Option<R::Value>, R::Error>
    where
        R: HostDataFrameRuntime<Name = Name, StoredValues = Values, Columns = Columns>,
    {
        let Some(index) = runtime.find_column(&self.columns, name)? else {
            return Ok(None);
        };
        let (_, column) = runtime.column_at(&self.columns, index)?;
        if row < 0 {
            return Ok(None);
        }
        let row = row as usize;
        if row >= runtime.value_count(&column)? {
            return Ok(None);
        }
        runtime.value_at(&column, row).map(Some)
    }

    /// 按行序和列序构造字典行，并交给宿主一次性发布。
    /// Construct dictionary rows in row/column order and publish them once through the host.
    pub fn to_list<R>(&self, runtime: &mut R) -> Result<R::Rows, R::Error>
    where
        R: HostDataFrameRuntime<Name = Name, StoredValues = Values, Columns = Columns>,
    {
        let mut columns = Vec::new();
        let mut iterator = runtime.begin_columns(&self.columns)?;
        while let Some(column) = runtime.next_column(&mut iterator)? {
            columns.push(column);
        }

        let mut rows = runtime.new_rows()?;
        let null = runtime.null_value()?;
        for row_index in 0..self.row_count {
            let mut row = runtime.new_row()?;
            for (name, values) in &columns {
                let value = if row_index < runtime.value_count(values)? {
                    runtime.value_at(values, row_index)?
                } else {
                    runtime.clone_value(&null)?
                };
                let name = runtime.clone_name(name)?;
                runtime.insert_row_value(&mut row, name, value)?;
            }
            runtime.push_row(&mut rows, row)?;
        }
        runtime.publish_rows(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Value {
        Present(i32),
        Null,
    }

    #[derive(Default)]
    struct Runtime;

    impl HostDataFrameRuntime for Runtime {
        type Name = String;
        type Values = Vec<Value>;
        type StoredValues = Vec<Value>;
        type Columns = Vec<(String, Vec<Value>)>;
        type Iterator = std::vec::IntoIter<(String, Vec<Value>)>;
        type Row = Vec<(String, Value)>;
        type Rows = Vec<Vec<(String, Value)>>;
        type Value = Value;
        type Error = ();

        fn clone_name(&mut self, name: &Self::Name) -> Result<Self::Name, Self::Error> {
            Ok(name.clone())
        }

        fn collect_values(
            &mut self,
            values: &Self::Values,
        ) -> Result<Self::StoredValues, Self::Error> {
            Ok(values.clone())
        }

        fn clone_columns(&mut self, columns: &Self::Columns) -> Result<Self::Columns, Self::Error> {
            Ok(columns.clone())
        }

        fn value_count(&mut self, values: &Self::StoredValues) -> Result<usize, Self::Error> {
            Ok(values.len())
        }

        fn value_at(
            &mut self,
            values: &Self::StoredValues,
            index: usize,
        ) -> Result<Self::Value, Self::Error> {
            values.get(index).cloned().ok_or(())
        }

        fn null_value(&mut self) -> Result<Self::Value, Self::Error> {
            Ok(Value::Null)
        }

        fn clone_value(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error> {
            Ok(value.clone())
        }

        fn push_null(
            &mut self,
            values: &mut Self::StoredValues,
            count: usize,
        ) -> Result<(), Self::Error> {
            values.extend(std::iter::repeat_n(Value::Null, count));
            Ok(())
        }

        fn new_columns(&mut self) -> Result<Self::Columns, Self::Error> {
            Ok(Vec::new())
        }

        fn column_count(&mut self, columns: &Self::Columns) -> Result<usize, Self::Error> {
            Ok(columns.len())
        }

        fn find_column(
            &mut self,
            columns: &Self::Columns,
            name: &Self::Name,
        ) -> Result<Option<usize>, Self::Error> {
            Ok(columns.iter().position(|(candidate, _)| candidate == name))
        }

        fn column_at(
            &mut self,
            columns: &Self::Columns,
            index: usize,
        ) -> Result<(Self::Name, Self::StoredValues), Self::Error> {
            columns.get(index).cloned().ok_or(())
        }

        fn replace_column(
            &mut self,
            columns: &mut Self::Columns,
            index: usize,
            values: Self::StoredValues,
        ) -> Result<(), Self::Error> {
            columns.get_mut(index).ok_or(())?.1 = values;
            Ok(())
        }

        fn insert_column(
            &mut self,
            columns: &mut Self::Columns,
            name: Self::Name,
            values: Self::StoredValues,
        ) -> Result<(), Self::Error> {
            columns.push((name, values));
            Ok(())
        }

        fn begin_columns(
            &mut self,
            columns: &Self::Columns,
        ) -> Result<Self::Iterator, Self::Error> {
            Ok(columns.clone().into_iter())
        }

        fn next_column(
            &mut self,
            iterator: &mut Self::Iterator,
        ) -> Result<Option<(Self::Name, Self::StoredValues)>, Self::Error> {
            Ok(iterator.next())
        }

        fn new_row(&mut self) -> Result<Self::Row, Self::Error> {
            Ok(Vec::new())
        }

        fn insert_row_value(
            &mut self,
            row: &mut Self::Row,
            name: Self::Name,
            value: Self::Value,
        ) -> Result<(), Self::Error> {
            row.push((name, value));
            Ok(())
        }

        fn new_rows(&mut self) -> Result<Self::Rows, Self::Error> {
            Ok(Vec::new())
        }

        fn push_row(&mut self, rows: &mut Self::Rows, row: Self::Row) -> Result<(), Self::Error> {
            rows.push(row);
            Ok(())
        }

        fn publish_rows(&mut self, rows: Self::Rows) -> Result<Self::Rows, Self::Error> {
            Ok(rows)
        }
    }

    #[test]
    fn column_order_padding_replacement_and_rows_match_python_contract() {
        let mut runtime = Runtime;
        let mut frame: HostDataFrame<String, Vec<Value>, Vec<(String, Vec<Value>)>> =
            HostDataFrame::new(&mut runtime).expect("create");
        frame
            .add_column(
                &mut runtime,
                "a".into(),
                &vec![Value::Present(1), Value::Present(2)],
            )
            .expect("add a");
        frame
            .add_column(&mut runtime, "b".into(), &vec![Value::Present(3)])
            .expect("add b");
        assert_eq!(frame.row_count(), 2);
        assert_eq!(
            frame.get(&mut runtime, &"b".into(), 1),
            Ok(Some(Value::Null))
        );
        assert_eq!(frame.get(&mut runtime, &"b".into(), -1), Ok(None));

        frame
            .add_column(&mut runtime, "a".into(), &vec![Value::Present(4)])
            .expect("replace a");
        assert_eq!(
            frame.columns(&mut runtime),
            Ok(vec!["a".to_string(), "b".to_string()])
        );
        assert_eq!(
            frame.to_list(&mut runtime),
            Ok(vec![
                vec![
                    ("a".to_string(), Value::Present(4)),
                    ("b".to_string(), Value::Present(3)),
                ],
                vec![
                    ("a".to_string(), Value::Null),
                    ("b".to_string(), Value::Null),
                ],
            ])
        );
    }
}
