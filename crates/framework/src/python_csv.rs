//! Python CSV 工具的宿主无关控制流。
//! Host-independent control flow for Python CSV utilities.
//!
//! 本模块唯一决定空输入、字段发现、记录遍历、行类型分支、字段转换回退和结果完成。
//! PyO3 适配层只提供 `io.StringIO`、`csv` 对象、映射/序列协议和用户回调。
//! This module alone decides empty-input handling, field discovery, record traversal,
//! row branching, conversion fallback, and result completion. The PyO3 adapter only
//! supplies `io.StringIO`, `csv` objects, mapping/sequence protocols, and user callbacks.

/// CSV 字段转换结果 / CSV field-conversion result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CsvConversion {
    /// 转换函数成功并已写入记录 / The converter succeeded and wrote the record field.
    Converted,
    /// 转换抛出 ValueError 或 TypeError，应保留原值 /
    /// The converter raised ValueError or TypeError, so the original value must be retained.
    Fallback,
}

/// CSV 序列化完成状态 / CSV serialization completion state.
#[derive(Debug, Eq, PartialEq)]
pub enum CsvSerializeOutcome<T> {
    /// 空输入或不支持的记录类型 / Empty input or unsupported record type.
    Empty,
    /// 已完成 CSV 文本 / Completed CSV text.
    Written(T),
}

/// CSV 反序列化完成状态 / CSV deserialization completion state.
#[derive(Debug, Eq, PartialEq)]
pub enum CsvDeserializeOutcome<T> {
    /// 空白文本直接返回空列表 / Blank text returned an empty list.
    Empty,
    /// 已完成记录列表 / Completed record list.
    Read(T),
}

/// 序列化所需的宿主状态机协议。
/// Host state-machine protocol required by serialization.
pub trait PythonCsvSerializeRuntime {
    type Error;
    type Output;

    fn records_truthy(&mut self) -> Result<bool, Self::Error>;
    fn has_explicit_fields(&mut self) -> Result<bool, Self::Error>;
    fn select_first_record(&mut self) -> Result<(), Self::Error>;
    fn first_has_dataclass_fields(&mut self) -> Result<bool, Self::Error>;
    fn use_first_dataclass_fields(&mut self) -> Result<(), Self::Error>;
    fn first_is_dict(&mut self) -> Result<bool, Self::Error>;
    fn use_first_dict_fields(&mut self) -> Result<(), Self::Error>;
    fn start_writer(&mut self) -> Result<(), Self::Error>;
    fn write_fields(&mut self) -> Result<(), Self::Error>;
    fn next_record(&mut self) -> Result<bool, Self::Error>;
    fn record_has_dataclass_fields(&mut self) -> Result<bool, Self::Error>;
    fn record_is_dict(&mut self) -> Result<bool, Self::Error>;
    fn write_dataclass_row(&mut self) -> Result<(), Self::Error>;
    fn write_dict_row(&mut self) -> Result<(), Self::Error>;
    fn write_empty_row(&mut self) -> Result<(), Self::Error>;
    fn finish_writer(&mut self) -> Result<Self::Output, Self::Error>;
}

/// 反序列化所需的宿主状态机协议。
/// Host state-machine protocol required by deserialization.
pub trait PythonCsvDeserializeRuntime {
    type Error;
    type Output;

    fn text_is_blank(&mut self) -> Result<bool, Self::Error>;
    fn start_reader(&mut self) -> Result<(), Self::Error>;
    fn next_row(&mut self) -> Result<bool, Self::Error>;
    fn start_record(&mut self) -> Result<(), Self::Error>;
    fn next_item(&mut self) -> Result<bool, Self::Error>;
    fn field_types_truthy(&mut self) -> Result<bool, Self::Error>;
    fn item_key_in_field_types(&mut self) -> Result<bool, Self::Error>;
    fn convert_item(&mut self) -> Result<CsvConversion, Self::Error>;
    fn store_original(&mut self) -> Result<(), Self::Error>;
    fn finish_record(&mut self) -> Result<(), Self::Error>;
    fn finish_reader(&mut self) -> Result<Self::Output, Self::Error>;
}

/// 执行 CSV 序列化的字段发现、记录遍历和行类型分支。
/// Execute CSV serialization field discovery, record traversal, and row branching.
pub fn serialize_csv<R>(runtime: &mut R) -> Result<CsvSerializeOutcome<R::Output>, R::Error>
where
    R: PythonCsvSerializeRuntime,
{
    if !runtime.records_truthy()? {
        return Ok(CsvSerializeOutcome::Empty);
    }

    if !runtime.has_explicit_fields()? {
        runtime.select_first_record()?;
        if runtime.first_has_dataclass_fields()? {
            runtime.use_first_dataclass_fields()?;
        } else if runtime.first_is_dict()? {
            runtime.use_first_dict_fields()?;
        } else {
            return Ok(CsvSerializeOutcome::Empty);
        }
    }

    runtime.start_writer()?;
    runtime.write_fields()?;
    while runtime.next_record()? {
        if runtime.record_has_dataclass_fields()? {
            runtime.write_dataclass_row()?;
        } else if runtime.record_is_dict()? {
            runtime.write_dict_row()?;
        } else {
            runtime.write_empty_row()?;
        }
    }
    Ok(CsvSerializeOutcome::Written(runtime.finish_writer()?))
}

/// 执行 CSV 反序列化的逐行、逐字段和转换回退分支。
/// Execute CSV deserialization row, field, and conversion-fallback branches.
pub fn deserialize_csv<R>(runtime: &mut R) -> Result<CsvDeserializeOutcome<R::Output>, R::Error>
where
    R: PythonCsvDeserializeRuntime,
{
    if runtime.text_is_blank()? {
        return Ok(CsvDeserializeOutcome::Empty);
    }

    runtime.start_reader()?;
    while runtime.next_row()? {
        runtime.start_record()?;
        while runtime.next_item()? {
            if runtime.field_types_truthy()? && runtime.item_key_in_field_types()? {
                if runtime.convert_item()? == CsvConversion::Fallback {
                    runtime.store_original()?;
                }
            } else {
                runtime.store_original()?;
            }
        }
        runtime.finish_record()?;
    }
    Ok(CsvDeserializeOutcome::Read(runtime.finish_reader()?))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{
        CsvConversion, CsvDeserializeOutcome, CsvSerializeOutcome, deserialize_csv, serialize_csv,
    };

    #[derive(Default)]
    struct SerializeRuntime {
        log: Vec<&'static str>,
        records: VecDeque<bool>,
        dataclass_records: VecDeque<bool>,
        dict_records: VecDeque<bool>,
    }

    impl super::PythonCsvSerializeRuntime for SerializeRuntime {
        type Error = ();
        type Output = Vec<&'static str>;

        fn records_truthy(&mut self) -> Result<bool, Self::Error> {
            self.log.push("records_truthy");
            Ok(!self.records.is_empty())
        }

        fn has_explicit_fields(&mut self) -> Result<bool, Self::Error> {
            self.log.push("explicit_fields");
            Ok(false)
        }

        fn select_first_record(&mut self) -> Result<(), Self::Error> {
            self.log.push("select_first");
            Ok(())
        }

        fn first_has_dataclass_fields(&mut self) -> Result<bool, Self::Error> {
            self.log.push("first_dataclass");
            Ok(true)
        }

        fn use_first_dataclass_fields(&mut self) -> Result<(), Self::Error> {
            self.log.push("dataclass_fields");
            Ok(())
        }

        fn first_is_dict(&mut self) -> Result<bool, Self::Error> {
            self.log.push("first_dict");
            Ok(false)
        }

        fn use_first_dict_fields(&mut self) -> Result<(), Self::Error> {
            self.log.push("dict_fields");
            Ok(())
        }

        fn start_writer(&mut self) -> Result<(), Self::Error> {
            self.log.push("start_writer");
            Ok(())
        }

        fn write_fields(&mut self) -> Result<(), Self::Error> {
            self.log.push("write_fields");
            Ok(())
        }

        fn next_record(&mut self) -> Result<bool, Self::Error> {
            self.log.push("next_record");
            Ok(self.records.pop_front().unwrap_or(false))
        }

        fn record_has_dataclass_fields(&mut self) -> Result<bool, Self::Error> {
            self.log.push("record_dataclass");
            Ok(self.dataclass_records.pop_front().unwrap_or(false))
        }

        fn record_is_dict(&mut self) -> Result<bool, Self::Error> {
            self.log.push("record_dict");
            Ok(self.dict_records.pop_front().unwrap_or(false))
        }

        fn write_dataclass_row(&mut self) -> Result<(), Self::Error> {
            self.log.push("dataclass_row");
            Ok(())
        }

        fn write_dict_row(&mut self) -> Result<(), Self::Error> {
            self.log.push("dict_row");
            Ok(())
        }

        fn write_empty_row(&mut self) -> Result<(), Self::Error> {
            self.log.push("empty_row");
            Ok(())
        }

        fn finish_writer(&mut self) -> Result<Self::Output, Self::Error> {
            self.log.push("finish_writer");
            Ok(vec!["csv"])
        }
    }

    #[test]
    fn serialization_owns_discovery_and_row_branching() {
        let mut runtime = SerializeRuntime {
            records: VecDeque::from([true, true, true, false]),
            dataclass_records: VecDeque::from([false, true]),
            dict_records: VecDeque::from([true, false]),
            ..SerializeRuntime::default()
        };
        assert_eq!(
            serialize_csv(&mut runtime),
            Ok(CsvSerializeOutcome::Written(vec!["csv"]))
        );
        assert_eq!(
            runtime.log,
            [
                "records_truthy",
                "explicit_fields",
                "select_first",
                "first_dataclass",
                "dataclass_fields",
                "start_writer",
                "write_fields",
                "next_record",
                "record_dataclass",
                "record_dict",
                "dict_row",
                "next_record",
                "record_dataclass",
                "dataclass_row",
                "next_record",
                "record_dataclass",
                "record_dict",
                "empty_row",
                "next_record",
                "finish_writer",
            ]
        );
    }

    #[derive(Default)]
    struct DeserializeRuntime {
        rows: VecDeque<VecDeque<(bool, bool, CsvConversion)>>,
        current: Option<(bool, bool, CsvConversion)>,
        log: Vec<&'static str>,
    }

    impl super::PythonCsvDeserializeRuntime for DeserializeRuntime {
        type Error = ();
        type Output = Vec<&'static str>;

        fn text_is_blank(&mut self) -> Result<bool, Self::Error> {
            Ok(false)
        }

        fn start_reader(&mut self) -> Result<(), Self::Error> {
            self.log.push("start_reader");
            Ok(())
        }

        fn next_row(&mut self) -> Result<bool, Self::Error> {
            Ok(!self.rows.is_empty())
        }

        fn start_record(&mut self) -> Result<(), Self::Error> {
            self.log.push("start_record");
            Ok(())
        }

        fn next_item(&mut self) -> Result<bool, Self::Error> {
            self.current = self.rows.front_mut().and_then(|items| items.pop_front());
            Ok(self.current.is_some())
        }

        fn field_types_truthy(&mut self) -> Result<bool, Self::Error> {
            Ok(self.current.is_some_and(|item| item.0))
        }

        fn item_key_in_field_types(&mut self) -> Result<bool, Self::Error> {
            Ok(self.current.is_some_and(|item| item.1))
        }

        fn convert_item(&mut self) -> Result<CsvConversion, Self::Error> {
            let conversion = self
                .current
                .take()
                .map(|item| item.2)
                .unwrap_or(CsvConversion::Fallback);
            if conversion == CsvConversion::Fallback {
                self.log.push("fallback");
            } else {
                self.log.push("converted");
            }
            Ok(conversion)
        }

        fn store_original(&mut self) -> Result<(), Self::Error> {
            self.log.push("original");
            self.current = None;
            Ok(())
        }

        fn finish_record(&mut self) -> Result<(), Self::Error> {
            self.rows.pop_front();
            self.log.push("finish_record");
            Ok(())
        }

        fn finish_reader(&mut self) -> Result<Self::Output, Self::Error> {
            self.log.push("finish_reader");
            Ok(vec!["rows"])
        }
    }

    #[test]
    fn deserialization_owns_conversion_fallback_order() {
        let mut runtime = DeserializeRuntime {
            rows: VecDeque::from([
                VecDeque::from([
                    (true, true, CsvConversion::Converted),
                    (true, true, CsvConversion::Fallback),
                    (true, false, CsvConversion::Converted),
                ]),
                VecDeque::from([(false, true, CsvConversion::Converted)]),
            ]),
            ..DeserializeRuntime::default()
        };
        assert_eq!(
            deserialize_csv(&mut runtime),
            Ok(CsvDeserializeOutcome::Read(vec!["rows"]))
        );
        assert_eq!(
            runtime.log,
            [
                "start_reader",
                "start_record",
                "converted",
                "fallback",
                "original",
                "original",
                "finish_record",
                "start_record",
                "original",
                "finish_record",
                "finish_reader",
            ]
        );
    }
}
