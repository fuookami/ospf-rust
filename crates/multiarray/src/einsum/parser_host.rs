//! 按宿主对象协议解析下标。 / Parse subscripts through host-object protocols.

/// 需要保持至宿主调用结束或异常回溯清除的解析局部值。 /
/// Parser locals retained until the host call ends or its traceback is cleared.
#[derive(Clone, Copy)]
#[repr(usize)]
pub enum EinsumParserLocal {
    /// 删除空格后的值。 / Value after removing spaces.
    Stripped,
    /// 输出分隔符拆分结果。 / Result of splitting at the output delimiter.
    Parts,
    /// 输入下标部分。 / Input-subscript part.
    Input,
    /// 输出下标部分。 / Output-subscript part.
    Output,
    /// 输入标签列表。 / Input-label list.
    Inputs,
    /// 最近的操作数。 / Most recent operand.
    Operand,
    /// 最近的操作数索引。 / Most recent operand indices.
    Characters,
    /// 全部输入索引。 / All input indices.
    All,
    /// 最近读取的标签。 / Most recently read label.
    Label,
    /// 首次出现的索引。 / Indices in first-seen order.
    Once,
    /// 已见索引集合。 / Set of seen indices.
    Seen,
    /// 重复索引集合。 / Set of repeated indices.
    Multiple,
    /// 最近读取的索引。 / Most recently read index.
    Character,
    /// 输出索引。 / Output indices.
    OutputCharacters,
    /// 输出标签。 / Output label.
    OutputLabel,
}

/// 解析局部值数量。 / Number of parser-local slots.
pub const EINSUM_PARSER_LOCAL_COUNT: usize = EinsumParserLocal::OutputLabel as usize + 1;

/// 下标解析所需的宿主协议。 / Host protocols required by the subscript parser.
///
/// 宿主保留对象、容器、构造器、错误和惰性迭代语义；解析顺序和推断规则由 Rust 决定。
/// The host retains object, container, constructor, error and lazy-iteration semantics;
/// Rust determines the parse order and inference rules.
pub trait EinsumParserHost {
    /// 宿主对象。 / Host object.
    type Value;
    /// 宿主迭代器。 / Host iterator.
    type Iterator;
    /// 宿主错误。 / Host error.
    type Error;

    /// 保留当前局部值以遵循宿主异常回溯生命周期。 /
    /// Retain the current local value for the host traceback lifetime.
    fn retain(&self, slot: EinsumParserLocal, value: &Self::Value) -> Result<(), Self::Error>;
    /// 删除 ASCII 空格。 / Remove ASCII spaces.
    fn strip_spaces(&self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 判断是否包含输出分隔符。 / Check for the output delimiter.
    fn has_arrow(&self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 按第一个输出分隔符拆分。 / Split at the first output delimiter.
    fn split_arrow(&self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主长度和比较协议检查拆分结果。 / Check split length using host protocols.
    fn two_parts(&self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 按宿主解包协议解包两个部分。 / Unpack two parts using the host protocol.
    fn unpack_parts(&self, value: &Self::Value) -> Result<(Self::Value, Self::Value), Self::Error>;
    /// 返回空输出标记。 / Return the empty-output marker.
    fn empty_output(&self) -> Self::Value;
    /// 按宿主方法拆分操作数。 / Split operands using the host method.
    fn split_operands(&self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建宿主迭代器。 / Create a host iterator.
    fn iter(&self, value: &Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 推进宿主迭代器。 / Advance a host iterator.
    fn next(&self, iterator: &mut Self::Iterator) -> Result<Option<Self::Value>, Self::Error>;
    /// 执行宿主真值判断。 / Evaluate host truthiness.
    fn truth(&self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 调用宿主元组构造器。 / Call the host tuple constructor.
    fn tuple(&self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建索引标签。 / Construct an index label.
    fn label(&self, indices: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建内置列表。 / Create a built-in list.
    fn list(&self) -> Self::Value;
    /// 向内置列表追加对象。 / Append an object to a built-in list.
    fn append(&self, list: &Self::Value, value: &Self::Value) -> Result<(), Self::Error>;
    /// 以标签的 indices 扩展列表。 / Extend a list with a label's indices.
    fn extend_indices(&self, list: &Self::Value, label: &Self::Value) -> Result<(), Self::Error>;
    /// 调用宿主集合构造器。 / Call the host set constructor.
    fn set(&self) -> Result<Self::Value, Self::Error>;
    /// 使用宿主包含协议。 / Use the host containment protocol.
    fn contains(&self, set: &Self::Value, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 调用宿主集合的 add 方法。 / Call the host set's add method.
    fn add(&self, set: &Self::Value, value: &Self::Value) -> Result<(), Self::Error>;
    /// 将 Rust 推断迭代器包装为宿主生成器并调用元组构造器。 /
    /// Wrap the Rust inference iterator as a host generator and call the tuple constructor.
    fn inferred_tuple(
        &self,
        once: &Self::Value,
        multiple: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 构造指定类型的解析错误。 / Construct the requested parsing error.
    fn error(&self, source: &Self::Value, empty: bool) -> Result<Self::Value, Self::Error>;
    /// 发布输入标签和输出标签。 / Publish input and output labels.
    fn result(
        &self,
        inputs: &Self::Value,
        output: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 根据既有 Python 下标语义解析宿主对象。 / Parse host objects using the existing Python semantics.
pub fn parse_host_einsum<H: EinsumParserHost>(
    host: &H,
    source: &H::Value,
) -> Result<H::Value, H::Error> {
    let stripped = host.strip_spaces(source)?;
    host.retain(EinsumParserLocal::Stripped, &stripped)?;
    let has_arrow = host.has_arrow(&stripped)?;
    let (input, output) = if has_arrow {
        let parts = host.split_arrow(&stripped)?;
        host.retain(EinsumParserLocal::Parts, &parts)?;
        if !host.two_parts(&parts)? {
            return host.error(source, false);
        }
        host.unpack_parts(&parts)?
    } else {
        (stripped, host.empty_output())
    };
    host.retain(EinsumParserLocal::Input, &input)?;
    host.retain(EinsumParserLocal::Output, &output)?;

    let inputs = host.list();
    host.retain(EinsumParserLocal::Inputs, &inputs)?;
    let operands = host.split_operands(&input)?;
    let mut operand_iterator = host.iter(&operands)?;
    drop(operands);
    while let Some(operand) = host.next(&mut operand_iterator)? {
        host.retain(EinsumParserLocal::Operand, &operand)?;
        if !host.truth(&operand)? {
            return host.error(source, true);
        }
        let indices = host.tuple(&operand)?;
        host.retain(EinsumParserLocal::Characters, &indices)?;
        let label = host.label(&indices)?;
        host.append(&inputs, &label)?;
    }
    drop(operand_iterator);

    let output_indices = if has_arrow || host.truth(&output)? {
        host.tuple(&output)?
    } else {
        let all = host.list();
        host.retain(EinsumParserLocal::All, &all)?;
        let mut labels = host.iter(&inputs)?;
        while let Some(label) = host.next(&mut labels)? {
            host.retain(EinsumParserLocal::Label, &label)?;
            host.extend_indices(&all, &label)?;
        }
        drop(labels);
        let once = host.list();
        host.retain(EinsumParserLocal::Once, &once)?;
        let seen = host.set()?;
        host.retain(EinsumParserLocal::Seen, &seen)?;
        let multiple = host.set()?;
        host.retain(EinsumParserLocal::Multiple, &multiple)?;
        let mut all_iterator = host.iter(&all)?;
        while let Some(value) = host.next(&mut all_iterator)? {
            host.retain(EinsumParserLocal::Character, &value)?;
            if host.contains(&seen, &value)? {
                host.add(&multiple, &value)?;
            } else {
                host.add(&seen, &value)?;
                host.append(&once, &value)?;
            }
        }
        drop(all_iterator);
        host.inferred_tuple(&once, &multiple)?
    };
    host.retain(EinsumParserLocal::OutputCharacters, &output_indices)?;
    let label = host.label(&output_indices)?;
    host.retain(EinsumParserLocal::OutputLabel, &label)?;
    host.result(&inputs, &label)
}

/// 惰性推进一次推断结果，重复索引被跳过。 / Lazily advance one inferred label, skipping repeats.
pub fn next_inferred_label<H: EinsumParserHost>(
    host: &H,
    once: &mut H::Iterator,
    multiple: &H::Value,
) -> Result<Option<H::Value>, H::Error> {
    while let Some(value) = host.next(once)? {
        if !host.contains(multiple, &value)? {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Value {
        Text(String),
        Characters(Vec<String>),
        Label(Vec<String>),
        List(Rc<RefCell<Vec<Value>>>),
        Set(Rc<RefCell<Vec<Value>>>),
        Error(bool),
    }

    struct Host;

    fn text(value: &Value) -> &str {
        match value {
            Value::Text(value) => value,
            _ => panic!("expected text"),
        }
    }

    fn values(value: &Value) -> Vec<Value> {
        match value {
            Value::List(values) => values.borrow().clone(),
            _ => panic!("expected list"),
        }
    }

    impl EinsumParserHost for Host {
        type Value = Value;
        type Iterator = std::vec::IntoIter<Value>;
        type Error = ();

        fn retain(&self, _: EinsumParserLocal, _: &Value) -> Result<(), ()> {
            Ok(())
        }

        fn strip_spaces(&self, value: &Value) -> Result<Value, ()> {
            Ok(Value::Text(text(value).replace(' ', "")))
        }

        fn has_arrow(&self, value: &Value) -> Result<bool, ()> {
            Ok(text(value).contains("->"))
        }

        fn split_arrow(&self, value: &Value) -> Result<Value, ()> {
            Ok(Value::List(Rc::new(RefCell::new(
                text(value)
                    .splitn(2, "->")
                    .map(|part| Value::Text(part.into()))
                    .collect(),
            ))))
        }

        fn two_parts(&self, value: &Value) -> Result<bool, ()> {
            Ok(values(value).len() == 2)
        }

        fn unpack_parts(&self, value: &Value) -> Result<(Value, Value), ()> {
            let parts = values(value);
            Ok((parts[0].clone(), parts[1].clone()))
        }

        fn empty_output(&self) -> Value {
            Value::Text(String::new())
        }

        fn split_operands(&self, value: &Value) -> Result<Value, ()> {
            Ok(Value::List(Rc::new(RefCell::new(
                text(value)
                    .split(',')
                    .map(|part| Value::Text(part.into()))
                    .collect(),
            ))))
        }

        fn iter(&self, value: &Value) -> Result<Self::Iterator, ()> {
            Ok(values(value).into_iter())
        }

        fn next(&self, iterator: &mut Self::Iterator) -> Result<Option<Value>, ()> {
            Ok(iterator.next())
        }

        fn truth(&self, value: &Value) -> Result<bool, ()> {
            Ok(!text(value).is_empty())
        }

        fn tuple(&self, value: &Value) -> Result<Value, ()> {
            Ok(Value::Characters(
                text(value).chars().map(|value| value.to_string()).collect(),
            ))
        }

        fn label(&self, indices: &Value) -> Result<Value, ()> {
            let Value::Characters(indices) = indices else {
                panic!("expected characters");
            };
            Ok(Value::Label(indices.clone()))
        }

        fn list(&self) -> Value {
            Value::List(Rc::new(RefCell::new(Vec::new())))
        }

        fn append(&self, list: &Value, value: &Value) -> Result<(), ()> {
            let Value::List(list) = list else {
                panic!("expected list");
            };
            list.borrow_mut().push(value.clone());
            Ok(())
        }

        fn extend_indices(&self, list: &Value, label: &Value) -> Result<(), ()> {
            let Value::Label(indices) = label else {
                panic!("expected label");
            };
            for index in indices {
                self.append(list, &Value::Text(index.clone()))?;
            }
            Ok(())
        }

        fn set(&self) -> Result<Value, ()> {
            Ok(Value::Set(Rc::new(RefCell::new(Vec::new()))))
        }

        fn contains(&self, set: &Value, value: &Value) -> Result<bool, ()> {
            let Value::Set(set) = set else {
                panic!("expected set");
            };
            Ok(set.borrow().contains(value))
        }

        fn add(&self, set: &Value, value: &Value) -> Result<(), ()> {
            let Value::Set(set) = set else {
                panic!("expected set");
            };
            let mut set = set.borrow_mut();
            if !set.contains(value) {
                set.push(value.clone());
            }
            Ok(())
        }

        fn inferred_tuple(&self, once: &Value, multiple: &Value) -> Result<Value, ()> {
            let mut iterator = self.iter(once)?;
            let mut result = Vec::new();
            while let Some(value) = next_inferred_label(self, &mut iterator, multiple)? {
                result.push(text(&value).to_owned());
            }
            Ok(Value::Characters(result))
        }

        fn error(&self, _: &Value, empty: bool) -> Result<Value, ()> {
            Ok(Value::Error(empty))
        }

        fn result(&self, inputs: &Value, output: &Value) -> Result<Value, ()> {
            Ok(Value::List(Rc::new(RefCell::new(vec![
                inputs.clone(),
                output.clone(),
            ]))))
        }
    }

    fn parse(source: &str) -> Value {
        parse_host_einsum(&Host, &Value::Text(source.into())).unwrap()
    }

    #[test]
    fn inference_uses_first_occurrence_without_arrow() {
        let result = values(&parse("ji,ik"));
        assert_eq!(
            values(&result[0]),
            [
                Value::Label(vec!["j".into(), "i".into()]),
                Value::Label(vec!["i".into(), "k".into()]),
            ]
        );
        assert_eq!(result[1], Value::Label(vec!["j".into(), "k".into()]));
    }

    #[test]
    fn explicit_empty_arrow_is_scalar_output() {
        let result = values(&parse(" j i, ik -> "));
        assert_eq!(
            values(&result[0]),
            [
                Value::Label(vec!["j".into(), "i".into()]),
                Value::Label(vec!["i".into(), "k".into()]),
            ]
        );
        assert_eq!(result[1], Value::Label(Vec::new()));
    }

    #[test]
    fn explicit_output_splits_only_first_arrow_and_empty_operand_is_error() {
        let result = values(&parse("i->i->j"));
        assert_eq!(
            result[1],
            Value::Label(vec!["i".into(), "-".into(), ">".into(), "j".into()])
        );
        assert_eq!(parse("a,,b"), Value::Error(true));
    }
}
