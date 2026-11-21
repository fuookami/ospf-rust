//! 生产聚合查询的宿主对象协议。 / Host-object protocols for produce aggregation queries.
//!
//! Rust 控制分配遍历、字段选择、过滤顺序和批次需求累加；Python 只提供原始
//! 对象、属性读取、相等比较、数值运算和结果容器协议。
//! Rust owns assignment traversal, field selection, filtering order and batch
//! demand accumulation; Python only supplies original objects, attribute reads,
//! equality, numeric operations and result-container protocols.

/// 查询读取的分配键字段。 / Assignment-key field read by a query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceAssignmentKey {
    /// 物料项键。 / Item key.
    Item,
    /// 批次键。 / Batch key.
    Batch,
}

impl ProduceAssignmentKey {
    /// 返回旧 Python 实现读取的属性名。 / Return the attribute name read by the legacy Python implementation.
    pub const fn field(self) -> &'static str {
        match self {
            Self::Item => "item_key",
            Self::Batch => "batch_key",
        }
    }
}

/// 聚合查询所需的宿主协议。 / Host protocol required by aggregation queries.
pub trait ProduceAggregationQueryHost {
    /// 原始分配集合。 / Original assignment collection.
    type Assignments;
    /// 保留身份的原始分配记录。 / Original assignment record retaining identity.
    type Assignment;
    /// 原始键、查询值、需求和汇总值。 / Original keys, queries, demands and totals.
    type Object;
    /// 查询结果容器。 / Query-result container.
    type Output;
    /// 惰性分配迭代器。 / Lazy assignment iterator.
    type Iter: Iterator<Item = Result<Self::Assignment, Self::Error>>;
    /// 宿主错误。 / Host error.
    type Error;

    /// 获取原始记录的迭代器。 / Obtain an iterator over original records.
    fn assignments(&self, assignments: &Self::Assignments) -> Result<Self::Iter, Self::Error>;
    /// 使用 `getattr(..., None)` 语义读取键。 /
    /// Read a key using `getattr(..., None)` semantics.
    fn key(
        &self,
        assignment: &Self::Assignment,
        field: ProduceAssignmentKey,
    ) -> Result<Self::Object, Self::Error>;
    /// 使用宿主 `==` 和真值协议比较。 / Compare using host `==` and truth protocols.
    fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 使用 `getattr(..., 0.0)` 语义读取需求。 /
    /// Read demand using `getattr(..., 0.0)` semantics.
    fn demand(&self, assignment: &Self::Assignment) -> Result<Self::Object, Self::Error>;
    /// 创建旧循环的浮点零初值。 / Create the legacy loop's floating-zero initial value.
    fn zero(&self) -> Result<Self::Object, Self::Error>;
    /// 执行 Python `+=` 协议。 / Execute the Python `+=` protocol.
    fn in_place_add(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 使用模块级 `tuple` 名称构造查询结果。 /
    /// Construct the query result through the module-level `tuple` name.
    fn tuple(&self, assignments: Vec<Self::Assignment>) -> Result<Self::Output, Self::Error>;
    /// 映射生成器表达式内部的错误。 / Map errors raised inside a generator expression.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

/// 返回键与查询相等的原始分配记录。 / Return original assignments whose key equals the query.
pub fn assignments_for_key<H: ProduceAggregationQueryHost>(
    host: &H,
    assignments: &H::Assignments,
    field: ProduceAssignmentKey,
    query: &H::Object,
) -> Result<H::Output, H::Error> {
    let mut iterator = host.assignments(assignments)?;
    let mut selected = Vec::new();
    while let Some(item) = iterator.next() {
        let assignment = item?;
        let key = host
            .key(&assignment, field)
            .map_err(|error| host.generator_body_error(error))?;
        let matches = host
            .equal(&key, query)
            .map_err(|error| host.generator_body_error(error))?;
        if matches {
            selected.push(assignment);
        }
    }
    drop(iterator);
    host.tuple(selected)
}

/// 按旧普通循环语义累加一个批次的需求。 /
/// Accumulate one batch's demand using the legacy ordinary-loop semantics.
pub fn total_demand_for_batch<H: ProduceAggregationQueryHost>(
    host: &H,
    assignments: &H::Assignments,
    batch_key: &H::Object,
) -> Result<H::Object, H::Error> {
    let mut total = host.zero()?;
    let mut iterator = host.assignments(assignments)?;
    while let Some(item) = iterator.next() {
        let assignment = item?;
        let key = host.key(&assignment, ProduceAssignmentKey::Batch)?;
        if host.equal(&key, batch_key)? {
            let demand = host.demand(&assignment)?;
            total = host.in_place_add(&total, &demand)?;
        }
    }
    drop(iterator);
    Ok(total)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{
        ProduceAggregationQueryHost, ProduceAssignmentKey, assignments_for_key,
        total_demand_for_batch,
    };

    #[derive(Clone, Debug, PartialEq)]
    struct Assignment {
        item_key: Option<String>,
        batch_key: Option<String>,
        demand: f64,
    }

    struct Host {
        events: Rc<RefCell<Vec<String>>>,
    }

    impl ProduceAggregationQueryHost for Host {
        type Assignments = Vec<Assignment>;
        type Assignment = Assignment;
        type Object = String;
        type Output = Vec<Assignment>;
        type Iter = std::vec::IntoIter<Result<Self::Assignment, Self::Error>>;
        type Error = ();

        fn assignments(&self, assignments: &Self::Assignments) -> Result<Self::Iter, Self::Error> {
            self.events.borrow_mut().push("iterate".into());
            Ok(assignments
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn key(
            &self,
            assignment: &Self::Assignment,
            field: ProduceAssignmentKey,
        ) -> Result<Self::Object, Self::Error> {
            self.events
                .borrow_mut()
                .push(format!("key:{}", field.field()));
            Ok(match field {
                ProduceAssignmentKey::Item => assignment.item_key.clone(),
                ProduceAssignmentKey::Batch => assignment.batch_key.clone(),
            }
            .unwrap_or_default())
        }

        fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error> {
            self.events
                .borrow_mut()
                .push(format!("equal:{left}:{right}"));
            Ok(left == right)
        }

        fn demand(&self, assignment: &Self::Assignment) -> Result<Self::Object, Self::Error> {
            self.events.borrow_mut().push("demand".into());
            Ok(assignment.demand.to_string())
        }

        fn zero(&self) -> Result<Self::Object, Self::Error> {
            self.events.borrow_mut().push("zero".into());
            Ok("0".into())
        }

        fn in_place_add(
            &self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.events
                .borrow_mut()
                .push(format!("iadd:{left}:{right}"));
            Ok(format!(
                "{}",
                left.parse::<f64>().unwrap() + right.parse::<f64>().unwrap()
            ))
        }

        fn tuple(&self, assignments: Vec<Self::Assignment>) -> Result<Self::Output, Self::Error> {
            self.events.borrow_mut().push("tuple".into());
            Ok(assignments)
        }
    }

    fn assignment(item_key: Option<&str>, batch_key: Option<&str>, demand: f64) -> Assignment {
        Assignment {
            item_key: item_key.map(str::to_owned),
            batch_key: batch_key.map(str::to_owned),
            demand,
        }
    }

    #[test]
    fn assignment_queries_preserve_order_and_use_host_equality() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let host = Host {
            events: Rc::clone(&events),
        };
        let assignments = vec![
            assignment(Some("i"), Some("b0"), 1.0),
            assignment(Some("other"), Some("b"), 2.0),
            assignment(Some("i"), Some("b"), 3.0),
        ];

        let selected = assignments_for_key(
            &host,
            &assignments,
            ProduceAssignmentKey::Item,
            &"i".to_owned(),
        )
        .unwrap();

        assert_eq!(selected, [assignments[0].clone(), assignments[2].clone()]);
        assert_eq!(
            events.borrow().clone(),
            [
                "iterate",
                "key:item_key",
                "equal:i:i",
                "key:item_key",
                "equal:other:i",
                "key:item_key",
                "equal:i:i",
                "tuple",
            ]
        );
    }

    #[test]
    fn total_demand_reads_and_adds_only_matching_batches() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let host = Host {
            events: Rc::clone(&events),
        };
        let assignments = vec![
            assignment(None, Some("b"), 1.0),
            assignment(None, Some("other"), 2.0),
            assignment(None, Some("b"), 3.0),
        ];

        assert_eq!(
            total_demand_for_batch(&host, &assignments, &"b".to_owned()).unwrap(),
            "4"
        );
        assert_eq!(
            events.borrow().clone(),
            [
                "zero",
                "iterate",
                "key:batch_key",
                "equal:b:b",
                "demand",
                "iadd:0:1",
                "key:batch_key",
                "equal:other:b",
                "key:batch_key",
                "equal:b:b",
                "demand",
                "iadd:1:3",
            ]
        );
    }
}
