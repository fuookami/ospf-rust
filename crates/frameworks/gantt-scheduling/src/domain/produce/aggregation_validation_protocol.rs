//! 生产聚合有效性判断的宿主对象协议。 / Host-object protocol for produce-aggregation validity.
//!
//! Rust 控制全局 `bool` 解析、名称读取和调用顺序；Python 只提供模块级
//! `bool`、属性读取与调用协议。
//! Rust controls global `bool` resolution, name access and call order; Python only
//! supplies the module-level `bool`, attribute access and call protocols.

/// 生产聚合有效性判断所需的宿主协议。 / Host protocol required for produce-aggregation validity.
pub trait ProduceAggregationValidationHost {
    /// 原始聚合对象。 / Original aggregation object.
    type Aggregation: ?Sized;
    /// 模块级或内建 `bool`。 / Module-level or built-in `bool`.
    type TruthFunction;
    /// 原始名称对象。 / Original name object.
    type Name;
    /// `bool(name)` 的原始返回值。 / Raw return value of `bool(name)`.
    type Output;
    /// 宿主错误。 / Host error.
    type Error;

    /// 按 Python `LOAD_GLOBAL bool` 语义取得真值函数。 /
    /// Resolve the truth function with Python `LOAD_GLOBAL bool` semantics.
    fn truth_function(&self) -> Result<Self::TruthFunction, Self::Error>;
    /// 读取聚合对象的 `name` 属性。 / Read the aggregation's `name` attribute.
    fn name(&self, aggregation: &Self::Aggregation) -> Result<Self::Name, Self::Error>;
    /// 调用已解析的真值函数并保留其原始返回对象。 /
    /// Call the resolved truth function and retain its original return object.
    fn truth(
        &self,
        function: &Self::TruthFunction,
        name: &Self::Name,
    ) -> Result<Self::Output, Self::Error>;
}

/// 保持 Python `bool(self.name)` 的求值顺序。 /
/// Preserve the evaluation order of Python `bool(self.name)`.
pub fn is_valid<H: ProduceAggregationValidationHost>(
    host: &H,
    aggregation: &H::Aggregation,
) -> Result<H::Output, H::Error> {
    let truth_function = host.truth_function()?;
    let name = host.name(aggregation)?;
    host.truth(&truth_function, &name)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{ProduceAggregationValidationHost, is_valid};

    struct Host {
        events: Rc<RefCell<Vec<&'static str>>>,
        truth_function_error: bool,
        name_error: bool,
    }

    impl ProduceAggregationValidationHost for Host {
        type Aggregation = str;
        type TruthFunction = &'static str;
        type Name = String;
        type Output = String;
        type Error = &'static str;

        fn truth_function(&self) -> Result<Self::TruthFunction, Self::Error> {
            self.events.borrow_mut().push("truth-function");
            if self.truth_function_error {
                Err("truth function")
            } else {
                Ok("bool")
            }
        }

        fn name(&self, aggregation: &Self::Aggregation) -> Result<Self::Name, Self::Error> {
            self.events.borrow_mut().push("name");
            if self.name_error {
                Err("name")
            } else {
                Ok(aggregation.to_owned())
            }
        }

        fn truth(
            &self,
            function: &Self::TruthFunction,
            name: &Self::Name,
        ) -> Result<Self::Output, Self::Error> {
            self.events.borrow_mut().push("truth");
            Ok(format!("{function}:{name}"))
        }
    }

    #[test]
    fn validity_uses_python_global_then_attribute_then_call_order() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let host = Host {
            events: Rc::clone(&events),
            truth_function_error: false,
            name_error: false,
        };

        assert_eq!(is_valid(&host, "produce").unwrap(), "bool:produce");
        assert_eq!(events.borrow().clone(), ["truth-function", "name", "truth"]);
    }

    #[test]
    fn validity_short_circuits_in_python_order() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let host = Host {
            events: Rc::clone(&events),
            truth_function_error: true,
            name_error: true,
        };
        assert_eq!(is_valid(&host, "produce").unwrap_err(), "truth function");
        assert_eq!(events.borrow().clone(), ["truth-function"]);

        events.borrow_mut().clear();
        let host = Host {
            events: Rc::clone(&events),
            truth_function_error: false,
            name_error: true,
        };
        assert_eq!(is_valid(&host, "produce").unwrap_err(), "name");
        assert_eq!(events.borrow().clone(), ["truth-function", "name"]);
    }
}
