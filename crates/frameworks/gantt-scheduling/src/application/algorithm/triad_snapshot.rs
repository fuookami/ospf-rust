//! 甘特线性快照的有序校验与物化。 / Ordered validation and materialization of Gantt linear snapshots.

use std::collections::{BTreeMap, HashSet};

use ospf_rust_core::model::{ConstraintRelation, LinearModelSnapshot, ObjectiveCategory};
use ospf_rust_core::variable::{VariableId, VariableType};

/// 宿主实际交给求解器的有序字段；浮点值按 IEEE 754 位模式保存。
/// Ordered fields actually passed to the host solver; floats retain their IEEE 754 bit patterns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GanttExternalTriad {
    /// 模型名称。 / Model name.
    pub name: String,
    /// 变量顺序。 / Variable order.
    pub variables: Vec<String>,
    /// 约束及其系数顺序。 / Constraint and coefficient order.
    pub constraints: Vec<(String, Vec<(String, u64)>)>,
    /// 目标系数顺序。 / Objective coefficient order.
    pub objective: Vec<(String, u64)>,
    /// 目标常数位模式。 / Objective-constant bit pattern.
    pub objective_constant: u64,
    /// 按变量顺序排列的下界。 / Lower bounds in variable order.
    pub lower_bounds: Vec<(String, u64)>,
    /// 按变量顺序排列的上界。 / Upper bounds in variable order.
    pub upper_bounds: Vec<(String, u64)>,
    /// 按约束顺序排列的右端值。 / Right-hand sides in constraint order.
    pub rhs: Vec<(String, u64)>,
    /// 按约束顺序排列的比较方向。 / Relations in constraint order.
    pub senses: Vec<(String, String)>,
    /// 按变量顺序排列的变量类型。 / Variable kinds in variable order.
    pub variable_types: Vec<(String, String)>,
}

/// 核对宿主三元组与同一 Rust 快照的完整结构、顺序和数值位模式。
/// Compare the host triad with the same Rust snapshot, including structure, order and numeric bits.
///
/// 不证明求解器实际遵守输入，也不验证其输出或证明最优性。
/// This does not prove solver compliance, validate its output, or establish optimality.
pub fn matches_gantt_external_triad(
    name: &str,
    snapshot: &LinearModelSnapshot<f64>,
    actual: &GanttExternalTriad,
) -> bool {
    fn expected(name: &str, snapshot: &LinearModelSnapshot<f64>) -> Option<GanttExternalTriad> {
        if snapshot.objective_category != ObjectiveCategory::Minimum {
            return None;
        }
        let mut expected = GanttExternalTriad {
            name: name.to_owned(),
            variables: Vec::with_capacity(snapshot.variables.len()),
            constraints: Vec::with_capacity(snapshot.rows.len()),
            objective: Vec::new(),
            objective_constant: snapshot.objective_constant.to_bits(),
            lower_bounds: Vec::with_capacity(snapshot.variables.len()),
            upper_bounds: Vec::with_capacity(snapshot.variables.len()),
            rhs: Vec::with_capacity(snapshot.rows.len()),
            senses: Vec::with_capacity(snapshot.rows.len()),
            variable_types: Vec::with_capacity(snapshot.variables.len()),
        };
        let mut names = BTreeMap::<VariableId, String>::new();
        let mut unique = HashSet::new();
        for variable in &snapshot.variables {
            if !unique.insert(variable.name.clone())
                || names
                    .insert(variable.variable, variable.name.clone())
                    .is_some()
            {
                return None;
            }
            let kind = match variable.var_type {
                VariableType::Continuous => "continuous",
                VariableType::Integer => "integer",
                VariableType::Binary => "binary",
                _ => return None,
            };
            let bounds = variable.relaxed().ok()?;
            let variable_name = variable.name.clone();
            expected.variables.push(variable_name.clone());
            expected.lower_bounds.push((
                variable_name.clone(),
                bounds.lower_bound.unwrap_or(f64::NEG_INFINITY).to_bits(),
            ));
            expected.upper_bounds.push((
                variable_name.clone(),
                bounds.upper_bound.unwrap_or(f64::INFINITY).to_bits(),
            ));
            expected
                .variable_types
                .push((variable_name, kind.to_owned()));
        }
        let sorted_terms = |terms: &BTreeMap<VariableId, f64>| {
            terms
                .iter()
                .map(|(id, value)| Some((names.get(id)?.clone(), value.to_bits())))
                .collect::<Option<BTreeMap<_, _>>>()
                .map(|values| values.into_iter().collect::<Vec<_>>())
        };
        let mut row_names = HashSet::new();
        for row in &snapshot.rows {
            if row.source_name.is_empty() || !row_names.insert(row.source_name.clone()) {
                return None;
            }
            let relation = match row.relation {
                ConstraintRelation::LessEqual => "<=",
                ConstraintRelation::GreaterEqual => ">=",
                ConstraintRelation::Equal => "==",
            };
            expected
                .constraints
                .push((row.source_name.clone(), sorted_terms(&row.coefficients)?));
            expected
                .rhs
                .push((row.source_name.clone(), row.rhs.to_bits()));
            expected
                .senses
                .push((row.source_name.clone(), relation.to_owned()));
        }
        expected.objective = sorted_terms(&snapshot.objective)?;
        Some(expected)
    }
    expected(name, snapshot).as_ref() == Some(actual)
}

/// 快照物化期间需要由宿主保留的局部值。 / Locals retained by the host during materialization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum GanttTriadLocal {
    /// 变量顺序。 / Variable order.
    Variables,
    /// 变量下界。 / Variable lower bounds.
    LowerBounds,
    /// 变量上界。 / Variable upper bounds.
    UpperBounds,
    /// 变量类型。 / Variable types.
    VariableTypes,
    /// 当前变量。 / Current variable.
    Variable,
    /// 约束系数。 / Constraint coefficients.
    Constraints,
    /// 约束右端。 / Constraint right-hand sides.
    Rhs,
    /// 约束方向。 / Constraint relations.
    Senses,
    /// 已知变量集合。 / Known-variable set.
    KnownVariables,
    /// 当前约束。 / Current row.
    Row,
    /// 当前约束的未知变量。 / Unknown variables in the current row.
    Unknown,
    /// 目标的未知变量。 / Unknown objective variables.
    UnknownObjective,
}

/// 宿主常量。 / Host literals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GanttTriadLiteral {
    /// 最小化目标。 / Minimization objective.
    Minimize,
    /// 零浮点值。 / Floating-point zero.
    Zero,
    /// 一浮点值。 / Floating-point one.
    One,
    /// 连续变量类型。 / Continuous variable kind.
    Continuous,
    /// 二元变量类型。 / Binary variable kind.
    Binary,
}

/// 宿主集合。 / Host collection kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GanttTriadCollection {
    /// 变量顺序列表。 / Variable-order list.
    List,
    /// 有序映射。 / Ordered mapping.
    Map,
}

/// 允许的取值集合。 / Allowed-value sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GanttTriadAllowed {
    /// 变量类型。 / Variable kinds.
    VariableKind,
    /// 约束方向。 / Constraint relations.
    RowRelation,
}

/// 无效快照的原因。 / Invalid-snapshot reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GanttTriadInvalid {
    /// 目标方向不受支持。 / Unsupported objective sense.
    ObjectiveSense,
    /// 变量名重复。 / Duplicate variable name.
    DuplicateVariable,
    /// 变量类型不受支持。 / Unsupported variable kind.
    VariableKind,
    /// 约束名重复。 / Duplicate row name.
    DuplicateRow,
    /// 约束方向不受支持。 / Unsupported row relation.
    RowRelation,
    /// 约束引用未知变量。 / Row references unknown variables.
    UnknownRowVariables,
    /// 目标引用未知变量。 / Objective references unknown variables.
    UnknownObjectiveVariables,
}

/// 已按源顺序物化的快照字段。 / Snapshot fields materialized in source order.
pub struct GanttTriadSnapshot<V> {
    /// 变量顺序。 / Variable order.
    pub variables: V,
    /// 约束系数。 / Constraint coefficients.
    pub constraints: V,
    /// 目标常数。 / Objective constant.
    pub objective_constant: V,
    /// 变量下界。 / Variable lower bounds.
    pub lower_bounds: V,
    /// 变量上界。 / Variable upper bounds.
    pub upper_bounds: V,
    /// 约束右端。 / Constraint right-hand sides.
    pub rhs: V,
    /// 约束方向。 / Constraint relations.
    pub senses: V,
    /// 变量类型。 / Variable types.
    pub variable_types: V,
}

/// 快照输入、集合和结果的宿主协议。 / Host protocols for snapshot inputs, collections and results.
pub trait GanttTriadRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主对象。 / Host value.
    type Value;
    /// 宿主迭代器。 / Host iterator.
    type Iterator;

    /// 保留或替换原局部值。 / Retain or replace an original local.
    fn remember(&mut self, local: GanttTriadLocal, value: &Self::Value) -> Result<(), Self::Error>;
    /// 读取属性。 / Read an attribute.
    fn field(&mut self, object: &Self::Value, name: &str) -> Result<Self::Value, Self::Error>;
    /// 创建宿主常量。 / Create a host literal.
    fn literal(&mut self, literal: GanttTriadLiteral) -> Result<Self::Value, Self::Error>;
    /// 使用宿主不等比较并消费操作数。 / Compare using host inequality, consuming operands.
    fn not_equal(&mut self, left: Self::Value, right: Self::Value) -> Result<bool, Self::Error>;
    /// 使用宿主相等比较并消费操作数。 / Compare using host equality, consuming operands.
    fn equal(&mut self, left: Self::Value, right: Self::Value) -> Result<bool, Self::Error>;
    /// 检查宿主空值身份。 / Check host null identity.
    fn is_none(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 按宿主真值协议判断。 / Apply the host truth protocol.
    fn truth(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 创建空集合。 / Create an empty collection.
    fn collection(&mut self, kind: GanttTriadCollection) -> Result<Self::Value, Self::Error>;
    /// 创建迭代器。 / Create an iterator.
    fn iterator(&mut self, value: &Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 获取下一个对象。 / Get the next value.
    fn next(&mut self, iterator: &mut Self::Iterator) -> Result<Option<Self::Value>, Self::Error>;
    /// 按宿主映射协议判断键是否存在。 / Check a key using the host mapping protocol.
    fn contains(&mut self, map: &Self::Value, key: &Self::Value) -> Result<bool, Self::Error>;
    /// 按宿主集合协议检查允许的取值。 / Check allowed values using the host collection protocol.
    fn allowed(&mut self, set: GanttTriadAllowed, value: &Self::Value)
    -> Result<bool, Self::Error>;
    /// 向宿主列表追加对象。 / Append a value to the host list.
    fn append(&mut self, list: &Self::Value, value: &Self::Value) -> Result<(), Self::Error>;
    /// 写入宿主映射。 / Insert into the host mapping.
    fn insert(
        &mut self,
        map: &Self::Value,
        key: &Self::Value,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 按宿主集合协议构造已知变量。 / Build known variables using the host set protocol.
    fn known_variables(&mut self, variables: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主集合协议计算未知变量。 / Compute unknown variables using the host set protocol.
    fn unknown_variables(
        &mut self,
        object: &Self::Value,
        field: &str,
        known: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 按宿主映射协议复制字段。 / Copy a field using the host mapping protocol.
    fn copy_mapping(
        &mut self,
        object: &Self::Value,
        field: &str,
    ) -> Result<Self::Value, Self::Error>;
    /// 调用宿主可替换的上界接口。 / Call the replaceable host upper-bound interface.
    fn upper_bound(&mut self, variable: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按宿主数值协议创建无穷上界。 / Create infinity using the host numeric protocol.
    fn infinity(&mut self) -> Result<Self::Value, Self::Error>;
    /// 映射无效快照结果。 / Map an invalid-snapshot result.
    fn invalid(
        &mut self,
        reason: GanttTriadInvalid,
        subject: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 构造独立快照及成功结果。 / Construct the detached snapshot and success result.
    fn success(
        &mut self,
        exported: &Self::Value,
        snapshot: &GanttTriadSnapshot<Self::Value>,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按原约定解释缺省上界。 / Interpret a missing upper bound under the existing contract.
pub fn gantt_triad_upper_bound<R: GanttTriadRuntime>(
    runtime: &mut R,
    variable: &R::Value,
) -> Result<R::Value, R::Error> {
    let upper = runtime.field(variable, "upper")?;
    let missing = runtime.is_none(&upper)?;
    drop(upper);
    if !missing {
        return runtime.field(variable, "upper");
    }
    let kind = runtime.field(variable, "kind")?;
    let binary = runtime.literal(GanttTriadLiteral::Binary)?;
    let is_binary = runtime.equal(kind, binary)?;
    if is_binary {
        runtime.literal(GanttTriadLiteral::One)
    } else {
        runtime.infinity()
    }
}

/// 校验并物化线性快照，保留宿主协议及失败顺序。
/// Validate and materialize a linear snapshot while preserving host protocols and failure order.
pub fn materialize_gantt_triad<R: GanttTriadRuntime>(
    runtime: &mut R,
    exported: &R::Value,
    relaxation: &R::Value,
) -> Result<R::Value, R::Error> {
    use GanttTriadCollection as Collection;
    use GanttTriadInvalid as Invalid;
    use GanttTriadLiteral as Literal;
    use GanttTriadLocal as Local;

    let sense = runtime.field(exported, "sense")?;
    let minimize = runtime.literal(Literal::Minimize)?;
    let invalid_sense = runtime.not_equal(sense, minimize)?;
    if invalid_sense {
        return runtime.invalid(Invalid::ObjectiveSense, exported);
    }
    let objective_constant = runtime.field(exported, "constant")?;

    let variables = runtime.collection(Collection::List)?;
    runtime.remember(Local::Variables, &variables)?;
    let lower_bounds = runtime.collection(Collection::Map)?;
    runtime.remember(Local::LowerBounds, &lower_bounds)?;
    let upper_bounds = runtime.collection(Collection::Map)?;
    runtime.remember(Local::UpperBounds, &upper_bounds)?;
    let variable_types = runtime.collection(Collection::Map)?;
    runtime.remember(Local::VariableTypes, &variable_types)?;
    let source_variables = runtime.field(exported, "variables")?;
    let mut iterator = runtime.iterator(&source_variables)?;
    drop(source_variables);
    while let Some(variable) = runtime.next(&mut iterator)? {
        runtime.remember(Local::Variable, &variable)?;
        let name = runtime.field(&variable, "name")?;
        let duplicate = runtime.contains(&variable_types, &name)?;
        drop(name);
        if duplicate {
            return runtime.invalid(Invalid::DuplicateVariable, &variable);
        }
        let kind = runtime.field(&variable, "kind")?;
        let allowed = runtime.allowed(GanttTriadAllowed::VariableKind, &kind)?;
        drop(kind);
        if !allowed {
            return runtime.invalid(Invalid::VariableKind, &variable);
        }
        let name = runtime.field(&variable, "name")?;
        runtime.append(&variables, &name)?;
        drop(name);
        let lower_check = runtime.field(&variable, "lower")?;
        let missing_lower = runtime.is_none(&lower_check)?;
        drop(lower_check);
        let lower = if missing_lower {
            runtime.literal(Literal::Zero)?
        } else {
            runtime.field(&variable, "lower")?
        };
        let name = runtime.field(&variable, "name")?;
        runtime.insert(&lower_bounds, &name, &lower)?;
        drop(name);
        drop(lower);
        let upper = runtime.upper_bound(&variable)?;
        let name = runtime.field(&variable, "name")?;
        runtime.insert(&upper_bounds, &name, &upper)?;
        drop(name);
        drop(upper);
        let kind = if runtime.truth(relaxation)? {
            runtime.literal(Literal::Continuous)?
        } else {
            runtime.field(&variable, "kind")?
        };
        let name = runtime.field(&variable, "name")?;
        runtime.insert(&variable_types, &name, &kind)?;
        drop(name);
        drop(kind);
    }
    drop(iterator);

    let constraints = runtime.collection(Collection::Map)?;
    runtime.remember(Local::Constraints, &constraints)?;
    let rhs = runtime.collection(Collection::Map)?;
    runtime.remember(Local::Rhs, &rhs)?;
    let senses = runtime.collection(Collection::Map)?;
    runtime.remember(Local::Senses, &senses)?;
    let known_variables = runtime.known_variables(&variables)?;
    runtime.remember(Local::KnownVariables, &known_variables)?;
    let source_rows = runtime.field(exported, "rows")?;
    let mut iterator = runtime.iterator(&source_rows)?;
    drop(source_rows);
    while let Some(row) = runtime.next(&mut iterator)? {
        runtime.remember(Local::Row, &row)?;
        let name = runtime.field(&row, "name")?;
        let duplicate = runtime.contains(&constraints, &name)?;
        drop(name);
        if duplicate {
            return runtime.invalid(Invalid::DuplicateRow, &row);
        }
        let relation = runtime.field(&row, "relation")?;
        let allowed = runtime.allowed(GanttTriadAllowed::RowRelation, &relation)?;
        drop(relation);
        if !allowed {
            return runtime.invalid(Invalid::RowRelation, &row);
        }
        let unknown = runtime.unknown_variables(&row, "coefficients", &known_variables)?;
        runtime.remember(Local::Unknown, &unknown)?;
        if runtime.truth(&unknown)? {
            return runtime.invalid(Invalid::UnknownRowVariables, &unknown);
        }
        drop(unknown);
        let coefficients = runtime.copy_mapping(&row, "coefficients")?;
        let name = runtime.field(&row, "name")?;
        runtime.insert(&constraints, &name, &coefficients)?;
        drop(name);
        drop(coefficients);
        let value = runtime.field(&row, "rhs")?;
        let name = runtime.field(&row, "name")?;
        runtime.insert(&rhs, &name, &value)?;
        drop(name);
        drop(value);
        let relation = runtime.field(&row, "relation")?;
        let name = runtime.field(&row, "name")?;
        runtime.insert(&senses, &name, &relation)?;
        drop(name);
        drop(relation);
    }
    drop(iterator);

    let unknown = runtime.unknown_variables(exported, "objective", &known_variables)?;
    runtime.remember(Local::UnknownObjective, &unknown)?;
    if runtime.truth(&unknown)? {
        return runtime.invalid(Invalid::UnknownObjectiveVariables, &unknown);
    }
    runtime.success(
        exported,
        &GanttTriadSnapshot {
            variables,
            constraints,
            objective_constant,
            lower_bounds,
            upper_bounds,
            rhs,
            senses,
            variable_types,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ospf_rust_core::model::{LinearModelRevision, LinearModelRow, LinearVariableState};
    use std::collections::VecDeque;
    use std::convert::Infallible;

    #[test]
    fn external_triad_matches_source_fields_order_and_float_bits() {
        let x = VariableId::standalone(2);
        let flag = VariableId::standalone(1);
        let mut snapshot = LinearModelSnapshot {
            revision: LinearModelRevision {
                owner: 1,
                sequence: 0,
            },
            variables: vec![
                LinearVariableState {
                    variable: x,
                    name: "x".into(),
                    var_type: VariableType::Continuous,
                    lower_bound: None,
                    upper_bound: Some(5.0),
                },
                LinearVariableState {
                    variable: flag,
                    name: "flag".into(),
                    var_type: VariableType::Binary,
                    lower_bound: None,
                    upper_bound: None,
                },
            ],
            rows: vec![LinearModelRow {
                id: "source".into(),
                source_name: "demand".into(),
                coefficients: BTreeMap::from([(x, 1.0), (flag, 2.0)]),
                rhs: 2.0,
                relation: ConstraintRelation::GreaterEqual,
                group_id: None,
                lazy: false,
                priority: 0,
                args: None,
                source_symbol_id: None,
            }],
            objective: BTreeMap::from([(x, 1.0), (flag, 2.0)]),
            objective_constant: -3.25,
            objective_category: ObjectiveCategory::Minimum,
        };
        let mut triad = GanttExternalTriad {
            name: "sample".into(),
            variables: vec!["x".into(), "flag".into()],
            constraints: vec![(
                "demand".into(),
                vec![
                    ("flag".into(), 2.0_f64.to_bits()),
                    ("x".into(), 1.0_f64.to_bits()),
                ],
            )],
            objective: vec![
                ("flag".into(), 2.0_f64.to_bits()),
                ("x".into(), 1.0_f64.to_bits()),
            ],
            objective_constant: (-3.25_f64).to_bits(),
            lower_bounds: vec![
                ("x".into(), f64::NEG_INFINITY.to_bits()),
                ("flag".into(), 0.0_f64.to_bits()),
            ],
            upper_bounds: vec![
                ("x".into(), 5.0_f64.to_bits()),
                ("flag".into(), 1.0_f64.to_bits()),
            ],
            rhs: vec![("demand".into(), 2.0_f64.to_bits())],
            senses: vec![("demand".into(), ">=".into())],
            variable_types: vec![
                ("x".into(), "continuous".into()),
                ("flag".into(), "binary".into()),
            ],
        };
        assert!(matches_gantt_external_triad("sample", &snapshot, &triad));
        triad.objective_constant = 0.0_f64.to_bits();
        assert!(!matches_gantt_external_triad("sample", &snapshot, &triad));
        triad.objective_constant = (-3.25_f64).to_bits();
        triad.lower_bounds[1].1 = (-0.0_f64).to_bits();
        assert!(!matches_gantt_external_triad("sample", &snapshot, &triad));
        triad.lower_bounds[1].1 = 0.0_f64.to_bits();
        snapshot.objective_constant = 0.0;
        triad.objective_constant = (-0.0_f64).to_bits();
        assert!(!matches_gantt_external_triad("sample", &snapshot, &triad));
        triad.objective_constant = 0.0_f64.to_bits();
        triad.constraints[0].1.reverse();
        assert!(!matches_gantt_external_triad("sample", &snapshot, &triad));
    }

    #[derive(Default)]
    struct Host {
        events: Vec<String>,
        maps: usize,
        invalid_sense: bool,
        unknown_row: bool,
        continuous: bool,
    }

    impl GanttTriadRuntime for Host {
        type Error = Infallible;
        type Value = &'static str;
        type Iterator = VecDeque<&'static str>;

        fn remember(&mut self, _: GanttTriadLocal, _: &Self::Value) -> Result<(), Self::Error> {
            Ok(())
        }

        fn field(&mut self, object: &Self::Value, name: &str) -> Result<Self::Value, Self::Error> {
            let value = match (*object, name) {
                ("export", "sense") if self.invalid_sense => "maximize",
                ("export", "sense") => "minimize",
                ("export", "constant") => "zero",
                ("export", "variables") => "source-variables",
                ("export", "rows") => "source-rows",
                ("variable", "name") => "x",
                ("variable", "kind") if self.continuous => "continuous",
                ("variable", "kind") => "binary",
                ("variable", "lower" | "upper") => "none",
                ("row", "name") => "r",
                ("row", "relation") => "<=",
                ("row", "rhs") => "rhs-value",
                _ => panic!("unexpected field {object}.{name}"),
            };
            Ok(value)
        }

        fn literal(&mut self, literal: GanttTriadLiteral) -> Result<Self::Value, Self::Error> {
            Ok(match literal {
                GanttTriadLiteral::Minimize => "minimize",
                GanttTriadLiteral::Zero => "zero",
                GanttTriadLiteral::One => "one",
                GanttTriadLiteral::Continuous => "continuous",
                GanttTriadLiteral::Binary => "binary",
            })
        }

        fn not_equal(
            &mut self,
            left: Self::Value,
            right: Self::Value,
        ) -> Result<bool, Self::Error> {
            Ok(left != right)
        }

        fn equal(&mut self, left: Self::Value, right: Self::Value) -> Result<bool, Self::Error> {
            Ok(left == right)
        }

        fn is_none(&mut self, value: &Self::Value) -> Result<bool, Self::Error> {
            Ok(*value == "none")
        }

        fn truth(&mut self, value: &Self::Value) -> Result<bool, Self::Error> {
            Ok(*value == "unknown" || *value == "relaxed")
        }

        fn collection(&mut self, kind: GanttTriadCollection) -> Result<Self::Value, Self::Error> {
            if kind == GanttTriadCollection::List {
                return Ok("list");
            }
            let value = ["lower", "upper", "types", "constraints", "rhs", "senses"][self.maps];
            self.maps += 1;
            Ok(value)
        }

        fn iterator(&mut self, value: &Self::Value) -> Result<Self::Iterator, Self::Error> {
            Ok(match *value {
                "source-variables" => VecDeque::from(["variable"]),
                "source-rows" => VecDeque::from(["row"]),
                _ => panic!("unexpected iterator {value}"),
            })
        }

        fn next(
            &mut self,
            iterator: &mut Self::Iterator,
        ) -> Result<Option<Self::Value>, Self::Error> {
            Ok(iterator.pop_front())
        }

        fn contains(&mut self, _: &Self::Value, _: &Self::Value) -> Result<bool, Self::Error> {
            Ok(false)
        }

        fn allowed(&mut self, _: GanttTriadAllowed, _: &Self::Value) -> Result<bool, Self::Error> {
            Ok(true)
        }

        fn append(&mut self, _: &Self::Value, value: &Self::Value) -> Result<(), Self::Error> {
            self.events.push(format!("append:{value}"));
            Ok(())
        }

        fn insert(
            &mut self,
            map: &Self::Value,
            key: &Self::Value,
            value: &Self::Value,
        ) -> Result<(), Self::Error> {
            self.events.push(format!("{map}:{key}:{value}"));
            Ok(())
        }

        fn known_variables(&mut self, _: &Self::Value) -> Result<Self::Value, Self::Error> {
            Ok("known")
        }

        fn unknown_variables(
            &mut self,
            _: &Self::Value,
            field: &str,
            _: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push(format!("unknown:{field}"));
            Ok(if field == "coefficients" && self.unknown_row {
                "unknown"
            } else {
                "empty"
            })
        }

        fn copy_mapping(&mut self, _: &Self::Value, _: &str) -> Result<Self::Value, Self::Error> {
            Ok("coefficients")
        }

        fn upper_bound(&mut self, variable: &Self::Value) -> Result<Self::Value, Self::Error> {
            gantt_triad_upper_bound(self, variable)
        }

        fn infinity(&mut self) -> Result<Self::Value, Self::Error> {
            Ok("infinity")
        }

        fn invalid(
            &mut self,
            reason: GanttTriadInvalid,
            _: &Self::Value,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push(format!("invalid:{reason:?}"));
            Ok("invalid")
        }

        fn success(
            &mut self,
            _: &Self::Value,
            _: &GanttTriadSnapshot<Self::Value>,
        ) -> Result<Self::Value, Self::Error> {
            self.events.push("success".into());
            Ok("ok")
        }
    }

    #[test]
    fn materialization_preserves_order_and_relaxed_binary_bound() {
        let mut host = Host::default();
        assert_eq!(
            materialize_gantt_triad(&mut host, &"export", &"relaxed"),
            Ok("ok")
        );
        assert_eq!(
            host.events,
            [
                "append:x",
                "lower:x:zero",
                "upper:x:one",
                "types:x:continuous",
                "unknown:coefficients",
                "constraints:r:coefficients",
                "rhs:r:rhs-value",
                "senses:r:<=",
                "unknown:objective",
                "success",
            ]
        );
    }

    #[test]
    fn invalid_objective_sense_precedes_variable_processing() {
        let mut host = Host {
            invalid_sense: true,
            ..Host::default()
        };
        assert_eq!(
            materialize_gantt_triad(&mut host, &"export", &"normal"),
            Ok("invalid")
        );
        assert_eq!(host.events, ["invalid:ObjectiveSense"]);
    }

    #[test]
    fn unknown_row_precedes_objective_validation() {
        let mut host = Host {
            unknown_row: true,
            ..Host::default()
        };
        assert_eq!(
            materialize_gantt_triad(&mut host, &"export", &"normal"),
            Ok("invalid")
        );
        assert!(host.events.ends_with(&[
            "unknown:coefficients".into(),
            "invalid:UnknownRowVariables".into()
        ]));
        assert!(!host.events.contains(&"unknown:objective".into()));
    }

    #[test]
    fn absent_continuous_upper_bound_uses_host_infinity() {
        let mut host = Host {
            continuous: true,
            ..Host::default()
        };
        assert_eq!(
            gantt_triad_upper_bound(&mut host, &"variable"),
            Ok("infinity")
        );
    }
}
