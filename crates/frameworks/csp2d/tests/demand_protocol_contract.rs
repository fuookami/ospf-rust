//! 宿主对象需求协议合同 / Demand contracts for host object protocols.

use ospf_rust_framework_csp2d::domain::demand_protocol::{self, DemandProtocol};
use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Demand,
    Namespace,
    Function(&'static str),
    Number(i32),
    Result,
}

#[derive(Default)]
struct Host {
    events: RefCell<Vec<String>>,
}

impl DemandProtocol for Host {
    type Object = Value;
    type Error = &'static str;

    fn attr(&self, object: &Value, name: &str) -> Result<Value, Self::Error> {
        self.events.borrow_mut().push(format!("attr:{name}"));
        match (object, name) {
            (Value::Demand, "quantity") => Ok(Value::Number(3)),
            (Value::Demand, "demand_key") => Ok(Value::Number(10)),
            (Value::Demand, "shape_key") => Ok(Value::Number(11)),
            (Value::Demand, "priority") => Ok(Value::Number(12)),
            _ => Err("unexpected attribute"),
        }
    }

    fn global(&self, namespace: &Value, name: &str) -> Result<Value, Self::Error> {
        self.events.borrow_mut().push(format!("global:{name}"));
        match (namespace, name) {
            (Value::Namespace, "max") => Ok(Value::Function("max")),
            (Value::Namespace, "Demand") => Ok(Value::Function("Demand")),
            _ => Err("unexpected global"),
        }
    }

    fn call(
        &self,
        callable: &Value,
        args: &[Value],
        kwargs: &[(&str, Value)],
    ) -> Result<Value, Self::Error> {
        match callable {
            Value::Function("max") => {
                assert_eq!(args, [Value::Number(0), Value::Number(1)]);
                assert!(kwargs.is_empty());
                self.events.borrow_mut().push("call:max".into());
            }
            Value::Function("Demand") => {
                assert!(args.is_empty());
                assert_eq!(
                    kwargs,
                    [
                        ("demand_key", Value::Number(10)),
                        ("shape_key", Value::Number(11)),
                        ("quantity", Value::Number(2)),
                        ("priority", Value::Number(12)),
                    ]
                );
                self.events.borrow_mut().push("call:Demand".into());
            }
            _ => return Err("unexpected callable"),
        }
        Ok(Value::Result)
    }

    fn zero(&self) -> Result<Value, Self::Error> {
        self.events.borrow_mut().push("zero".into());
        Ok(Value::Number(0))
    }

    fn subtract(&self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
        self.events.borrow_mut().push("subtract".into());
        match (left, right) {
            (Value::Number(left), Value::Number(right)) => Ok(Value::Number(left - right)),
            _ => Err("unexpected subtraction"),
        }
    }

    fn greater_equal(&self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
        assert_eq!((left, right), (&Value::Number(2), &Value::Number(3)));
        self.events.borrow_mut().push("compare".into());
        Ok(Value::Result)
    }
}

#[test]
fn demand_satisfaction_preserves_comparison_result() {
    let host = Host::default();
    assert_eq!(
        demand_protocol::is_satisfied_by(&host, &Value::Demand, &Value::Number(2)),
        Ok(Value::Result)
    );
    assert_eq!(host.events.into_inner(), ["attr:quantity", "compare"]);
}

#[test]
fn remaining_resolves_max_before_reading_quantity() {
    let host = Host::default();
    assert_eq!(
        demand_protocol::remaining(&host, &Value::Demand, &Value::Number(2), &Value::Namespace),
        Ok(Value::Result)
    );
    assert_eq!(
        host.events.into_inner(),
        [
            "global:max",
            "zero",
            "attr:quantity",
            "subtract",
            "call:max"
        ]
    );
}

#[test]
fn with_quantity_only_reads_fields_needed_by_constructor() {
    let host = Host::default();
    assert_eq!(
        demand_protocol::with_quantity(&host, &Value::Demand, Value::Number(2), &Value::Namespace),
        Ok(Value::Result)
    );
    assert_eq!(
        host.events.into_inner(),
        [
            "global:Demand",
            "attr:demand_key",
            "attr:shape_key",
            "attr:priority",
            "call:Demand"
        ]
    );
}
