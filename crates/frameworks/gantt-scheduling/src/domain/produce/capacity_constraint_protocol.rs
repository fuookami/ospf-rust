//! 生产容量约束的宿主对象协议。 / Host-object protocols for produce-capacity constraints.
//!
//! Rust 控制容量/需求遍历、字段读取顺序、窗口判定、短路、批次分组和结果装配。
//! Python 只提供原始对象、属性与映射协议、比较、数值运算及结果容器。
//! Rust owns capacity/demand traversal, field-read order, window tests, short-circuiting,
//! batch grouping and result assembly. Python only supplies original objects, attribute and
//! mapping protocols, comparisons, numeric operations and result containers.

/// 物料项容量记录的读取字段。 / Field read from an item-capacity record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceCapacityField {
    /// 生产单元键。 / Production-unit key.
    Key,
    /// 时间窗口起始。 / Time-window start.
    Start,
    /// 时间窗口结束。 / Time-window end.
    End,
    /// 最大容量。 / Maximum capacity.
    Maximum,
}

impl ProduceCapacityField {
    /// 返回旧 Python 实现读取的属性名。 / Return the attribute name read by legacy Python.
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::Key => "produce_key",
            Self::Start => "time_window_start",
            Self::End => "time_window_end",
            Self::Maximum => "max_capacity",
        }
    }
}

/// 需求记录的读取字段。 / Field read from a demand record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceDemandField {
    /// 生产单元键。 / Production-unit key.
    Key,
    /// 时间窗口起始。 / Time-window start.
    Start,
    /// 时间窗口结束。 / Time-window end.
    End,
    /// 需求量。 / Demand amount.
    Amount,
}

impl ProduceDemandField {
    /// 返回旧 Python 实现读取的属性名。 / Return the attribute name read by legacy Python.
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::Key => "produce_key",
            Self::Start => "time_window_start",
            Self::End => "time_window_end",
            Self::Amount => "demand_amount",
        }
    }
}

/// 容量约束结果中的宿主对象快照。 / Host-object snapshot in a capacity constraint result.
#[derive(Clone, Debug, PartialEq)]
pub struct HostProduceCapacityRecord<Object> {
    /// 物料项或批次键。 / Item or batch key.
    pub key: Object,
    /// 时间窗口起始。 / Time-window start.
    pub time_window_start: Object,
    /// 时间窗口结束。 / Time-window end.
    pub time_window_end: Object,
    /// 最大容量。 / Maximum capacity.
    pub max_capacity: Object,
    /// 已使用容量。 / Used capacity.
    pub used_capacity: Object,
}

/// 物料项容量构建和窗口查询所需的宿主协议。 /
/// Host protocol for item-capacity construction and overlap queries.
pub trait ProduceCapacityConstraintHost {
    /// 原始容量集合。 / Original capacity collection.
    type Capacities;
    /// 原始容量记录。 / Original capacity record.
    type Capacity;
    /// 原始需求集合。 / Original demand collection.
    type Demands;
    /// 原始需求记录。 / Original demand record.
    type Demand;
    /// 原始字段值和汇总值。 / Original field and aggregate values.
    type Object;
    /// 由模块级 `tuple` 构造的需求容器。 / Demand container built through module-level `tuple`.
    type DemandCollection;
    /// 容量集合的惰性迭代器。 / Lazy capacity iterator.
    type CapacityIter: Iterator<Item = Result<Self::Capacity, Self::Error>>;
    /// 需求集合的惰性迭代器。 / Lazy demand iterator.
    type DemandIter: Iterator<Item = Result<Self::Demand, Self::Error>>;
    /// 宿主错误。 / Host error.
    type Error;

    /// 获取容量迭代器。 / Obtain a capacity iterator.
    fn capacities(&self, capacities: &Self::Capacities) -> Result<Self::CapacityIter, Self::Error>;
    /// 获取需求迭代器。 / Obtain a demand iterator.
    fn demands(&self, demands: &Self::Demands) -> Result<Self::DemandIter, Self::Error>;
    /// 读取容量字段。 / Read a capacity field.
    fn capacity_field(
        &self,
        capacity: &Self::Capacity,
        field: ProduceCapacityField,
    ) -> Result<Self::Object, Self::Error>;
    /// 读取需求字段。 / Read a demand field.
    fn demand_field(
        &self,
        demand: &Self::Demand,
        field: ProduceDemandField,
    ) -> Result<Self::Object, Self::Error>;
    /// 使用宿主 `==` 与真值协议比较。 / Compare using host `==` and truth protocols.
    fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 使用宿主 `<` 与真值协议比较。 / Compare using host `<` and truth protocols.
    fn less_than(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 使用宿主 `>` 与真值协议比较。 / Compare using host `>` and truth protocols.
    fn greater_than(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 通过模块级 `tuple` 构造需求容器。 / Build a demand container through module-level `tuple`.
    fn demand_tuple(
        &self,
        demands: Vec<Self::Demand>,
    ) -> Result<Self::DemandCollection, Self::Error>;
    /// 通过模块级 `sum` 汇总需求。 / Aggregate demand through module-level `sum`.
    fn sum_demands(&self, demands: &Self::DemandCollection) -> Result<Self::Object, Self::Error>;
    /// 映射生成器表达式内部的错误。 / Map errors raised inside a generator expression.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

fn overlapping_demands_from_iter<H: ProduceCapacityConstraintHost>(
    host: &H,
    capacity: &H::Capacity,
    demands: &H::Demands,
) -> Result<Vec<H::Demand>, H::Error> {
    let mut iterator = host.demands(demands)?;
    let mut overlapping = Vec::new();
    while let Some(item) = iterator.next() {
        let demand = item?;

        let demand_key = host
            .demand_field(&demand, ProduceDemandField::Key)
            .map_err(|error| host.generator_body_error(error))?;
        let capacity_key = host
            .capacity_field(capacity, ProduceCapacityField::Key)
            .map_err(|error| host.generator_body_error(error))?;
        let same_key = host
            .equal(&demand_key, &capacity_key)
            .map_err(|error| host.generator_body_error(error))?;
        if !same_key {
            continue;
        }

        let demand_start = host
            .demand_field(&demand, ProduceDemandField::Start)
            .map_err(|error| host.generator_body_error(error))?;
        let capacity_end = host
            .capacity_field(capacity, ProduceCapacityField::End)
            .map_err(|error| host.generator_body_error(error))?;
        let starts_before_end = host
            .less_than(&demand_start, &capacity_end)
            .map_err(|error| host.generator_body_error(error))?;
        if !starts_before_end {
            continue;
        }

        let demand_end = host
            .demand_field(&demand, ProduceDemandField::End)
            .map_err(|error| host.generator_body_error(error))?;
        let capacity_start = host
            .capacity_field(capacity, ProduceCapacityField::Start)
            .map_err(|error| host.generator_body_error(error))?;
        let ends_after_start = host
            .greater_than(&demand_end, &capacity_start)
            .map_err(|error| host.generator_body_error(error))?;
        if ends_after_start {
            overlapping.push(demand);
        }
    }
    Ok(overlapping)
}

/// 返回与容量窗口重叠的原始需求。 / Return original demands overlapping a capacity window.
pub fn overlapping_demands<H: ProduceCapacityConstraintHost>(
    host: &H,
    capacity: &H::Capacity,
    demands: &H::Demands,
) -> Result<H::DemandCollection, H::Error> {
    host.demand_tuple(overlapping_demands_from_iter(host, capacity, demands)?)
}

/// 构建物料项容量约束。 / Build item-level capacity constraints.
pub fn capacity_constraints<H: ProduceCapacityConstraintHost>(
    host: &H,
    capacities: &H::Capacities,
    demands: &H::Demands,
) -> Result<Vec<HostProduceCapacityRecord<H::Object>>, H::Error> {
    let mut capacity_iterator = host.capacities(capacities)?;
    let mut constraints = Vec::new();
    while let Some(item) = capacity_iterator.next() {
        let capacity = item?;
        let overlapping = overlapping_demands_from_iter(host, &capacity, demands)?;
        let demand_collection = host.demand_tuple(overlapping)?;
        let used_capacity = host
            .sum_demands(&demand_collection)
            .map_err(|error| host.generator_body_error(error))?;
        drop(demand_collection);

        constraints.push(HostProduceCapacityRecord {
            key: host.capacity_field(&capacity, ProduceCapacityField::Key)?,
            time_window_start: host.capacity_field(&capacity, ProduceCapacityField::Start)?,
            time_window_end: host.capacity_field(&capacity, ProduceCapacityField::End)?,
            max_capacity: host.capacity_field(&capacity, ProduceCapacityField::Maximum)?,
            used_capacity,
        });
    }
    Ok(constraints)
}

/// 批次容量记录的读取字段。 / Field read from a batch-capacity record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceBatchCapacityField {
    /// 批次键。 / Batch key.
    Key,
    /// 时间窗口起始。 / Time-window start.
    Start,
    /// 时间窗口结束。 / Time-window end.
    End,
    /// 最大容量。 / Maximum capacity.
    Maximum,
}

impl ProduceBatchCapacityField {
    /// 返回旧 Python 实现读取的属性名。 / Return the attribute name read by legacy Python.
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::Key => "batch_key",
            Self::Start => "time_window_start",
            Self::End => "time_window_end",
            Self::Maximum => "max_capacity",
        }
    }
}

/// 分配记录中用于批次汇总的字段。 / Assignment fields used by batch aggregation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceBatchAssignmentField {
    /// 批次键。 / Batch key.
    Key,
    /// 需求。 / Demand.
    Demand,
}

impl ProduceBatchAssignmentField {
    /// 返回旧 Python `getattr` 读取的属性名。 / Return the `getattr` name read by legacy Python.
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::Key => "batch_key",
            Self::Demand => "demand",
        }
    }
}

/// 批次容量构建所需的宿主协议。 / Host protocol required by batch-capacity construction.
pub trait ProduceBatchCapacityConstraintHost {
    /// 原始聚合对象。 / Original aggregation object.
    type Aggregation;
    /// 原始分配集合。 / Original assignment collection.
    type Assignments;
    /// 原始分配记录。 / Original assignment record.
    type Assignment;
    /// 原始批次容量集合。 / Original batch-capacity collection.
    type Capacities;
    /// 原始批次容量记录。 / Original batch-capacity record.
    type Capacity;
    /// 原始键、需求、容量和汇总值。 / Original keys, demands, capacities and totals.
    type Object;
    /// 使用宿主哈希与相等协议的批次汇总容器。 / Batch totals using host hashing and equality.
    type Totals;
    /// 分配集合的惰性迭代器。 / Lazy assignment iterator.
    type AssignmentIter: Iterator<Item = Result<Self::Assignment, Self::Error>>;
    /// 容量集合的惰性迭代器。 / Lazy capacity iterator.
    type CapacityIter: Iterator<Item = Result<Self::Capacity, Self::Error>>;
    /// 宿主错误。 / Host error.
    type Error;

    /// 获取分配迭代器。 / Obtain an assignment iterator.
    fn assignments(
        &self,
        assignments: &Self::Assignments,
    ) -> Result<Self::AssignmentIter, Self::Error>;
    /// 获取批次容量迭代器。 / Obtain a batch-capacity iterator.
    fn batch_capacities(
        &self,
        capacities: &Self::Capacities,
    ) -> Result<Self::CapacityIter, Self::Error>;
    /// 使用旧 `getattr` 默认值读取分配字段。 / Read an assignment field with the legacy defaults.
    fn assignment_field(
        &self,
        assignment: &Self::Assignment,
        field: ProduceBatchAssignmentField,
    ) -> Result<Self::Object, Self::Error>;
    /// 判断宿主空值。 / Test the host null value.
    fn is_none(&self, value: &Self::Object) -> bool;
    /// 创建空批次汇总容器。 / Create an empty batch-total container.
    fn empty_totals(&self) -> Result<Self::Totals, Self::Error>;
    /// 查询汇总值，缺失时返回给定默认值。 / Look up a total, returning the supplied default.
    fn total_or_default(
        &self,
        totals: &Self::Totals,
        key: &Self::Object,
        default: Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 写入汇总值。 / Store a total.
    fn insert_total(
        &self,
        totals: &mut Self::Totals,
        key: &Self::Object,
        value: Self::Object,
    ) -> Result<(), Self::Error>;
    /// 创建旧循环的浮点零默认值。 / Create the legacy loop's floating-zero default.
    fn zero(&self) -> Result<Self::Object, Self::Error>;
    /// 使用宿主 `+` 协议执行加法。 / Add using the host `+` protocol.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 读取批次容量字段。 / Read a batch-capacity field.
    fn capacity_field(
        &self,
        capacity: &Self::Capacity,
        field: ProduceBatchCapacityField,
    ) -> Result<Self::Object, Self::Error>;
    /// 调用聚合的单批次总需求方法。 / Call the aggregation's per-batch demand method.
    fn total_demand_for_batch(
        &self,
        aggregation: &Self::Aggregation,
        batch_key: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 构建批次容量约束。 / Build batch-capacity constraints.
pub fn batch_capacity_constraints<H: ProduceBatchCapacityConstraintHost>(
    host: &H,
    aggregation: &H::Aggregation,
    capacities: &H::Capacities,
    assignments: Option<&H::Assignments>,
) -> Result<Vec<HostProduceCapacityRecord<H::Object>>, H::Error> {
    let mut totals = match assignments {
        Some(_) => Some(host.empty_totals()?),
        None => None,
    };

    if let Some(assignments) = assignments {
        let mut iterator = host.assignments(assignments)?;
        while let Some(item) = iterator.next() {
            let assignment = item?;
            let key = host.assignment_field(&assignment, ProduceBatchAssignmentField::Key)?;
            if host.is_none(&key) {
                continue;
            }
            let totals = totals
                .as_mut()
                .expect("assignment totals exist whenever assignments exist");
            let previous = host.total_or_default(totals, &key, host.zero()?)?;
            let demand = host.assignment_field(&assignment, ProduceBatchAssignmentField::Demand)?;
            let combined = host.add(&previous, &demand)?;
            host.insert_total(totals, &key, combined)?;
        }
    }

    let mut capacity_iterator = host.batch_capacities(capacities)?;
    let mut constraints = Vec::new();
    while let Some(item) = capacity_iterator.next() {
        let capacity = item?;
        let query_key = host.capacity_field(&capacity, ProduceBatchCapacityField::Key)?;
        let used_capacity = match totals.as_ref() {
            Some(totals) => host.total_or_default(totals, &query_key, host.zero()?)?,
            None => host.total_demand_for_batch(aggregation, &query_key)?,
        };
        drop(query_key);

        constraints.push(HostProduceCapacityRecord {
            key: host.capacity_field(&capacity, ProduceBatchCapacityField::Key)?,
            time_window_start: host.capacity_field(&capacity, ProduceBatchCapacityField::Start)?,
            time_window_end: host.capacity_field(&capacity, ProduceBatchCapacityField::End)?,
            max_capacity: host.capacity_field(&capacity, ProduceBatchCapacityField::Maximum)?,
            used_capacity,
        });
    }
    Ok(constraints)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::{
        HostProduceCapacityRecord, ProduceBatchAssignmentField, ProduceBatchCapacityConstraintHost,
        ProduceBatchCapacityField, ProduceCapacityConstraintHost, ProduceCapacityField,
        ProduceDemandField, batch_capacity_constraints, capacity_constraints, overlapping_demands,
    };

    #[derive(Clone)]
    struct Capacity {
        key: &'static str,
        start: f64,
        end: f64,
        maximum: f64,
    }

    #[derive(Clone)]
    struct Demand {
        key: &'static str,
        start: f64,
        end: f64,
        amount: f64,
    }

    #[derive(Clone)]
    struct Assignment {
        key: Option<&'static str>,
        demand: f64,
    }

    struct ItemHost {
        events: RefCell<Vec<String>>,
    }

    impl ProduceCapacityConstraintHost for ItemHost {
        type Capacities = Vec<Capacity>;
        type Capacity = Capacity;
        type Demands = Vec<Demand>;
        type Demand = Demand;
        type Object = String;
        type DemandCollection = Vec<Demand>;
        type CapacityIter = std::vec::IntoIter<Result<Capacity, ()>>;
        type DemandIter = std::vec::IntoIter<Result<Demand, ()>>;
        type Error = ();

        fn capacities(&self, capacities: &Vec<Capacity>) -> Result<Self::CapacityIter, ()> {
            Ok(capacities
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn demands(&self, demands: &Vec<Demand>) -> Result<Self::DemandIter, ()> {
            Ok(demands
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn capacity_field(
            &self,
            capacity: &Capacity,
            field: ProduceCapacityField,
        ) -> Result<String, ()> {
            self.events
                .borrow_mut()
                .push(format!("capacity:{}", field.attribute()));
            Ok(match field {
                ProduceCapacityField::Key => capacity.key,
                ProduceCapacityField::Start => {
                    return Ok(capacity.start.to_string());
                }
                ProduceCapacityField::End => return Ok(capacity.end.to_string()),
                ProduceCapacityField::Maximum => {
                    return Ok(capacity.maximum.to_string());
                }
            }
            .to_owned())
        }

        fn demand_field(&self, demand: &Demand, field: ProduceDemandField) -> Result<String, ()> {
            self.events
                .borrow_mut()
                .push(format!("demand:{}", field.attribute()));
            Ok(match field {
                ProduceDemandField::Key => demand.key.to_owned(),
                ProduceDemandField::Start => demand.start.to_string(),
                ProduceDemandField::End => demand.end.to_string(),
                ProduceDemandField::Amount => demand.amount.to_string(),
            })
        }

        fn equal(&self, left: &String, right: &String) -> Result<bool, ()> {
            self.events.borrow_mut().push("equal".into());
            Ok(left == right)
        }

        fn less_than(&self, left: &String, right: &String) -> Result<bool, ()> {
            self.events.borrow_mut().push("less".into());
            Ok(left.parse::<f64>().unwrap() < right.parse::<f64>().unwrap())
        }

        fn greater_than(&self, left: &String, right: &String) -> Result<bool, ()> {
            self.events.borrow_mut().push("greater".into());
            Ok(left.parse::<f64>().unwrap() > right.parse::<f64>().unwrap())
        }

        fn demand_tuple(&self, demands: Vec<Demand>) -> Result<Vec<Demand>, ()> {
            self.events.borrow_mut().push("tuple".into());
            Ok(demands)
        }

        fn sum_demands(&self, demands: &Vec<Demand>) -> Result<String, ()> {
            self.events.borrow_mut().push("sum".into());
            let mut total = 0.0;
            for demand in demands {
                self.events.borrow_mut().push("demand:demand_amount".into());
                total += demand.amount;
            }
            Ok(total.to_string())
        }
    }

    struct BatchHost {
        events: RefCell<Vec<String>>,
    }

    impl ProduceBatchCapacityConstraintHost for BatchHost {
        type Aggregation = Vec<Assignment>;
        type Assignments = Vec<Assignment>;
        type Assignment = Assignment;
        type Capacities = Vec<Capacity>;
        type Capacity = Capacity;
        type Object = String;
        type Totals = HashMap<String, String>;
        type AssignmentIter = std::vec::IntoIter<Result<Assignment, ()>>;
        type CapacityIter = std::vec::IntoIter<Result<Capacity, ()>>;
        type Error = ();

        fn assignments(&self, assignments: &Vec<Assignment>) -> Result<Self::AssignmentIter, ()> {
            Ok(assignments
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn batch_capacities(&self, capacities: &Vec<Capacity>) -> Result<Self::CapacityIter, ()> {
            Ok(capacities
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn assignment_field(
            &self,
            assignment: &Assignment,
            field: ProduceBatchAssignmentField,
        ) -> Result<String, ()> {
            self.events
                .borrow_mut()
                .push(format!("assignment:{}", field.attribute()));
            Ok(match field {
                ProduceBatchAssignmentField::Key => assignment.key.unwrap_or_default().to_owned(),
                ProduceBatchAssignmentField::Demand => assignment.demand.to_string(),
            })
        }

        fn is_none(&self, value: &String) -> bool {
            value.is_empty()
        }

        fn empty_totals(&self) -> Result<HashMap<String, String>, ()> {
            Ok(HashMap::new())
        }

        fn total_or_default(
            &self,
            totals: &HashMap<String, String>,
            key: &String,
            default: String,
        ) -> Result<String, ()> {
            Ok(totals.get(key).cloned().unwrap_or(default))
        }

        fn insert_total(
            &self,
            totals: &mut HashMap<String, String>,
            key: &String,
            value: String,
        ) -> Result<(), ()> {
            totals.insert(key.clone(), value);
            Ok(())
        }

        fn zero(&self) -> Result<String, ()> {
            Ok("0".into())
        }

        fn add(&self, left: &String, right: &String) -> Result<String, ()> {
            self.events.borrow_mut().push("add".into());
            Ok((left.parse::<f64>().unwrap() + right.parse::<f64>().unwrap()).to_string())
        }

        fn capacity_field(
            &self,
            capacity: &Capacity,
            field: ProduceBatchCapacityField,
        ) -> Result<String, ()> {
            self.events
                .borrow_mut()
                .push(format!("capacity:{}", field.attribute()));
            Ok(match field {
                ProduceBatchCapacityField::Key => capacity.key.to_owned(),
                ProduceBatchCapacityField::Start => capacity.start.to_string(),
                ProduceBatchCapacityField::End => capacity.end.to_string(),
                ProduceBatchCapacityField::Maximum => capacity.maximum.to_string(),
            })
        }

        fn total_demand_for_batch(
            &self,
            aggregation: &Vec<Assignment>,
            batch_key: &String,
        ) -> Result<String, ()> {
            self.events.borrow_mut().push("fallback".into());
            let total = aggregation
                .iter()
                .filter(|assignment| assignment.key == Some(batch_key.as_str()))
                .map(|assignment| assignment.demand)
                .sum::<f64>();
            Ok(total.to_string())
        }
    }

    #[test]
    fn item_constraints_keep_field_order_short_circuit_and_sum_protocol() {
        let host = ItemHost {
            events: RefCell::new(Vec::new()),
        };
        let capacities = vec![Capacity {
            key: "p".into(),
            start: 5.0,
            end: 15.0,
            maximum: 10.0,
        }];
        let demands = vec![
            Demand {
                key: "other".into(),
                start: 0.0,
                end: 6.0,
                amount: 9.0,
            },
            Demand {
                key: "p".into(),
                start: 15.0,
                end: 20.0,
                amount: 8.0,
            },
            Demand {
                key: "p".into(),
                start: 0.0,
                end: 6.0,
                amount: 1.5,
            },
        ];

        let result = capacity_constraints(&host, &capacities, &demands).unwrap();

        assert_eq!(
            result,
            vec![HostProduceCapacityRecord {
                key: "p".into(),
                time_window_start: "5".into(),
                time_window_end: "15".into(),
                max_capacity: "10".into(),
                used_capacity: "1.5".into(),
            }]
        );
        assert_eq!(
            host.events.into_inner(),
            [
                "demand:produce_key",
                "capacity:produce_key",
                "equal",
                "demand:produce_key",
                "capacity:produce_key",
                "equal",
                "demand:time_window_start",
                "capacity:time_window_end",
                "less",
                "demand:produce_key",
                "capacity:produce_key",
                "equal",
                "demand:time_window_start",
                "capacity:time_window_end",
                "less",
                "demand:time_window_end",
                "capacity:time_window_start",
                "greater",
                "tuple",
                "sum",
                "demand:demand_amount",
                "capacity:produce_key",
                "capacity:time_window_start",
                "capacity:time_window_end",
                "capacity:max_capacity",
            ]
        );
    }

    #[test]
    fn overlap_queries_return_original_demands_through_tuple_protocol() {
        let host = ItemHost {
            events: RefCell::new(Vec::new()),
        };
        let capacity = Capacity {
            key: "p".into(),
            start: 0.0,
            end: 10.0,
            maximum: 10.0,
        };
        let demands = vec![
            Demand {
                key: "p".into(),
                start: 1.0,
                end: 2.0,
                amount: 1.0,
            },
            Demand {
                key: "p".into(),
                start: 10.0,
                end: 20.0,
                amount: 2.0,
            },
        ];

        let selected = overlapping_demands(&host, &capacity, &demands).unwrap();

        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].amount, 1.0);
        assert!(host.events.borrow().iter().any(|event| event == "tuple"));
    }

    #[test]
    fn batch_constraints_group_in_assignment_order_and_reread_capacity_key() {
        let host = BatchHost {
            events: RefCell::new(Vec::new()),
        };
        let assignments = vec![
            Assignment {
                key: Some("b"),
                demand: 1.0,
            },
            Assignment {
                key: None,
                demand: 99.0,
            },
            Assignment {
                key: Some("b"),
                demand: 2.0,
            },
        ];
        let capacities = vec![Capacity {
            key: "b".into(),
            start: 0.0,
            end: 1.0,
            maximum: 10.0,
        }];

        let result =
            batch_capacity_constraints(&host, &assignments, &capacities, Some(&assignments))
                .unwrap();

        assert_eq!(result[0].used_capacity, "3");
        assert_eq!(
            host.events.into_inner(),
            [
                "assignment:batch_key",
                "assignment:demand",
                "add",
                "assignment:batch_key",
                "assignment:batch_key",
                "assignment:demand",
                "add",
                "capacity:batch_key",
                "capacity:batch_key",
                "capacity:time_window_start",
                "capacity:time_window_end",
                "capacity:max_capacity",
            ]
        );
    }

    #[test]
    fn batch_constraints_use_aggregation_fallback_without_assignments() {
        let host = BatchHost {
            events: RefCell::new(Vec::new()),
        };
        let assignments = vec![Assignment {
            key: Some("b"),
            demand: 7.0,
        }];
        let capacities = vec![Capacity {
            key: "b".into(),
            start: 0.0,
            end: 1.0,
            maximum: 10.0,
        }];

        let result = batch_capacity_constraints(&host, &assignments, &capacities, None).unwrap();

        assert_eq!(result[0].used_capacity, "7");
        assert!(host.events.borrow().iter().any(|event| event == "fallback"));
    }
}
