//! 生产需求约束的宿主对象协议。 / Host-object protocols for produce-demand constraints.
//!
//! Rust 控制一次遍历分组、顺序累加、回退查询、要求量决策、缺口公式、输出顺序和 DTO 装配。
//! Python 只提供原始对象、属性、映射、比较、数值运算与构造协议。
//! Rust owns one-pass grouping, sequential accumulation, fallback lookup,
//! required-amount selection, shortfall evaluation, output order and DTO assembly.
//! Python only supplies original objects and attribute, mapping, comparison,
//! numeric-operation and construction protocols.

/// 需求约束的物料项级或批次级。 / Item or batch level of a demand constraint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceDemandLevel {
    /// 物料项级。 / Item level.
    Item,
    /// 批次级。 / Batch level.
    Batch,
}

impl ProduceDemandLevel {
    /// 返回旧实现读取的键属性。 / Return the key property read by the legacy implementation.
    pub const fn keys_attribute(self) -> &'static str {
        match self {
            Self::Item => "item_keys",
            Self::Batch => "batch_keys",
        }
    }

    /// 返回分配记录中的分组字段。 / Return the grouping field read from an assignment.
    pub const fn key_field(self) -> ProduceDemandAssignmentField {
        match self {
            Self::Item => ProduceDemandAssignmentField::ItemKey,
            Self::Batch => ProduceDemandAssignmentField::BatchKey,
        }
    }

    /// 批次一次遍历是否跳过键缺失的分配。 / Whether the batch eager path skips missing keys.
    pub const fn skips_none_keys(self) -> bool {
        matches!(self, Self::Batch)
    }
}

/// 需求聚合过程中读取的分配字段。 / Assignment field read during demand aggregation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProduceDemandAssignmentField {
    /// 物料项键。 / Item key.
    ItemKey,
    /// 批次键。 / Batch key.
    BatchKey,
    /// 分配量。 / Assignment amount.
    AssignmentAmount,
}

impl ProduceDemandAssignmentField {
    /// 返回旧实现读取的属性名。 / Return the attribute name read by the legacy implementation.
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::ItemKey => "item_key",
            Self::BatchKey => "batch_key",
            Self::AssignmentAmount => "assignment_amount",
        }
    }
}

/// 需求约束结果的宿主对象快照。 / Host-object snapshot of a demand-constraint result.
#[derive(Clone, Debug, PartialEq)]
pub struct HostProduceDemandRecord<Key, Object> {
    /// 物料项或批次键。 / Item or batch key.
    pub key: Key,
    /// 原始比较结果。 / Raw comparison result.
    pub is_satisfied: Object,
    /// 已分配量。 / Assigned amount.
    pub assigned_amount: Object,
    /// 缺口量。 / Shortfall amount.
    pub shortfall: Object,
}

/// 构建需求约束所需的宿主协议。 / Host protocol required by demand-constraint construction.
pub trait ProduceDemandConstraintHost {
    /// 原始聚合对象。 / Original aggregation object.
    type Aggregation;
    /// 约束服务对象。 / Constraint-service object.
    type Service;
    /// 原始键集合。 / Original key collection.
    type Keys;
    /// 原始键。 / Original key.
    type Key;
    /// 原始分配集合。 / Original assignment collection.
    type Assignments;
    /// 原始分配记录。 / Original assignment record.
    type Assignment;
    /// 原始字段值、汇总值和运算结果。 / Original field, aggregate and operation values.
    type Object: Clone;
    /// 使用宿主哈希与相等协议的累计容器。 / Totals using host hash and equality.
    type Totals;
    /// 由宿主构造的公开结果。 / Public result constructed by the host.
    type Record;
    /// 由宿主构造的最终结果容器。 / Final result container constructed by the host.
    type Output;
    /// 键的惰性迭代器。 / Lazy key iterator.
    type KeyIter: Iterator<Item = Result<Self::Key, Self::Error>>;
    /// 分配的惰性迭代器。 / Lazy assignment iterator.
    type AssignmentIter: Iterator<Item = Result<Self::Assignment, Self::Error>>;
    /// 宿主错误。 / Host error.
    type Error;

    /// 读取全部分配。
    ///
    /// 物料项路径直接读取属性，因此即使值为 `None` 也必须返回 `Some`，让宿主迭代器产生
    /// 与旧实现相同的类型错误；批次路径使用 `getattr(..., None)`，缺失或 `None` 返回 `None`。
    /// Read all assignments. The item path returns `Some` even for `None` so iteration preserves
    /// the legacy type error, while the batch path maps a missing or `None` value to `None`.
    fn aggregation_assignments(
        &self,
        aggregation: &Self::Aggregation,
        level: ProduceDemandLevel,
    ) -> Result<Option<Self::Assignments>, Self::Error>;
    /// 获取分配迭代器。 / Obtain an assignment iterator.
    fn assignments(
        &self,
        assignments: &Self::Assignments,
    ) -> Result<Self::AssignmentIter, Self::Error>;
    /// 读取分配分组键；`defaulted` 表示旧实现是否使用 `getattr` 默认值。
    /// Read an assignment key; `defaulted` selects the legacy `getattr` defaults.
    fn assignment_key(
        &self,
        assignment: &Self::Assignment,
        field: ProduceDemandAssignmentField,
        defaulted: bool,
    ) -> Result<Self::Key, Self::Error>;
    /// 读取分配量；`defaulted` 表示旧实现是否使用 `getattr` 默认值。
    /// Read an assignment amount; `defaulted` selects the legacy `getattr` defaults.
    fn assignment_amount(
        &self,
        assignment: &Self::Assignment,
        defaulted: bool,
    ) -> Result<Self::Object, Self::Error>;
    /// 判断宿主空值。 / Test the host null value.
    fn is_none(&self, value: &Self::Key) -> bool;
    /// 创建空累计容器。 / Create an empty totals container.
    fn empty_totals(&self) -> Result<Self::Totals, Self::Error>;
    /// 按旧 `dict.get(key, 0.0)` 读取累计值。 / Read a total through the legacy mapping default.
    fn total_or_zero(
        &self,
        totals: &Self::Totals,
        key: &Self::Key,
    ) -> Result<Self::Object, Self::Error>;
    /// 写入累计值。 / Store an accumulated amount.
    fn insert_total(
        &self,
        totals: &mut Self::Totals,
        key: &Self::Key,
        value: Self::Object,
    ) -> Result<(), Self::Error>;
    /// 读取聚合键。 / Read the aggregation keys.
    fn keys(
        &self,
        aggregation: &Self::Aggregation,
        level: ProduceDemandLevel,
    ) -> Result<Self::Keys, Self::Error>;
    /// 获取键迭代器。 / Obtain a key iterator.
    fn key_iter(&self, keys: &Self::Keys) -> Result<Self::KeyIter, Self::Error>;
    /// 调用批次分配查询。 / Call the batch-assignment lookup.
    fn assignments_for_batch(
        &self,
        aggregation: &Self::Aggregation,
        key: &Self::Key,
    ) -> Result<Self::Assignments, Self::Error>;
    /// 通过宿主 `sum` 及其生成器协议汇总批次分配量。 /
    /// Sum batch assignment amounts through the host `sum` generator protocol.
    fn sum_assignment_amounts(
        &self,
        assignments: &Self::Assignments,
    ) -> Result<Self::Object, Self::Error>;
    /// 读取服务配置的要求量。 / Read the configured required amount.
    fn required_amount(&self, service: &Self::Service) -> Result<Self::Object, Self::Error>;
    /// 构造旧实现中的浮点零。 / Construct the floating-point zero used by the legacy implementation.
    fn zero(&self) -> Result<Self::Object, Self::Error>;
    /// 构造旧实现中的容差。 / Construct the legacy tolerance.
    fn tolerance(&self) -> Result<Self::Object, Self::Error>;
    /// 使用宿主 `>` 与真值协议比较。 / Compare using the host `>` and truth protocols.
    fn greater_than(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 使用宿主 `+` 协议运算。 / Add using the host `+` protocol.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 使用宿主 `-` 协议运算。 / Subtract using the host `-` protocol.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 调用模块级 `max`。 / Call the module-level `max`.
    fn maximum(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 返回原始 `<=` 比较结果。 / Return the raw `<=` rich-comparison result.
    fn less_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 调用公开结果构造器。 / Call the public-result constructor.
    fn record(
        &self,
        record: HostProduceDemandRecord<Self::Key, Self::Object>,
    ) -> Result<Self::Record, Self::Error>;
    /// 通过模块级 `tuple` 构造最终容器。 / Construct the final container through the module-level `tuple`.
    fn finish(&self, records: Vec<Self::Record>) -> Result<Self::Output, Self::Error>;
}

fn aggregate_assignments<H: ProduceDemandConstraintHost>(
    host: &H,
    assignments: &H::Assignments,
    level: ProduceDemandLevel,
) -> Result<H::Totals, H::Error> {
    let mut totals = host.empty_totals()?;
    let mut iterator = host.assignments(assignments)?;

    while let Some(item) = iterator.next() {
        let assignment = item?;
        let key = host.assignment_key(&assignment, level.key_field(), true)?;
        if level.skips_none_keys() && host.is_none(&key) {
            continue;
        }

        let amount = host.assignment_amount(&assignment, true)?;
        let accumulated = host.add(&host.total_or_zero(&totals, &key)?, &amount)?;
        host.insert_total(&mut totals, &key, accumulated)?;
    }

    Ok(totals)
}

/// 构建物料项级或批次级需求约束。 / Build item- or batch-level demand constraints.
pub fn demand_constraints<H: ProduceDemandConstraintHost>(
    host: &H,
    aggregation: &H::Aggregation,
    service: &H::Service,
    level: ProduceDemandLevel,
) -> Result<H::Output, H::Error> {
    let assignments = host.aggregation_assignments(aggregation, level)?;
    let totals = match assignments.as_ref() {
        Some(assignments) => Some(aggregate_assignments(host, assignments, level)?),
        None => None,
    };

    let keys = host.keys(aggregation, level)?;
    let mut key_iterator = host.key_iter(&keys)?;
    let mut records = Vec::new();

    while let Some(item) = key_iterator.next() {
        let key = item?;
        let assigned_amount = match totals.as_ref() {
            Some(totals) => host.total_or_zero(totals, &key)?,
            None => {
                let assignments = host.assignments_for_batch(aggregation, &key)?;
                host.sum_assignment_amounts(&assignments)?
            }
        };

        let configured_required = host.required_amount(service)?;
        let required = if host.greater_than(&configured_required, &host.zero()?)? {
            host.required_amount(service)?
        } else {
            assigned_amount.clone()
        };
        let difference = host.subtract(&required, &assigned_amount)?;
        let shortfall = host.maximum(&host.zero()?, &difference)?;
        let is_satisfied = host.less_equal(&shortfall, &host.tolerance()?)?;

        records.push(host.record(HostProduceDemandRecord {
            key,
            is_satisfied,
            assigned_amount,
            shortfall,
        })?);
    }

    host.finish(records)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::{
        HostProduceDemandRecord, ProduceDemandAssignmentField, ProduceDemandConstraintHost,
        ProduceDemandLevel, demand_constraints,
    };

    #[derive(Clone, Debug, PartialEq)]
    struct Value(String);

    #[derive(Clone)]
    struct Assignment {
        item: Option<&'static str>,
        batch: Option<&'static str>,
        amount: Option<&'static str>,
    }

    struct Aggregation {
        assignments: Option<Vec<Assignment>>,
        item_keys: Vec<&'static str>,
        batch_keys: Vec<&'static str>,
    }

    struct Service(&'static str);

    struct Host {
        events: RefCell<Vec<String>>,
    }

    impl ProduceDemandConstraintHost for Host {
        type Aggregation = Aggregation;
        type Service = Service;
        type Keys = Vec<&'static str>;
        type Key = &'static str;
        type Assignments = Vec<Assignment>;
        type Assignment = Assignment;
        type Object = Value;
        type Totals = HashMap<String, Value>;
        type Record = HostProduceDemandRecord<&'static str, Value>;
        type Output = Vec<Self::Record>;
        type KeyIter = std::vec::IntoIter<Result<&'static str, ()>>;
        type AssignmentIter = std::vec::IntoIter<Result<Assignment, ()>>;
        type Error = ();

        fn aggregation_assignments(
            &self,
            aggregation: &Aggregation,
            level: ProduceDemandLevel,
        ) -> Result<Option<Vec<Assignment>>, ()> {
            self.events
                .borrow_mut()
                .push(format!("aggregation:assignments:{level:?}"));
            Ok(aggregation.assignments.clone())
        }

        fn assignments(&self, assignments: &Vec<Assignment>) -> Result<Self::AssignmentIter, ()> {
            self.events.borrow_mut().push("iterate".into());
            Ok(assignments
                .iter()
                .cloned()
                .map(Ok)
                .collect::<Vec<_>>()
                .into_iter())
        }

        fn assignment_key(
            &self,
            assignment: &Assignment,
            field: ProduceDemandAssignmentField,
            defaulted: bool,
        ) -> Result<&'static str, ()> {
            self.events.borrow_mut().push(format!(
                "field:{}{}",
                field.attribute(),
                if defaulted { ":default" } else { "" }
            ));
            Ok(match field {
                ProduceDemandAssignmentField::ItemKey => assignment.item.unwrap_or_default(),
                ProduceDemandAssignmentField::BatchKey => assignment.batch.unwrap_or("none"),
                ProduceDemandAssignmentField::AssignmentAmount => {
                    unreachable!("assignment amount uses assignment_amount")
                }
            })
        }

        fn assignment_amount(&self, assignment: &Assignment, defaulted: bool) -> Result<Value, ()> {
            self.events.borrow_mut().push(format!(
                "field:{}{}",
                ProduceDemandAssignmentField::AssignmentAmount.attribute(),
                if defaulted { ":default" } else { "" }
            ));
            Ok(Value(assignment.amount.unwrap_or("0").to_owned()))
        }

        fn is_none(&self, value: &&'static str) -> bool {
            *value == "none"
        }

        fn empty_totals(&self) -> Result<Self::Totals, ()> {
            self.events.borrow_mut().push("totals:new".into());
            Ok(HashMap::new())
        }

        fn total_or_zero(&self, totals: &Self::Totals, key: &&'static str) -> Result<Value, ()> {
            self.events.borrow_mut().push(format!("totals:get:{key}"));
            Ok(totals
                .get(*key)
                .cloned()
                .unwrap_or_else(|| Value("0".into())))
        }

        fn insert_total(
            &self,
            totals: &mut Self::Totals,
            key: &&'static str,
            value: Value,
        ) -> Result<(), ()> {
            self.events
                .borrow_mut()
                .push(format!("totals:set:{key}={}", value.0));
            totals.insert((*key).to_owned(), value);
            Ok(())
        }

        fn keys(
            &self,
            aggregation: &Aggregation,
            level: ProduceDemandLevel,
        ) -> Result<Vec<&'static str>, ()> {
            self.events
                .borrow_mut()
                .push(format!("keys:{}", level.keys_attribute()));
            Ok(match level {
                ProduceDemandLevel::Item => aggregation.item_keys.clone(),
                ProduceDemandLevel::Batch => aggregation.batch_keys.clone(),
            })
        }

        fn key_iter(&self, keys: &Vec<&'static str>) -> Result<Self::KeyIter, ()> {
            Ok(keys.iter().copied().map(Ok).collect::<Vec<_>>().into_iter())
        }

        fn assignments_for_batch(
            &self,
            aggregation: &Aggregation,
            key: &&'static str,
        ) -> Result<Vec<Assignment>, ()> {
            self.events.borrow_mut().push(format!("lookup:batch:{key}"));
            Ok(aggregation
                .assignments
                .as_ref()
                .map(|assignments| {
                    assignments
                        .iter()
                        .filter(|assignment| assignment.batch == Some(*key))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default())
        }

        fn sum_assignment_amounts(&self, assignments: &Vec<Assignment>) -> Result<Value, ()> {
            self.events
                .borrow_mut()
                .push(format!("sum:{}", assignments.len()));
            let sum = assignments
                .iter()
                .map(|assignment| assignment.amount.unwrap_or("0").parse::<f64>().unwrap())
                .sum::<f64>();
            Ok(Value(sum.to_string()))
        }

        fn required_amount(&self, service: &Service) -> Result<Value, ()> {
            self.events.borrow_mut().push("required".into());
            Ok(Value(service.0.into()))
        }

        fn zero(&self) -> Result<Value, ()> {
            Ok(Value("0".into()))
        }

        fn tolerance(&self) -> Result<Value, ()> {
            Ok(Value("0.000000001".into()))
        }

        fn greater_than(&self, left: &Value, right: &Value) -> Result<bool, ()> {
            Ok(left.0.parse::<f64>().unwrap() > right.0.parse::<f64>().unwrap())
        }

        fn add(&self, left: &Value, right: &Value) -> Result<Value, ()> {
            self.events
                .borrow_mut()
                .push(format!("add:{}:{}", left.0, right.0));
            Ok(Value(
                (left.0.parse::<f64>().unwrap() + right.0.parse::<f64>().unwrap()).to_string(),
            ))
        }

        fn subtract(&self, left: &Value, right: &Value) -> Result<Value, ()> {
            Ok(Value(
                (left.0.parse::<f64>().unwrap() - right.0.parse::<f64>().unwrap()).to_string(),
            ))
        }

        fn maximum(&self, left: &Value, right: &Value) -> Result<Value, ()> {
            Ok(Value(
                left.0
                    .parse::<f64>()
                    .unwrap()
                    .max(right.0.parse::<f64>().unwrap())
                    .to_string(),
            ))
        }

        fn less_equal(&self, left: &Value, right: &Value) -> Result<Value, ()> {
            Ok(Value(
                (left.0.parse::<f64>().unwrap() <= right.0.parse::<f64>().unwrap()).to_string(),
            ))
        }

        fn record(
            &self,
            record: HostProduceDemandRecord<Self::Key, Value>,
        ) -> Result<Self::Record, ()> {
            self.events
                .borrow_mut()
                .push(format!("record:{}", record.key));
            Ok(record)
        }

        fn finish(&self, records: Vec<Self::Record>) -> Result<Self::Output, ()> {
            self.events
                .borrow_mut()
                .push(format!("finish:{}", records.len()));
            Ok(records)
        }
    }

    #[test]
    fn item_path_groups_in_one_pass_before_reading_key_order() {
        let host = Host {
            events: RefCell::new(Vec::new()),
        };
        let aggregation = Aggregation {
            assignments: Some(vec![
                Assignment {
                    item: Some("i0"),
                    batch: None,
                    amount: Some("1"),
                },
                Assignment {
                    item: Some("i1"),
                    batch: None,
                    amount: None,
                },
                Assignment {
                    item: Some("i0"),
                    batch: None,
                    amount: Some("2"),
                },
            ]),
            item_keys: vec!["i0", "i1"],
            batch_keys: Vec::new(),
        };

        let result =
            demand_constraints(&host, &aggregation, &Service("3"), ProduceDemandLevel::Item)
                .unwrap();

        assert_eq!(result.len(), 2);
        assert_eq!(result[0].key, "i0");
        assert_eq!(result[0].assigned_amount, Value("3".into()));
        assert_eq!(result[0].shortfall, Value("0".into()));
        assert_eq!(result[0].is_satisfied, Value("true".into()));
        assert_eq!(result[1].assigned_amount, Value("0".into()));
        assert_eq!(result[1].shortfall, Value("3".into()));

        let events = host.events.into_inner();
        assert_eq!(events[0], "aggregation:assignments:Item");
        assert_eq!(events[1], "totals:new");
        assert_eq!(events[2], "iterate");
        let keys_index = events
            .iter()
            .position(|event| event == "keys:item_keys")
            .unwrap();
        let first_record = events
            .iter()
            .position(|event| event == "record:i0")
            .unwrap();
        assert!(keys_index < first_record);
        assert!(!events.iter().any(|event| event.starts_with("lookup:")));
        assert!(!events.iter().any(|event| event.starts_with("sum:")));
    }

    #[test]
    fn batch_eager_path_skips_missing_keys_without_lookup_or_sum() {
        let host = Host {
            events: RefCell::new(Vec::new()),
        };
        let aggregation = Aggregation {
            assignments: Some(vec![
                Assignment {
                    item: None,
                    batch: Some("b"),
                    amount: Some("2"),
                },
                Assignment {
                    item: None,
                    batch: None,
                    amount: Some("99"),
                },
                Assignment {
                    item: None,
                    batch: Some("b"),
                    amount: Some("3"),
                },
            ]),
            item_keys: Vec::new(),
            batch_keys: vec!["b", "missing"],
        };

        let result = demand_constraints(
            &host,
            &aggregation,
            &Service("0"),
            ProduceDemandLevel::Batch,
        )
        .unwrap();

        assert_eq!(result[0].assigned_amount, Value("5".into()));
        assert_eq!(result[1].assigned_amount, Value("0".into()));
        let events = host.events.into_inner();
        assert!(!events.iter().any(|event| event.starts_with("lookup:")));
        assert!(!events.iter().any(|event| event.starts_with("sum:")));
    }

    #[test]
    fn batch_missing_assignments_uses_lookup_and_host_sum() {
        let host = Host {
            events: RefCell::new(Vec::new()),
        };
        let aggregation = Aggregation {
            assignments: None,
            item_keys: Vec::new(),
            batch_keys: vec!["b"],
        };

        let result = demand_constraints(
            &host,
            &aggregation,
            &Service("0"),
            ProduceDemandLevel::Batch,
        )
        .unwrap();

        assert_eq!(result.len(), 1);
        let events = host.events.into_inner();
        assert_eq!(events[0], "aggregation:assignments:Batch");
        assert_eq!(events[1], "keys:batch_keys");
        assert!(!events.iter().any(|event| event == "iterate"));
    }
}
