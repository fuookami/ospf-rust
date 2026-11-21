//! 张量索引宿主合同测试。 / Tests for the tensor-index host contract.

use std::cell::RefCell;
use std::rc::Rc;

use super::tensor_index_host::*;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Expression,
    Text(&'static str),
    Label(Vec<Value>),
    List(Rc<RefCell<Vec<Value>>>),
    Set(Rc<RefCell<Vec<Value>>>),
    Tuple(Vec<Value>),
}

struct Host;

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
            Value::Label(vec![Value::Text("i"), Value::Text("j")]),
            Value::Label(vec![Value::Text("j"), Value::Text("k")]),
        ]))
    }

    fn all_indices(&self, _: &Value) -> Result<Value, ()> {
        Ok(list(vec![
            Value::Text("i"),
            Value::Text("j"),
            Value::Text("j"),
            Value::Text("k"),
        ]))
    }

    fn free_set(&self, _: &Value) -> Result<Value, ()> {
        Ok(Value::Set(Rc::new(RefCell::new(vec![Value::Text("j")]))))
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

#[test]
fn input_indices_keep_order_and_duplicates() {
    assert_eq!(
        host_all_input_indices(&Host, &Value::Expression).unwrap(),
        Value::Tuple(vec![
            Value::Text("i"),
            Value::Text("j"),
            Value::Text("j"),
            Value::Text("k"),
        ])
    );
}

#[test]
fn summation_indices_exclude_free_and_duplicate_values() {
    assert_eq!(
        host_summation_indices(&Host, &Value::Expression).unwrap(),
        Value::Tuple(vec![Value::Text("i"), Value::Text("k")])
    );
}
