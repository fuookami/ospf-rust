//! 切割方案注册表对象协议合同 / Cutting-plan registry object-protocol contracts.

use ospf_rust_framework_csp2d::domain::cutting_plan_registry_protocol::{
    self as registry, CuttingPlanRegistryProtocol, RegistryErrorProtocol,
};
use ospf_rust_framework_csp2d::domain::object_registry_protocol::{
    self as object_registry, RegistryKind,
};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Plan(usize),
    Text(&'static str),
    Iterator,
    Namespace,
}

impl RegistryErrorProtocol for Host {
    fn error_factory(&self, namespace: &Value, name: &str) -> Result<Value, Self::Error> {
        assert_eq!(namespace, &Value::Namespace);
        match name {
            "Failed" => Ok(Value::Text("Failed")),
            "Err" => Ok(Value::Text("Err")),
            _ => Err("unexpected error factory"),
        }
    }

    fn error_code(&self, namespace: &Value, name: &str) -> Result<Value, Self::Error> {
        assert_eq!(namespace, &Value::Namespace);
        match name {
            "ALREADY_EXIST" => Ok(Value::Text("ALREADY_EXIST")),
            "NOT_FOUND" => Ok(Value::Text("NOT_FOUND")),
            _ => Err("unexpected error code"),
        }
    }
}

struct Host {
    entries: RefCell<Vec<(&'static str, usize)>>,
    requested_keys: RefCell<VecDeque<&'static str>>,
    materials: RefCell<Vec<&'static str>>,
    cursor: Cell<usize>,
}

impl Host {
    fn new() -> Self {
        Self {
            entries: RefCell::new(Vec::new()),
            requested_keys: RefCell::new(VecDeque::new()),
            materials: RefCell::new(vec!["old", "other"]),
            cursor: Cell::new(0),
        }
    }

    fn keys(&self, keys: &[&'static str]) {
        self.requested_keys
            .borrow_mut()
            .extend(keys.iter().copied());
    }
}

impl CuttingPlanRegistryProtocol for Host {
    type Object = Value;
    type Error = &'static str;

    fn attr(&self, object: &Value, name: &str) -> Result<Value, Self::Error> {
        match (object, name) {
            (Value::Plan(_), "plan_key" | "demand_key" | "name") => self
                .requested_keys
                .borrow_mut()
                .pop_front()
                .map(Value::Text)
                .ok_or("missing key"),
            (Value::Plan(index), "shape_key") => Ok(self
                .requested_keys
                .borrow_mut()
                .pop_front()
                .map(Value::Text)
                .unwrap_or_else(|| Value::Text(self.materials.borrow()[*index]))),
            (Value::Plan(index), "material_key") => {
                Ok(Value::Text(self.materials.borrow()[*index]))
            }
            _ => Err("unexpected attribute"),
        }
    }

    fn contains(&self, key: &Value) -> Result<bool, Self::Error> {
        match key {
            Value::Text(key) => Ok(self.entries.borrow().iter().any(|(name, _)| name == key)),
            _ => Err("unexpected key"),
        }
    }

    fn get(&self, key: &Value) -> Result<Option<Value>, Self::Error> {
        match key {
            Value::Text(key) => Ok(self
                .entries
                .borrow()
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, plan)| Value::Plan(*plan))),
            _ => Err("unexpected key"),
        }
    }

    fn is_none(&self, _value: &Value) -> bool {
        false
    }

    fn set(&self, key: &Value, value: &Value) -> Result<(), Self::Error> {
        match (key, value) {
            (Value::Text(key), Value::Plan(plan)) => {
                self.entries.borrow_mut().push((key, *plan));
                Ok(())
            }
            _ => Err("unexpected entry"),
        }
    }

    fn delete(&self, key: &Value) -> Result<(), Self::Error> {
        match key {
            Value::Text(key) => {
                self.entries.borrow_mut().retain(|(name, _)| name != key);
                Ok(())
            }
            _ => Err("unexpected key"),
        }
    }

    fn values_iterator(&self) -> Result<Value, Self::Error> {
        self.cursor.set(0);
        Ok(Value::Iterator)
    }

    fn next(&self, iterator: &Value) -> Result<Option<Value>, Self::Error> {
        assert_eq!(iterator, &Value::Iterator);
        let index = self.cursor.get();
        self.cursor.set(index + 1);
        Ok(self
            .entries
            .borrow()
            .get(index)
            .map(|(_, plan)| Value::Plan(*plan)))
    }

    fn equal(&self, left: &Value, right: &Value) -> Result<bool, Self::Error> {
        Ok(left == right)
    }

    fn format(&self, value: &Value) -> Result<String, Self::Error> {
        match value {
            Value::Text(value) => Ok((*value).to_owned()),
            _ => Err("unexpected value"),
        }
    }

    fn len(&self) -> Result<usize, Self::Error> {
        Ok(self.entries.borrow().len())
    }

    fn clear(&self) -> Result<(), Self::Error> {
        self.entries.borrow_mut().clear();
        Ok(())
    }
}

#[test]
fn registration_reloads_the_key_and_duplicate_does_not_change_state() {
    let host = Host::new();
    host.keys(&["checked", "stored"]);
    assert_eq!(
        registry::register(&host, &Value::Plan(0), &Value::Namespace),
        Ok(None)
    );
    assert_eq!(host.get(&Value::Text("checked")), Ok(None));
    assert_eq!(host.get(&Value::Text("stored")), Ok(Some(Value::Plan(0))));

    host.keys(&["stored", "first", "second"]);
    let failure = registry::register(&host, &Value::Plan(1), &Value::Namespace)
        .unwrap()
        .unwrap();
    assert_eq!(failure.code, Value::Text("ALREADY_EXIST"));
    assert_eq!(
        failure.message,
        "方案已存在: first / Plan already exists: second"
    );
    assert_eq!(host.len(), Ok(1));
}

#[test]
fn material_filter_reads_current_objects_in_registry_order() {
    let host = Host::new();
    host.keys(&["a", "a", "b", "b"]);
    registry::register(&host, &Value::Plan(0), &Value::Namespace).unwrap();
    registry::register(&host, &Value::Plan(1), &Value::Namespace).unwrap();
    host.materials.borrow_mut()[0] = "other";

    assert_eq!(
        registry::plans_for_material(&host, &Value::Text("other")),
        Ok(vec![Value::Plan(0), Value::Plan(1)])
    );
    assert_eq!(
        registry::items(&host),
        Ok(vec![Value::Plan(0), Value::Plan(1)])
    );
}

#[test]
fn product_and_material_registries_preserve_keys_errors_and_live_demand_fields() {
    for (kind, english) in [
        (RegistryKind::Shape, "Shape"),
        (RegistryKind::Demand, "Demand"),
        (RegistryKind::Sheet, "Sheet"),
        (RegistryKind::Strip, "Strip"),
    ] {
        let host = Host::new();
        host.keys(&["checked", "stored", "stored", "first", "second"]);
        assert_eq!(
            object_registry::register(&host, kind, &Value::Plan(0), &Value::Namespace),
            Ok(None)
        );
        assert_eq!(host.get(&Value::Text("stored")), Ok(Some(Value::Plan(0))));
        let failure = object_registry::register(&host, kind, &Value::Plan(1), &Value::Namespace)
            .unwrap()
            .unwrap();
        assert!(
            failure
                .message
                .ends_with(&format!("first / {english} already exists: second"))
        );
        assert_eq!(failure.code, Value::Text("ALREADY_EXIST"));
        assert_eq!(
            object_registry::lookup(&host, kind, &Value::Text("stored"), &Value::Namespace),
            Ok(Ok(Value::Plan(0)))
        );
        host.materials.borrow_mut()[0] = "current";
        let iterator = host.values_iterator().unwrap();
        assert_eq!(
            object_registry::next_demand_for_shape(&host, &iterator, &Value::Text("current")),
            Ok(Some(Value::Plan(0)))
        );
    }
}
