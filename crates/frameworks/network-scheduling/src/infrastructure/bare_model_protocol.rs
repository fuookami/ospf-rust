//! Python 兼容裸值模型的宿主协议 / Host protocols for Python-compatible bare models.
//!
//! 领域层决定短路、分支和操作顺序；调用边界只实现具体对象协议。
//! The domain layer owns short-circuiting, branching and operation order; the
//! calling boundary implements only the concrete object protocols.

/// 裸值网络模型所需的宿主协议。/ Host protocols required by bare network models.
pub trait NetworkModelProtocol {
    /// 保留身份的宿主对象。/ Identity-preserving host object.
    type Object: Clone;
    /// 宿主错误。/ Host error.
    type Error;

    /// 创建浮点值。/ Create a floating-point value.
    fn float(&self, value: f64) -> Result<Self::Object, Self::Error>;
    /// 创建字符串值。/ Create a string value.
    fn string(&self, value: &str) -> Result<Self::Object, Self::Error>;
    /// 按宿主格式化协议取得空格式文本。/ Obtain empty-format text through the host protocol.
    fn format(&self, value: &Self::Object) -> Result<String, Self::Error>;
    /// 测试真值。/ Evaluate truth.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 计算 `left == right`。/ Evaluate `left == right`.
    fn equal(&self, left: &Self::Object, right: &Self::Object)
    -> Result<Self::Object, Self::Error>;
    /// 计算 `left < right`。/ Evaluate `left < right`.
    fn less(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 计算 `left <= right`。/ Evaluate `left <= right`.
    fn less_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 计算 `left >= right`。/ Evaluate `left >= right`.
    fn greater_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 计算 `left + right`。/ Evaluate `left + right`.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 计算 `left - right`。/ Evaluate `left - right`.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 计算 `left * right`。/ Evaluate `left * right`.
    fn multiply(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 计算 `left / right`。/ Evaluate `left / right`.
    fn divide(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 计算宿主平方根。/ Evaluate the host square root.
    fn sqrt(&self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
}

/// 反向边快照，保留原字段对象身份。/ Reversed-edge snapshot preserving original field identities.
#[derive(Debug, Clone, PartialEq)]
pub struct BareNetworkEdgeSnapshot<O> {
    /// 反向边标识。/ Reversed edge identifier.
    pub id: O,
    /// 起点。/ Origin.
    pub from: O,
    /// 终点。/ Destination.
    pub to: O,
    /// 容量。/ Capacity.
    pub capacity: O,
    /// 单位流量代价。/ Unit-flow cost.
    pub cost: O,
    /// 边长度。/ Edge length.
    pub length: O,
}

/// 按原比较表达式判断反向边能力。/ Determine reverse-edge capability with the original comparison expression.
pub fn bare_edge_is_reverse_possible_with<B: NetworkModelProtocol>(
    backend: &B,
    capacity: &B::Object,
) -> Result<B::Object, B::Error> {
    backend.less(capacity, &backend.float(f64::INFINITY)?)
}

/// 按原 `or` 表达式判断边端点。/ Determine edge endpoints with the original `or` expression.
pub fn bare_edge_connects_with<B: NetworkModelProtocol>(
    backend: &B,
    from: &B::Object,
    to: &B::Object,
    node: &B::Object,
) -> Result<B::Object, B::Error> {
    let from_matches = backend.equal(from, node)?;
    if backend.truth(&from_matches)? {
        return Ok(from_matches);
    }
    backend.equal(to, node)
}

/// 按原快照字段顺序创建反向边。/ Create a reversed edge in the original snapshot field order.
pub fn bare_edge_reversed_with<B: NetworkModelProtocol>(
    backend: &B,
    id: &B::Object,
    from: &B::Object,
    to: &B::Object,
    capacity: &B::Object,
    cost: &B::Object,
    length: &B::Object,
) -> Result<BareNetworkEdgeSnapshot<B::Object>, B::Error> {
    let formatted_id = backend.format(id)?;
    Ok(BareNetworkEdgeSnapshot {
        id: backend.string(&format!("{formatted_id}_rev"))?,
        from: to.clone(),
        to: from.clone(),
        capacity: capacity.clone(),
        cost: cost.clone(),
        length: length.clone(),
    })
}

/// 按原比较与运算顺序计算有效代价。/ Compute effective cost in the original comparison and operation order.
pub fn bare_edge_effective_cost_with<B: NetworkModelProtocol>(
    backend: &B,
    capacity: &B::Object,
    cost: &B::Object,
    flow: &B::Object,
) -> Result<B::Object, B::Error> {
    let zero = backend.float(0.0)?;
    let capacity_nonpositive = backend.less_equal(capacity, &zero)?;
    if backend.truth(&capacity_nonpositive)? {
        return Ok(cost.clone());
    }
    let flow_within_capacity = backend.less_equal(flow, capacity)?;
    if backend.truth(&flow_within_capacity)? {
        return Ok(cost.clone());
    }
    let overflow_ratio = backend.divide(flow, capacity)?;
    backend.multiply(cost, &overflow_ratio)
}

/// 按原比较与短路顺序判断流量可行性。/ Determine flow feasibility in the original comparison and short-circuit order.
pub fn bare_flow_is_feasible_with<B: NetworkModelProtocol>(
    backend: &B,
    amount: &B::Object,
    capacity: &B::Object,
) -> Result<B::Object, B::Error> {
    let infinity = backend.float(f64::INFINITY)?;
    let capacity_is_infinite = backend.equal(capacity, &infinity)?;
    if backend.truth(&capacity_is_infinite)? {
        return backend.greater_equal(amount, &backend.float(0.0)?);
    }
    let amount_nonnegative = backend.less_equal(&backend.float(0.0)?, amount)?;
    if !backend.truth(&amount_nonnegative)? {
        return Ok(amount_nonnegative);
    }
    backend.less_equal(amount, capacity)
}

/// 按原零值分支和运算顺序缩放流量代价。/ Scale flow cost in the original zero branch and operation order.
pub fn bare_flow_with_amount_with<B: NetworkModelProtocol>(
    backend: &B,
    amount: &B::Object,
    cost: &B::Object,
    new_amount: &B::Object,
) -> Result<(B::Object, B::Object), B::Error> {
    let amount_is_zero = backend.equal(amount, &backend.float(0.0)?)?;
    let cost = if backend.truth(&amount_is_zero)? {
        backend.float(0.0)?
    } else {
        let ratio = backend.divide(new_amount, amount)?;
        backend.multiply(cost, &ratio)?
    };
    Ok((new_amount.clone(), cost))
}

/// 按原二元 `max(0.0, value)` 顺序计算剩余容量。/ Compute residual capacity with the original binary `max(0.0, value)` order.
pub fn bare_flow_residual_capacity_with<B: NetworkModelProtocol>(
    backend: &B,
    amount: &B::Object,
    capacity: &B::Object,
) -> Result<B::Object, B::Error> {
    let infinity = backend.float(f64::INFINITY)?;
    let capacity_is_infinite = backend.equal(capacity, &infinity)?;
    if backend.truth(&capacity_is_infinite)? {
        return Ok(infinity);
    }
    let zero = backend.float(0.0)?;
    let residual = backend.subtract(capacity, amount)?;
    let residual_is_positive = {
        let comparison = backend.less(&zero, &residual)?;
        backend.truth(&comparison)?
    };
    Ok(if residual_is_positive { residual } else { zero })
}

/// 按原比较表达式判断连续值需求是否已满足。/ Determine continuous-demand satisfaction with the original comparison expression.
pub fn bare_demand_is_satisfied_with<B: NetworkModelProtocol>(
    backend: &B,
    amount: &B::Object,
) -> Result<B::Object, B::Error> {
    backend.less_equal(amount, &backend.float(0.0)?)
}

/// 按原比较表达式判断流量是否满足需求。/ Determine demand fulfilment with the original comparison expression.
pub fn bare_demand_is_satisfied_by_with<B: NetworkModelProtocol>(
    backend: &B,
    demand_amount: &B::Object,
    flow_amount: &B::Object,
) -> Result<B::Object, B::Error> {
    backend.greater_equal(flow_amount, demand_amount)
}

/// 按原字段顺序和平方根协议计算欧氏距离。/ Compute Euclidean distance with the original field and square-root protocols.
pub fn bare_node_distance_with<B: NetworkModelProtocol>(
    backend: &B,
    self_x: &B::Object,
    self_y: &B::Object,
    other_x: &B::Object,
    other_y: &B::Object,
) -> Result<B::Object, B::Error> {
    let dx = backend.subtract(self_x, other_x)?;
    let dy = backend.subtract(self_y, other_y)?;
    let dx_squared = backend.multiply(&dx, &dx)?;
    let dy_squared = backend.multiply(&dy, &dy)?;
    let squared_distance = backend.add(&dx_squared, &dy_squared)?;
    backend.sqrt(&squared_distance)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Value {
        Number(f64),
        Boolean(bool),
        Text(String),
        Comparison(bool),
        Marker(&'static str),
    }

    #[derive(Default)]
    struct Backend {
        calls: RefCell<Vec<&'static str>>,
    }

    impl NetworkModelProtocol for Backend {
        type Object = Value;
        type Error = ();

        fn float(&self, value: f64) -> Result<Value, ()> {
            Ok(Value::Number(value))
        }

        fn string(&self, value: &str) -> Result<Value, ()> {
            Ok(Value::Text(value.to_owned()))
        }

        fn format(&self, value: &Value) -> Result<String, ()> {
            match value {
                Value::Text(value) => Ok(value.clone()),
                _ => Err(()),
            }
        }

        fn truth(&self, value: &Value) -> Result<bool, ()> {
            match value {
                Value::Boolean(value) | Value::Comparison(value) => Ok(*value),
                _ => Err(()),
            }
        }

        fn equal(&self, left: &Value, right: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("equal");
            Ok(Value::Comparison(left == right))
        }

        fn less(&self, left: &Value, right: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("less");
            match (left, right) {
                (Value::Number(left), Value::Number(right)) => Ok(Value::Comparison(left < right)),
                _ => Err(()),
            }
        }

        fn less_equal(&self, left: &Value, right: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("less_equal");
            match (left, right) {
                (Value::Number(left), Value::Number(right)) => Ok(Value::Comparison(left <= right)),
                _ => Err(()),
            }
        }

        fn greater_equal(&self, left: &Value, right: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("greater_equal");
            match (left, right) {
                (Value::Number(left), Value::Number(right)) => Ok(Value::Comparison(left >= right)),
                _ => Err(()),
            }
        }

        fn add(&self, _: &Value, _: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("add");
            Ok(Value::Marker("add"))
        }

        fn subtract(&self, _: &Value, _: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("subtract");
            Ok(Value::Marker("subtract"))
        }

        fn multiply(&self, _: &Value, _: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("multiply");
            Ok(Value::Marker("multiply"))
        }

        fn divide(&self, _: &Value, _: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("divide");
            Ok(Value::Marker("divide"))
        }

        fn sqrt(&self, _: &Value) -> Result<Value, ()> {
            self.calls.borrow_mut().push("sqrt");
            Ok(Value::Marker("sqrt"))
        }
    }

    #[test]
    fn effective_cost_short_circuits_in_original_order() {
        let backend = Backend::default();
        let cost = Value::Marker("cost");
        assert_eq!(
            bare_edge_effective_cost_with(
                &backend,
                &Value::Number(0.0),
                &cost,
                &Value::Number(10.0),
            ),
            Ok(cost)
        );
        assert_eq!(*backend.calls.borrow(), ["less_equal"]);
    }

    #[test]
    fn feasibility_returns_the_first_false_comparison_object() {
        let backend = Backend::default();
        let result =
            bare_flow_is_feasible_with(&backend, &Value::Number(-1.0), &Value::Number(10.0));
        assert_eq!(result, Ok(Value::Comparison(false)));
        assert_eq!(*backend.calls.borrow(), ["equal", "less_equal"]);
    }

    #[test]
    fn reversed_snapshot_keeps_fields_and_formats_only_the_id() {
        let backend = Backend::default();
        assert_eq!(
            bare_edge_reversed_with(
                &backend,
                &Value::Text("e".to_owned()),
                &Value::Marker("from"),
                &Value::Marker("to"),
                &Value::Number(1.0),
                &Value::Number(2.0),
                &Value::Number(3.0),
            ),
            Ok(BareNetworkEdgeSnapshot {
                id: Value::Text("e_rev".to_owned()),
                from: Value::Marker("to"),
                to: Value::Marker("from"),
                capacity: Value::Number(1.0),
                cost: Value::Number(2.0),
                length: Value::Number(3.0),
            })
        );
    }
}
