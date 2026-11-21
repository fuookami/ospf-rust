//! 宿主对象切割模型协议合同 / Cutting-model contracts for host object protocols.

use ospf_rust_framework_csp2d::domain::cutting_plan_protocol::{
    self, Compare, CuttingPlanProtocol, Metric,
};
use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Plan,
    Material,
    Namespace,
    Number(f64),
    Boolean(bool),
    Text(&'static str),
    Function(String),
    Items,
    Item,
    Appended,
    Output,
}

struct Host {
    waste_ratio: f64,
    events: RefCell<Vec<String>>,
}

impl Host {
    fn new(waste_ratio: f64) -> Self {
        Self {
            waste_ratio,
            events: RefCell::new(Vec::new()),
        }
    }
}

impl CuttingPlanProtocol for Host {
    type Object = Value;
    type Error = &'static str;

    fn attr(&self, object: &Value, name: &str) -> Result<Value, Self::Error> {
        self.events.borrow_mut().push(format!("attr:{name}"));
        match (object, name) {
            (Value::Plan, "plan_key") => Ok(Value::Text("p")),
            (Value::Plan, "material_key") => Ok(Value::Text("m")),
            (Value::Plan, "items") => Ok(Value::Items),
            (Value::Plan, "item_count") => Ok(Value::Number(1.0)),
            (Value::Plan, "waste_ratio") => Ok(Value::Number(self.waste_ratio)),
            (Value::Material, "name") => Ok(Value::Text("m")),
            (Value::Material, "area") => Ok(Value::Number(4.0)),
            _ => Err("unexpected attribute"),
        }
    }

    fn global(&self, namespace: &Value, name: &str) -> Result<Value, Self::Error> {
        assert_eq!(namespace, &Value::Namespace);
        self.events.borrow_mut().push(format!("global:{name}"));
        Ok(Value::Function(name.to_owned()))
    }

    fn call(
        &self,
        callable: &Value,
        args: &[Value],
        kwargs: &[(&str, Value)],
    ) -> Result<Value, Self::Error> {
        match callable {
            Value::Function(name) if name == "float" => {
                assert_eq!(args, [Value::Number(1.0)]);
                assert!(kwargs.is_empty());
            }
            Value::Function(name) if name == "CuttingPlan" => {
                assert!(args.is_empty());
                assert_eq!(
                    kwargs,
                    [
                        ("plan_key", Value::Text("p")),
                        ("material_key", Value::Text("m")),
                        ("items", Value::Appended),
                        ("waste_ratio", Value::Number(self.waste_ratio)),
                    ]
                );
            }
            _ => return Err("unexpected callable"),
        }
        self.events.borrow_mut().push("call".into());
        Ok(Value::Output)
    }

    fn float(&self, value: f64) -> Result<Value, Self::Error> {
        Ok(Value::Number(value))
    }

    fn zero(&self) -> Result<Value, Self::Error> {
        Ok(Value::Number(0.0))
    }

    fn boolean(&self, value: bool) -> Result<Value, Self::Error> {
        Ok(Value::Boolean(value))
    }

    fn truth(&self, value: &Value) -> Result<bool, Self::Error> {
        match value {
            Value::Boolean(value) => Ok(*value),
            _ => Err("unexpected truth value"),
        }
    }

    fn compare(&self, op: Compare, left: &Value, right: &Value) -> Result<Value, Self::Error> {
        self.events.borrow_mut().push("compare".into());
        let result = match (op, left, right) {
            (Compare::Less, Value::Number(left), Value::Number(right)) => left < right,
            (Compare::Greater, Value::Number(left), Value::Number(right)) => left > right,
            (Compare::NotEqual, Value::Text(left), Value::Text(right)) => left != right,
            (Compare::Equal, Value::Number(left), Value::Number(right)) => left == right,
            (Compare::LessEqual, Value::Number(left), Value::Number(right)) => left <= right,
            _ => return Err("unexpected comparison"),
        };
        Ok(Value::Boolean(result))
    }

    fn subtract(&self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
        match (left, right) {
            (Value::Number(left), Value::Number(right)) => Ok(Value::Number(left - right)),
            _ => Err("unexpected subtraction"),
        }
    }

    fn multiply(&self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
        match (left, right) {
            (Value::Number(left), Value::Number(right)) => Ok(Value::Number(left * right)),
            _ => Err("unexpected multiplication"),
        }
    }

    fn append_item(
        &self,
        items: &Value,
        item: &Value,
        namespace: &Value,
    ) -> Result<Value, Self::Error> {
        assert_eq!(
            (items, item, namespace),
            (&Value::Items, &Value::Item, &Value::Namespace)
        );
        self.events.borrow_mut().push("append".into());
        Ok(Value::Appended)
    }
}

#[test]
fn invalid_waste_stops_before_material_access() {
    let host = Host::new(-1.0);
    assert_eq!(
        cutting_plan_protocol::is_valid_for(&host, &Value::Plan, &Value::Material),
        Ok(Value::Boolean(false))
    );
    assert_eq!(host.events.into_inner(), ["attr:waste_ratio", "compare"]);
}

#[test]
fn total_area_uses_the_host_item_count() {
    let host = Host::new(0.5);
    assert_eq!(
        cutting_plan_protocol::metric(
            &host,
            &Value::Plan,
            &Value::Namespace,
            Metric::TotalItemArea
        ),
        Ok(Value::Output)
    );
    assert_eq!(
        host.events.into_inner(),
        ["global:float", "attr:item_count", "call"]
    );
}

#[test]
fn append_resolves_constructor_and_fields_in_order() {
    let host = Host::new(0.5);
    assert_eq!(
        cutting_plan_protocol::add_item(&host, &Value::Plan, &Value::Item, &Value::Namespace),
        Ok(Value::Output)
    );
    assert_eq!(
        host.events.into_inner(),
        [
            "global:CuttingPlan",
            "attr:plan_key",
            "attr:material_key",
            "attr:items",
            "append",
            "attr:waste_ratio",
            "call"
        ]
    );
}
