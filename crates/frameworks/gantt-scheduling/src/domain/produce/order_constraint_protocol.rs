//! 生产顺序约束的宿主对象协议。 / Host-object protocols for produce-order constraints.
//!
//! Rust 控制排序对遍历、分配查询、`max`/`min` 决策、批次聚合、容差比较和结果装配。
//! Python 只提供原始对象、属性、映射、比较与数值运算协议。
//! Rust owns order-pair traversal, assignment lookup, `max`/`min` decisions, batch
//! aggregation, tolerance comparison and result assembly. Python only supplies original
//! objects and attribute, mapping, comparison and numeric-operation protocols.

/// 顺序约束的物料项级或批次级。 / Item or batch level of an order constraint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceOrderLevel {
    /// 物料项级。 / Item level.
    Item,
    /// 批次级。 / Batch level.
    Batch,
}

/// 排序对中读取的字段。 / Field read from an order pair.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceOrderPairField {
    /// 前序键。 / Predecessor key.
    Predecessor,
    /// 后序键。 / Successor key.
    Successor,
}

impl ProduceOrderPairField {
    /// 返回旧实现读取的属性名。 / Return the attribute name read by the legacy implementation.
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::Predecessor => "predecessor_key",
            Self::Successor => "successor_key",
        }
    }
}

/// 分配记录中读取的字段。 / Field read from an assignment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceOrderAssignmentField {
    /// 物料项键。 / Item key.
    ItemKey,
    /// 批次键。 / Batch key.
    BatchKey,
    /// 开始时间。 / Start time.
    StartTime,
    /// 结束时间。 / End time.
    EndTime,
}

impl ProduceOrderAssignmentField {
    /// 返回属性名。 / Return the attribute name.
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::ItemKey => "item_key",
            Self::BatchKey => "batch_key",
            Self::StartTime => "start_time",
            Self::EndTime => "end_time",
        }
    }
}

/// `max` 或 `min` 决策。 / Maximum or minimum decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceOrderExtreme {
    /// Python `max`。 / Python `max`.
    Maximum,
    /// Python `min`。 / Python `min`.
    Minimum,
}

impl ProduceOrderExtreme {
    /// 返回旧模块中的全局名称。 / Return the global name used by the legacy module.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Maximum => "max",
            Self::Minimum => "min",
        }
    }
}

/// 顺序约束结果的宿主对象快照。 / Host-object snapshot of an order-constraint result.
#[derive(Clone, Debug, PartialEq)]
pub struct HostProduceOrderRecord<Object> {
    /// 前序键。 / Predecessor key.
    pub predecessor_key: Object,
    /// 后序键。 / Successor key.
    pub successor_key: Object,
    /// 排序是否满足。 / Whether the order is satisfied.
    pub is_satisfied: bool,
    /// 前序结束时间。 / Predecessor end time.
    pub predecessor_end: Object,
    /// 后序开始时间。 / Successor start time.
    pub successor_start: Object,
}

/// 顺序约束构建所需的宿主协议。 / Host protocol required by order-constraint construction.
pub trait ProduceOrderConstraintHost {
    /// 原始聚合对象。 / Original aggregation object.
    type Aggregation;
    /// 原始排序对集合。 / Original order-pair collection.
    type Pairs;
    /// 原始排序对。 / Original order pair.
    type Pair;
    /// 原始分配集合。 / Original assignment collection.
    type Assignments;
    /// 原始分配记录。 / Original assignment record.
    type Assignment;
    /// 原始键、时间和数值。 / Original keys, times and values.
    type Object: Clone;
    /// 使用宿主哈希与相等协议的批次极值容器。 / Batch extremes using host hash and equality.
    type Totals;
    /// 排序对的惰性迭代器。 / Lazy order-pair iterator.
    type PairIter: Iterator<Item = Result<Self::Pair, Self::Error>>;
    /// 分配的惰性迭代器。 / Lazy assignment iterator.
    type AssignmentIter: Iterator<Item = Result<Self::Assignment, Self::Error>>;
    /// 宿主错误。 / Host error.
    type Error;

    /// 从聚合读取物料项级或批次级排序对。 / Read order pairs from an aggregation.
    fn order_pairs(
        &self,
        aggregation: &Self::Aggregation,
        level: ProduceOrderLevel,
    ) -> Result<Self::Pairs, Self::Error>;
    /// 获取排序对迭代器。 / Obtain an order-pair iterator.
    fn pairs(&self, pairs: &Self::Pairs) -> Result<Self::PairIter, Self::Error>;
    /// 读取排序对字段。 / Read an order-pair field.
    fn pair_field(
        &self,
        pair: &Self::Pair,
        field: ProduceOrderPairField,
    ) -> Result<Self::Object, Self::Error>;
    /// 按旧 `getattr(..., None)` 读取聚合全部分配。 / Read all assignments with the legacy default.
    fn aggregation_assignments(
        &self,
        aggregation: &Self::Aggregation,
    ) -> Result<Option<Self::Assignments>, Self::Error>;
    /// 调用聚合的物料项分配查询。 / Call the aggregation's item-assignment lookup.
    fn assignments_for_item(
        &self,
        aggregation: &Self::Aggregation,
        key: &Self::Object,
    ) -> Result<Self::Assignments, Self::Error>;
    /// 调用聚合的批次分配查询。 / Call the aggregation's batch-assignment lookup.
    fn assignments_for_batch(
        &self,
        aggregation: &Self::Aggregation,
        key: &Self::Object,
    ) -> Result<Self::Assignments, Self::Error>;
    /// 获取分配迭代器。 / Obtain an assignment iterator.
    fn assignments(
        &self,
        assignments: &Self::Assignments,
    ) -> Result<Self::AssignmentIter, Self::Error>;
    /// 读取分配字段；`defaulted` 表示旧批次路径是否使用 `getattr` 默认值。
    /// Read an assignment field; `defaulted` selects the legacy batch `getattr` defaults.
    fn assignment_field(
        &self,
        assignment: &Self::Assignment,
        field: ProduceOrderAssignmentField,
        defaulted: bool,
    ) -> Result<Self::Object, Self::Error>;
    /// 判断宿主空值。 / Test the host null value.
    fn is_none(&self, value: &Self::Object) -> bool;
    /// 创建空批次极值容器。 / Create an empty batch-extreme container.
    fn empty_totals(&self) -> Result<Self::Totals, Self::Error>;
    /// 判断容器是否包含键。 / Test whether a container contains a key.
    fn contains_total(
        &self,
        totals: &Self::Totals,
        key: &Self::Object,
    ) -> Result<bool, Self::Error>;
    /// 按宿主相等协议读取已有值。 / Read an existing value using host equality.
    fn total(&self, totals: &Self::Totals, key: &Self::Object)
    -> Result<Self::Object, Self::Error>;
    /// 写入批次极值。 / Store a batch extreme.
    fn insert_total(
        &self,
        totals: &mut Self::Totals,
        key: &Self::Object,
        value: Self::Object,
    ) -> Result<(), Self::Error>;
    /// 构造旧空侧默认零。 / Construct the legacy empty-side zero.
    fn zero(&self) -> Result<Self::Object, Self::Error>;
    /// 构造旧空侧默认正无穷。 / Construct the legacy empty-side positive infinity.
    fn positive_infinity(&self) -> Result<Self::Object, Self::Error>;
    /// 构造旧容差。 / Construct the legacy tolerance.
    fn tolerance(&self) -> Result<Self::Object, Self::Error>;
    /// 使用宿主 `>` 与真值协议比较。 / Compare using host `>` and truth protocols.
    fn greater_than(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 使用宿主 `<` 与真值协议比较。 / Compare using host `<` and truth protocols.
    fn less_than(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 使用宿主 `<=` 与真值协议比较。 / Compare using host `<=` and truth protocols.
    fn less_equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 使用宿主 `+` 协议运算。 / Add using the host `+` protocol.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 判断模块级 `max`/`min` 是否仍是内建函数。 / Test whether the module-level extreme is built-in.
    fn extreme_is_builtin(&self, extreme: ProduceOrderExtreme) -> Result<bool, Self::Error>;
    /// 调用被覆盖的模块级 `max`/`min`。 / Call an overridden module-level extreme.
    fn custom_extreme(
        &self,
        extreme: ProduceOrderExtreme,
        assignments: &Self::Assignments,
        field: ProduceOrderAssignmentField,
        default: Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 映射生成器表达式内部的错误。 / Map errors raised inside a generator expression.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

fn extreme<H: ProduceOrderConstraintHost>(
    host: &H,
    assignments: &H::Assignments,
    field: ProduceOrderAssignmentField,
    kind: ProduceOrderExtreme,
    default: H::Object,
) -> Result<H::Object, H::Error> {
    if !host.extreme_is_builtin(kind)? {
        return host.custom_extreme(kind, assignments, field, default);
    }

    let mut iterator = host.assignments(assignments)?;
    let mut current = None;
    while let Some(item) = iterator.next() {
        let assignment = item?;
        let value = host
            .assignment_field(&assignment, field, false)
            .map_err(|error| host.generator_body_error(error))?;
        match current.as_ref() {
            None => current = Some(value),
            Some(previous) => {
                let replace = match kind {
                    ProduceOrderExtreme::Maximum => host.greater_than(&value, previous)?,
                    ProduceOrderExtreme::Minimum => host.less_than(&value, previous)?,
                };
                if replace {
                    current = Some(value);
                }
            }
        }
    }
    Ok(current.unwrap_or(default))
}

fn order_record<H: ProduceOrderConstraintHost>(
    host: &H,
    pair: &H::Pair,
    predecessor_end: &H::Object,
    successor_start: &H::Object,
) -> Result<HostProduceOrderRecord<H::Object>, H::Error> {
    let tolerance = host.tolerance()?;
    let latest_allowed_start = host.add(successor_start, &tolerance)?;
    let is_satisfied = host.less_equal(predecessor_end, &latest_allowed_start)?;
    let predecessor_key = host.pair_field(pair, ProduceOrderPairField::Predecessor)?;
    let successor_key = host.pair_field(pair, ProduceOrderPairField::Successor)?;
    Ok(HostProduceOrderRecord {
        predecessor_key,
        successor_key,
        is_satisfied,
        predecessor_end: predecessor_end.clone(),
        successor_start: successor_start.clone(),
    })
}

/// 构建物料项级顺序约束。 / Build item-level order constraints.
pub fn item_order_constraints<H: ProduceOrderConstraintHost>(
    host: &H,
    aggregation: &H::Aggregation,
) -> Result<Vec<HostProduceOrderRecord<H::Object>>, H::Error> {
    let pairs = host.order_pairs(aggregation, ProduceOrderLevel::Item)?;
    let mut pair_iterator = host.pairs(&pairs)?;
    let mut constraints = Vec::new();
    while let Some(item) = pair_iterator.next() {
        let pair = item?;
        let predecessor_key = host.pair_field(&pair, ProduceOrderPairField::Predecessor)?;
        let predecessor_assignments = host.assignments_for_item(aggregation, &predecessor_key)?;
        let successor_key = host.pair_field(&pair, ProduceOrderPairField::Successor)?;
        let successor_assignments = host.assignments_for_item(aggregation, &successor_key)?;
        let predecessor_end = extreme(
            host,
            &predecessor_assignments,
            ProduceOrderAssignmentField::EndTime,
            ProduceOrderExtreme::Maximum,
            host.zero()?,
        )?;
        let successor_start = extreme(
            host,
            &successor_assignments,
            ProduceOrderAssignmentField::StartTime,
            ProduceOrderExtreme::Minimum,
            host.positive_infinity()?,
        )?;

        constraints.push(order_record(
            host,
            &pair,
            &predecessor_end,
            &successor_start,
        )?);
    }
    Ok(constraints)
}

/// 构建批次级顺序约束。 / Build batch-level order constraints.
pub fn batch_order_constraints<H: ProduceOrderConstraintHost>(
    host: &H,
    aggregation: &H::Aggregation,
) -> Result<Vec<HostProduceOrderRecord<H::Object>>, H::Error> {
    let assignments_raw = host.aggregation_assignments(aggregation)?;
    let mut latest_end = None;
    let mut earliest_start = None;

    if let Some(assignments_raw) = assignments_raw.as_ref() {
        latest_end = Some(host.empty_totals()?);
        earliest_start = Some(host.empty_totals()?);
        let mut iterator = host.assignments(assignments_raw)?;
        while let Some(item) = iterator.next() {
            let assignment = item?;
            let key =
                host.assignment_field(&assignment, ProduceOrderAssignmentField::BatchKey, true)?;
            if host.is_none(&key) {
                continue;
            }

            let latest = latest_end.as_mut().expect("latest-end totals exist");
            let end_time =
                host.assignment_field(&assignment, ProduceOrderAssignmentField::EndTime, true)?;
            let replace_end = !host.contains_total(latest, &key)?
                || host.greater_than(&end_time, &host.total(latest, &key)?)?;
            if replace_end {
                host.insert_total(latest, &key, end_time)?;
            }

            let earliest = earliest_start
                .as_mut()
                .expect("earliest-start totals exist");
            let start_time =
                host.assignment_field(&assignment, ProduceOrderAssignmentField::StartTime, true)?;
            let replace_start = !host.contains_total(earliest, &key)?
                || host.less_than(&start_time, &host.total(earliest, &key)?)?;
            if replace_start {
                host.insert_total(earliest, &key, start_time)?;
            }
        }
    }

    let pairs = host.order_pairs(aggregation, ProduceOrderLevel::Batch)?;
    let mut pair_iterator = host.pairs(&pairs)?;
    let mut constraints = Vec::new();
    while let Some(item) = pair_iterator.next() {
        let pair = item?;
        let predecessor_key = host.pair_field(&pair, ProduceOrderPairField::Predecessor)?;
        let successor_key = host.pair_field(&pair, ProduceOrderPairField::Successor)?;

        let predecessor_assignments = if latest_end.is_none() {
            Some(host.assignments_for_batch(aggregation, &predecessor_key)?)
        } else {
            None
        };
        let successor_assignments = if earliest_start.is_none() {
            Some(host.assignments_for_batch(aggregation, &successor_key)?)
        } else {
            None
        };

        let predecessor_end = match (latest_end.as_ref(), predecessor_assignments.as_ref()) {
            (Some(totals), _) if host.contains_total(totals, &predecessor_key)? => {
                host.total(totals, &predecessor_key)?
            }
            (Some(_), _) => host.zero()?,
            (None, Some(assignments)) => extreme(
                host,
                assignments,
                ProduceOrderAssignmentField::EndTime,
                ProduceOrderExtreme::Maximum,
                host.zero()?,
            )?,
            (None, None) => unreachable!("lookup assignments exist when totals are absent"),
        };

        let successor_start = match (earliest_start.as_ref(), successor_assignments.as_ref()) {
            (Some(totals), _) if host.contains_total(totals, &successor_key)? => {
                host.total(totals, &successor_key)?
            }
            (Some(_), _) => host.positive_infinity()?,
            (None, Some(assignments)) => extreme(
                host,
                assignments,
                ProduceOrderAssignmentField::StartTime,
                ProduceOrderExtreme::Minimum,
                host.positive_infinity()?,
            )?,
            (None, None) => unreachable!("lookup assignments exist when totals are absent"),
        };

        let tolerance = host.tolerance()?;
        let latest_allowed_start = host.add(&successor_start, &tolerance)?;
        let is_satisfied = host.less_equal(&predecessor_end, &latest_allowed_start)?;
        constraints.push(HostProduceOrderRecord {
            predecessor_key: host.pair_field(&pair, ProduceOrderPairField::Predecessor)?,
            successor_key: host.pair_field(&pair, ProduceOrderPairField::Successor)?,
            is_satisfied,
            predecessor_end,
            successor_start,
        });
    }
    Ok(constraints)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::{
        HostProduceOrderRecord, ProduceOrderAssignmentField, ProduceOrderConstraintHost,
        ProduceOrderExtreme, ProduceOrderLevel, ProduceOrderPairField, batch_order_constraints,
        item_order_constraints,
    };

    #[derive(Clone)]
    struct Pair {
        predecessor: &'static str,
        successor: &'static str,
    }

    #[derive(Clone)]
    struct Assignment {
        item: Option<&'static str>,
        batch: Option<&'static str>,
        start: &'static str,
        end: &'static str,
    }

    struct Aggregation {
        assignments: Vec<Assignment>,
        assignments_present: bool,
        item_pairs: Vec<Pair>,
        batch_pairs: Vec<Pair>,
    }

    struct Host {
        events: RefCell<Vec<String>>,
        custom_extreme: bool,
    }

    impl ProduceOrderConstraintHost for Host {
        type Aggregation = Aggregation;
        type Pairs = Vec<Pair>;
        type Pair = Pair;
        type Assignments = Vec<Assignment>;
        type Assignment = Assignment;
        type Object = String;
        type Totals = HashMap<String, String>;
        type PairIter = std::vec::IntoIter<Result<Pair, ()>>;
        type AssignmentIter = std::vec::IntoIter<Result<Assignment, ()>>;
        type Error = ();

        fn order_pairs(
            &self,
            aggregation: &Aggregation,
            level: ProduceOrderLevel,
        ) -> Result<Vec<Pair>, ()> {
            self.events.borrow_mut().push(format!("pairs:{level:?}"));
            Ok(match level {
                ProduceOrderLevel::Item => aggregation.item_pairs.clone(),
                ProduceOrderLevel::Batch => aggregation.batch_pairs.clone(),
            })
        }

        fn pairs(&self, pairs: &Vec<Pair>) -> Result<Self::PairIter, ()> {
            Ok(pairs
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn pair_field(&self, pair: &Pair, field: ProduceOrderPairField) -> Result<String, ()> {
            self.events
                .borrow_mut()
                .push(format!("pair:{}", field.attribute()));
            Ok(match field {
                ProduceOrderPairField::Predecessor => pair.predecessor,
                ProduceOrderPairField::Successor => pair.successor,
            }
            .to_owned())
        }

        fn aggregation_assignments(
            &self,
            aggregation: &Aggregation,
        ) -> Result<Option<Vec<Assignment>>, ()> {
            self.events
                .borrow_mut()
                .push("aggregation:assignments".into());
            Ok(if aggregation.assignments_present {
                Some(aggregation.assignments.clone())
            } else {
                None
            })
        }

        fn assignments_for_item(
            &self,
            aggregation: &Aggregation,
            key: &String,
        ) -> Result<Vec<Assignment>, ()> {
            self.events.borrow_mut().push(format!("lookup:item:{key}"));
            Ok(aggregation
                .assignments
                .iter()
                .filter(|assignment| assignment.item == Some(key.as_str()))
                .cloned()
                .collect())
        }

        fn assignments_for_batch(
            &self,
            aggregation: &Aggregation,
            key: &String,
        ) -> Result<Vec<Assignment>, ()> {
            self.events.borrow_mut().push(format!("lookup:batch:{key}"));
            Ok(aggregation
                .assignments
                .iter()
                .filter(|assignment| assignment.batch == Some(key.as_str()))
                .cloned()
                .collect())
        }

        fn assignments(&self, assignments: &Vec<Assignment>) -> Result<Self::AssignmentIter, ()> {
            Ok(assignments
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn assignment_field(
            &self,
            assignment: &Assignment,
            field: ProduceOrderAssignmentField,
            defaulted: bool,
        ) -> Result<String, ()> {
            self.events.borrow_mut().push(format!(
                "assignment:{}{}",
                field.attribute(),
                if defaulted { ":default" } else { "" }
            ));
            Ok(match field {
                ProduceOrderAssignmentField::ItemKey => assignment.item.unwrap_or_default(),
                ProduceOrderAssignmentField::BatchKey => assignment.batch.unwrap_or_default(),
                ProduceOrderAssignmentField::StartTime => assignment.start,
                ProduceOrderAssignmentField::EndTime => assignment.end,
            }
            .to_owned())
        }

        fn is_none(&self, value: &String) -> bool {
            value == "none"
        }

        fn empty_totals(&self) -> Result<HashMap<String, String>, ()> {
            Ok(HashMap::new())
        }

        fn contains_total(
            &self,
            totals: &HashMap<String, String>,
            key: &String,
        ) -> Result<bool, ()> {
            self.events.borrow_mut().push(format!("contains:{key}"));
            Ok(totals.contains_key(key))
        }

        fn total(&self, totals: &HashMap<String, String>, key: &String) -> Result<String, ()> {
            self.events.borrow_mut().push(format!("get:{key}"));
            Ok(totals.get(key).unwrap().clone())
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

        fn positive_infinity(&self) -> Result<String, ()> {
            Ok("inf".into())
        }

        fn tolerance(&self) -> Result<String, ()> {
            Ok("1e-9".into())
        }

        fn greater_than(&self, left: &String, right: &String) -> Result<bool, ()> {
            self.events
                .borrow_mut()
                .push(format!("greater:{left}:{right}"));
            Ok(left.parse::<f64>().unwrap() > right.parse::<f64>().unwrap())
        }

        fn less_than(&self, left: &String, right: &String) -> Result<bool, ()> {
            self.events
                .borrow_mut()
                .push(format!("less:{left}:{right}"));
            Ok(left.parse::<f64>().unwrap() < right.parse::<f64>().unwrap())
        }

        fn less_equal(&self, left: &String, right: &String) -> Result<bool, ()> {
            self.events
                .borrow_mut()
                .push(format!("less-equal:{left}:{right}"));
            Ok(left.parse::<f64>().unwrap() <= right.parse::<f64>().unwrap())
        }

        fn add(&self, left: &String, right: &String) -> Result<String, ()> {
            self.events.borrow_mut().push(format!("add:{left}:{right}"));
            Ok((left.parse::<f64>().unwrap() + right.parse::<f64>().unwrap()).to_string())
        }

        fn extreme_is_builtin(&self, _extreme: ProduceOrderExtreme) -> Result<bool, ()> {
            Ok(!self.custom_extreme)
        }

        fn custom_extreme(
            &self,
            extreme: ProduceOrderExtreme,
            assignments: &Vec<Assignment>,
            field: ProduceOrderAssignmentField,
            default: String,
        ) -> Result<String, ()> {
            self.events.borrow_mut().push(format!(
                "custom:{}:{}:{}",
                extreme.name(),
                field.attribute(),
                assignments.len()
            ));
            Ok(default)
        }
    }

    #[test]
    fn item_constraints_preserve_lookup_extreme_and_output_order() {
        let host = Host {
            events: RefCell::new(Vec::new()),
            custom_extreme: false,
        };
        let aggregation = Aggregation {
            assignments: vec![
                Assignment {
                    item: Some("p"),
                    batch: Some("bp"),
                    start: "0",
                    end: "NaN",
                },
                Assignment {
                    item: Some("p"),
                    batch: Some("bp"),
                    start: "0",
                    end: "5",
                },
                Assignment {
                    item: Some("s"),
                    batch: Some("bs"),
                    start: "NaN",
                    end: "10",
                },
                Assignment {
                    item: Some("s"),
                    batch: Some("bs"),
                    start: "6",
                    end: "10",
                },
            ],
            assignments_present: true,
            item_pairs: vec![Pair {
                predecessor: "p",
                successor: "s",
            }],
            batch_pairs: Vec::new(),
        };

        let result = item_order_constraints(&host, &aggregation).unwrap();

        assert_eq!(
            result,
            vec![HostProduceOrderRecord {
                predecessor_key: "p".into(),
                successor_key: "s".into(),
                is_satisfied: false,
                predecessor_end: "NaN".into(),
                successor_start: "NaN".into(),
            }]
        );
        let events = host.events.into_inner();
        assert_eq!(events[0], "pairs:Item");
        assert_eq!(events[1], "pair:predecessor_key");
        assert_eq!(events[2], "lookup:item:p");
        assert_eq!(events[3], "pair:successor_key");
        assert_eq!(events[4], "lookup:item:s");
        assert_eq!(
            &events[events.len() - 2..],
            ["pair:predecessor_key", "pair:successor_key"]
        );
    }

    #[test]
    fn batch_eager_path_groups_with_default_gets_and_skips_none_keys() {
        let host = Host {
            events: RefCell::new(Vec::new()),
            custom_extreme: false,
        };
        let aggregation = Aggregation {
            assignments: vec![
                Assignment {
                    item: Some("i1"),
                    batch: Some("b"),
                    start: "1",
                    end: "3",
                },
                Assignment {
                    item: Some("i2"),
                    batch: None,
                    start: "0",
                    end: "99",
                },
                Assignment {
                    item: Some("i3"),
                    batch: Some("b"),
                    start: "0",
                    end: "2",
                },
            ],
            assignments_present: true,
            item_pairs: Vec::new(),
            batch_pairs: vec![Pair {
                predecessor: "b",
                successor: "missing",
            }],
        };

        let result = batch_order_constraints(&host, &aggregation).unwrap();

        assert_eq!(result[0].predecessor_end, "3");
        assert_eq!(result[0].successor_start, "inf");
        assert!(result[0].is_satisfied);
        let events = host.events.into_inner();
        assert!(
            events
                .iter()
                .any(|event| event == "assignment:batch_key:default")
        );
        assert!(
            events
                .iter()
                .any(|event| event == "assignment:end_time:default")
        );
        assert!(!events.iter().any(|event| event == "lookup:batch:b"));
    }

    #[test]
    fn batch_none_path_uses_lookup_max_min_and_custom_extreme_hook() {
        let host = Host {
            events: RefCell::new(Vec::new()),
            custom_extreme: true,
        };
        let aggregation = Aggregation {
            assignments: Vec::new(),
            assignments_present: false,
            item_pairs: Vec::new(),
            batch_pairs: vec![Pair {
                predecessor: "b1",
                successor: "b2",
            }],
        };

        let result = batch_order_constraints(&host, &aggregation).unwrap();

        assert_eq!(result[0].predecessor_end, "0");
        assert_eq!(result[0].successor_start, "inf");
        let events = host.events.into_inner();
        assert_eq!(
            &events[..7],
            [
                "aggregation:assignments",
                "pairs:Batch",
                "pair:predecessor_key",
                "pair:successor_key",
                "lookup:batch:b1",
                "lookup:batch:b2",
                "custom:max:end_time:0",
            ]
        );
        assert_eq!(events[7], "custom:min:start_time:0");
    }
}
