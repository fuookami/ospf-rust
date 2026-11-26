//! 张量索引宿主合同测试。 / Tests for the tensor-index host contract.

use std::cell::RefCell;
use std::rc::Rc;

use super::tensor_index_host::*;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Expression,
    Text(String),
    Number(usize),
    Label(Vec<Value>),
    List(Rc<RefCell<Vec<Value>>>),
    Set(Rc<RefCell<Vec<Value>>>),
    Tuple(Vec<Value>),
}

struct Host;

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn list(values: Vec<Value>) -> Value {
    Value::List(Rc::new(RefCell::new(values)))
}

fn list_values(value: &Value) -> Vec<Value> {
    let Value::List(values) = value else {
        panic!("expected list");
    };
    values.borrow().clone()
}

impl TensorIndexHost for Host {
    type Value = Value;
    type Iterator = std::vec::IntoIter<Value>;
    type Error = ();

    fn retain(&self, _: TensorIndexLocal, _: &Value) -> Result<(), ()> {
        Ok(())
    }

    fn inputs(&self, _: &Value) -> Result<Value, ()> {
        Ok(list(vec![
            Value::Label(vec![text("i"), text("j")]),
            Value::Label(vec![text("j"), text("k")]),
        ]))
    }

    fn length(&self, value: &Value) -> Result<Value, ()> {
        let Value::List(values) = value else {
            panic!("expected list");
        };
        Ok(Value::Number(values.borrow().len()))
    }

    fn all_indices(&self, _: &Value) -> Result<Value, ()> {
        Ok(list(vec![text("i"), text("j"), text("j"), text("k")]))
    }

    fn output_indices(&self, _: &Value) -> Result<Value, ()> {
        Ok(list(vec![text("i"), text("k")]))
    }

    fn free_set(&self, _: &Value) -> Result<Value, ()> {
        Ok(Value::Set(Rc::new(RefCell::new(vec![text("j")]))))
    }

    fn empty_set(&self) -> Result<Value, ()> {
        Ok(Value::Set(Rc::new(RefCell::new(Vec::new()))))
    }

    fn list(&self) -> Value {
        list(Vec::new())
    }

    fn iter(&self, value: &Value) -> Result<Self::Iterator, ()> {
        Ok(list_values(value).into_iter())
    }

    fn next(&self, iterator: &mut Self::Iterator) -> Result<Option<Value>, ()> {
        Ok(iterator.next())
    }

    fn extend_indices(&self, list: &Value, label: &Value) -> Result<(), ()> {
        let Value::Label(indices) = label else {
            panic!("expected label");
        };
        for index in indices {
            self.append(list, index)?;
        }
        Ok(())
    }

    fn joined_label_indices(&self, labels: Self::Iterator) -> Result<Self::Iterator, ()> {
        let joined = labels
            .map(|label| {
                let Value::Label(indices) = label else {
                    panic!("expected label");
                };
                text(&join_values(indices, ""))
            })
            .collect::<Vec<_>>();
        Ok(joined.into_iter())
    }

    fn join(&self, separator: &str, values: Self::Iterator) -> Result<Value, ()> {
        Ok(text(&join_values(values.collect(), separator)))
    }

    fn format_tensor_expression(&self, inputs: &Value, output: &Value) -> Result<Value, ()> {
        let Value::Text(inputs) = inputs else {
            panic!("expected joined input text");
        };
        let Value::Text(output) = output else {
            panic!("expected joined output text");
        };
        Ok(text(&format!("TensorExpr({inputs}->{output})")))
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
        set.borrow_mut().push(value.clone());
        Ok(())
    }

    fn append(&self, list: &Value, value: &Value) -> Result<(), ()> {
        let Value::List(list) = list else {
            panic!("expected list");
        };
        list.borrow_mut().push(value.clone());
        Ok(())
    }

    fn tuple(&self, value: &Value) -> Result<Value, ()> {
        Ok(Value::Tuple(list_values(value)))
    }
}

fn join_values(values: Vec<Value>, separator: &str) -> String {
    values
        .iter()
        .map(|value| {
            let Value::Text(value) = value else {
                panic!("expected text");
            };
            value.as_str()
        })
        .collect::<Vec<_>>()
        .join(separator)
}

#[test]
fn num_operands_uses_host_length_protocol() {
    assert_eq!(
        host_num_operands(&Host, &Value::Expression).unwrap(),
        Value::Number(2)
    );
}

#[test]
fn input_indices_keep_order_and_duplicates() {
    assert_eq!(
        host_all_input_indices(&Host, &Value::Expression).unwrap(),
        Value::Tuple(vec![text("i"), text("j"), text("j"), text("k"),])
    );
}

#[test]
fn summation_indices_exclude_free_and_duplicate_values() {
    assert_eq!(
        host_summation_indices(&Host, &Value::Expression).unwrap(),
        Value::Tuple(vec![text("i"), text("k")])
    );
}

#[test]
fn repr_uses_label_join_and_fstring_order() {
    assert_eq!(
        host_tensor_repr(&Host, &Value::Expression).unwrap(),
        text("TensorExpr(ij,jk->ik)")
    );
}
