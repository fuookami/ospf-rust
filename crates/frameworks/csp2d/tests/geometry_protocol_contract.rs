//! 宿主对象几何协议合同 / Geometry contracts for host object protocols.

use ospf_rust_framework_csp2d::domain::geometry_protocol::{
    self, Binary, Compare, GeometryProtocol, Metric,
};
use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Model,
    Number(i32),
    Boolean(bool),
    Tuple(Vec<Value>),
    None,
}

#[derive(Default)]
struct Host {
    events: RefCell<Vec<String>>,
}

impl GeometryProtocol for Host {
    type Object = Value;
    type Error = &'static str;

    fn attr(&self, object: &Value, name: &str) -> Result<Value, Self::Error> {
        self.events.borrow_mut().push(format!("attr:{name}"));
        match (object, name) {
            (Value::Model, "width") => Ok(Value::Number(2)),
            (Value::Model, "height") => Ok(Value::Number(4)),
            (Value::Model, "grain_direction" | "rotatable") => Ok(Value::Boolean(false)),
            _ => Err("unexpected attribute"),
        }
    }

    fn global(&self, _: &Value, _: &str) -> Result<Value, Self::Error> {
        Err("unexpected global lookup")
    }

    fn call(&self, _: &Value, _: &[Value], _: &[(&str, Value)]) -> Result<Value, Self::Error> {
        Err("unexpected call")
    }

    fn float(&self, value: f64) -> Result<Value, Self::Error> {
        Ok(Value::Number(value as i32))
    }

    fn string(&self, _: &str) -> Result<Value, Self::Error> {
        Err("unexpected string")
    }

    fn boolean(&self, value: bool) -> Result<Value, Self::Error> {
        Ok(Value::Boolean(value))
    }

    fn none(&self) -> Value {
        Value::None
    }

    fn is_none(&self, value: &Value) -> bool {
        *value == Value::None
    }

    fn is_true(&self, value: &Value) -> bool {
        *value == Value::Boolean(true)
    }

    fn truth(&self, value: &Value) -> Result<bool, Self::Error> {
        match value {
            Value::Boolean(value) => Ok(*value),
            _ => Err("unexpected truth test"),
        }
    }

    fn binary(&self, op: Binary, left: &Value, right: &Value) -> Result<Value, Self::Error> {
        match (op, left, right) {
            (Binary::Multiply, Value::Number(left), Value::Number(right)) => {
                Ok(Value::Number(left * right))
            }
            _ => Err("unexpected binary operation"),
        }
    }

    fn compare(&self, op: Compare, left: &Value, right: &Value) -> Result<Value, Self::Error> {
        match (op, left, right) {
            (Compare::LessEqual, Value::Number(left), Value::Number(right)) => {
                self.events
                    .borrow_mut()
                    .push(format!("compare:{left}<={right}"));
                Ok(Value::Boolean(left <= right))
            }
            _ => Err("unexpected comparison"),
        }
    }

    fn tuple(&self, values: &[Value]) -> Result<Value, Self::Error> {
        Ok(Value::Tuple(values.to_vec()))
    }

    fn iter(&self, _: &Value) -> Result<Value, Self::Error> {
        Err("unexpected iterator")
    }

    fn fit_results(
        &self,
        _: &Value,
        _: &Value,
        _: &Value,
        _: &Value,
    ) -> Result<Value, Self::Error> {
        Err("unexpected lazy fit")
    }
}

#[test]
fn sheet_fit_keeps_short_circuit_and_rotation_order() {
    let host = Host::default();
    let result = geometry_protocol::sheet_can_fit(
        &host,
        &Value::Model,
        &Value::Number(3),
        &Value::Number(1),
    );
    assert_eq!(result, Ok(Value::Boolean(true)));
    assert_eq!(
        host.events.into_inner(),
        [
            "compare:3<=0",
            "compare:1<=0",
            "attr:grain_direction",
            "attr:grain_direction",
            "attr:width",
            "compare:3<=2",
            "attr:height",
            "compare:3<=4",
            "attr:width",
            "compare:1<=2",
        ]
    );
}

#[test]
fn nonpositive_strip_width_does_not_read_model_fields() {
    let host = Host::default();
    let result = geometry_protocol::strip_can_fit(
        &host,
        &Value::Model,
        &Value::Number(0),
        &Value::Number(1),
    );
    assert_eq!(result, Ok(Value::Boolean(false)));
    assert_eq!(host.events.into_inner(), ["compare:0<=0"]);
}

#[test]
fn shape_metrics_and_unrotatable_identity_use_host_values() {
    let host = Host::default();
    assert_eq!(
        geometry_protocol::metric(&host, &Value::Model, &Value::None, Metric::Area),
        Ok(Value::Number(8)),
    );
    assert_eq!(
        geometry_protocol::shape_rotations(&host, &Value::Model, &Value::None),
        Ok(Value::Tuple(vec![Value::Model])),
    );
    assert_eq!(
        host.events.into_inner(),
        ["attr:width", "attr:height", "attr:rotatable"]
    );
}
