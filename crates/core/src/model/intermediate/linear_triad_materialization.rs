//! 线性三角模型外部求解器物化计划。
//! Linear triad model materialization plan for external solvers.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

/// 外部求解器支持的变量类型。
/// Variable type supported by the external solver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinearTriadMaterializedVariableType {
    /// 连续变量。
    /// Continuous variable.
    Continuous,
    /// 整数变量。
    /// Integer variable.
    Integer,
    /// 二元变量。
    /// Binary variable.
    Binary,
}

impl LinearTriadMaterializedVariableType {
    /// 返回稳定的小写名称。
    /// Return the stable lowercase name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Continuous => "continuous",
            Self::Integer => "integer",
            Self::Binary => "binary",
        }
    }
}

/// 外部求解器物化后的约束方向。
/// Constraint sense after materialization for the external solver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinearTriadMaterializedConstraintSense {
    /// 小于或等于。
    /// Less than or equal.
    LessEqual,
    /// 大于或等于。
    /// Greater than or equal.
    GreaterEqual,
    /// 等于。
    /// Equal.
    Equal,
}

impl LinearTriadMaterializedConstraintSense {
    /// 返回稳定的约束方向名称。
    /// Return the stable constraint-sense name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LessEqual => "<=",
            Self::GreaterEqual => ">=",
            Self::Equal => "==",
        }
    }
}

/// Python 传输 DTO 中的线性三角模型快照。
/// Linear triad model snapshot from the Python transport DTO.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearTriadMaterializationInput {
    /// 模型名称。
    /// Model name.
    pub name: String,
    /// 显式声明的变量顺序。
    /// Explicitly declared variable order.
    pub variables: Vec<String>,
    /// 变量类型覆盖项，按映射顺序传入。
    /// Variable-type overrides in mapping order.
    pub variable_types: Vec<(String, String)>,
    /// 下界覆盖项，按映射顺序传入。
    /// Lower-bound overrides in mapping order.
    pub lower_bounds: Vec<(String, f64)>,
    /// 上界覆盖项，按映射顺序传入。
    /// Upper-bound overrides in mapping order.
    pub upper_bounds: Vec<(String, f64)>,
    /// 目标系数项，按映射顺序传入。
    /// Objective terms in mapping order.
    pub objective: Vec<(String, f64)>,
    /// 目标常数。
    /// Objective constant.
    pub objective_constant: f64,
    /// 约束行，按映射顺序传入。
    /// Constraint rows in mapping order.
    pub constraints: Vec<(String, Vec<(String, f64)>)>,
    /// 约束右端项，按映射顺序传入。
    /// Constraint right-hand sides in mapping order.
    pub rhs: Vec<(String, f64)>,
    /// 约束方向，按映射顺序传入。
    /// Constraint senses in mapping order.
    pub senses: Vec<(String, String)>,
}

/// 一个已校验变量的物化描述。
/// Materialization description of one validated variable.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearTriadMaterializedVariable {
    /// 变量名称。
    /// Variable name.
    pub name: String,
    /// 变量类型。
    /// Variable type.
    pub variable_type: LinearTriadMaterializedVariableType,
    /// 变量下界。
    /// Variable lower bound.
    pub lower_bound: f64,
    /// 变量上界。
    /// Variable upper bound.
    pub upper_bound: f64,
}

/// 目标函数或约束行中的一个已有变量系数。
/// Coefficient of an existing variable in an objective or constraint row.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearTriadMaterializedTerm {
    /// 变量名称。
    /// Variable name.
    pub variable: String,
    /// 有限系数。
    /// Finite coefficient.
    pub coefficient: f64,
}

/// 一条已校验约束的物化描述。
/// Materialization description of one validated constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearTriadMaterializedConstraint {
    /// 约束名称。
    /// Constraint name.
    pub name: String,
    /// 规范化约束方向。
    /// Normalized constraint sense.
    pub sense: LinearTriadMaterializedConstraintSense,
    /// 有限右端项。
    /// Finite right-hand side.
    pub rhs: f64,
    /// 按输入顺序排列的系数项。
    /// Terms in input order.
    pub terms: Vec<LinearTriadMaterializedTerm>,
}

/// 可直接翻译为外部求解器 SDK 调用的模型物化计划。
/// Model materialization plan that can be translated directly into external-solver SDK calls.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearTriadMaterializationPlan {
    /// 模型名称。
    /// Model name.
    pub name: String,
    /// 按最终构造顺序排列的变量。
    /// Variables in final construction order.
    pub variables: Vec<LinearTriadMaterializedVariable>,
    /// 按输入顺序排列的目标系数项。
    /// Objective terms in input order.
    pub objective: Vec<LinearTriadMaterializedTerm>,
    /// 有限目标常数。
    /// Finite objective constant.
    pub objective_constant: f64,
    /// 按输入顺序排列的约束。
    /// Constraints in input order.
    pub constraints: Vec<LinearTriadMaterializedConstraint>,
}

/// 线性三角模型物化计划失败。
/// Failure while planning linear-triad materialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinearTriadMaterializationError {
    /// 模型没有变量。
    /// The model has no variables.
    NoVariables,
    /// 显式变量列表包含重复项。
    /// The explicit variable list contains a duplicate.
    DuplicateVariable(String),
    /// 变量名必须是非空字符串。
    /// Variable names must be non-empty strings.
    InvalidVariableName,
    /// 变量类型引用了未知变量。
    /// Variable types reference unknown variables.
    UnknownVariableTypes(Vec<String>),
    /// 变量类型不受支持。
    /// The variable type is not supported.
    UnsupportedVariableType(String),
    /// 变量下界为 NaN。
    /// The variable lower bound is NaN.
    LowerBoundMustNotBeNan(String),
    /// 变量上界为 NaN。
    /// The variable upper bound is NaN.
    UpperBoundMustNotBeNan(String),
    /// 下界大于上界。
    /// The lower bound exceeds the upper bound.
    LowerBoundExceedsUpperBound(String),
    /// 二元变量边界不在 `[0, 1]` 内。
    /// Binary-variable bounds are not within `[0, 1]`.
    BinaryBoundsOutsideUnitInterval(String),
    /// 目标系数不是有限数。
    /// An objective coefficient is not finite.
    NonFiniteObjectiveCoefficient(String),
    /// 目标常数不是有限数。
    /// The objective constant is not finite.
    NonFiniteObjectiveConstant,
    /// 约束名必须是非空字符串。
    /// Constraint names must be non-empty strings.
    InvalidConstraintName,
    /// 约束系数不是有限数。
    /// A constraint coefficient is not finite.
    NonFiniteConstraintCoefficient {
        /// 约束名称。
        /// Constraint name.
        constraint: String,
        /// 变量名称。
        /// Variable name.
        variable: String,
    },
    /// 约束右端项不是有限数。
    /// A constraint right-hand side is not finite.
    NonFiniteRightHandSide(String),
    /// 约束方向不受支持。
    /// The constraint sense is not supported.
    UnsupportedConstraintSense(String),
}

impl fmt::Display for LinearTriadMaterializationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoVariables => {
                write!(
                    formatter,
                    "线性三元组模型没有变量 / linear triad model has no variables"
                )
            }
            Self::DuplicateVariable(name) => {
                write!(formatter, "重复变量名 / duplicate variable name: {name}")
            }
            Self::InvalidVariableName => {
                write!(
                    formatter,
                    "变量名必须是非空字符串 / variable names must be non-empty strings"
                )
            }
            Self::UnknownVariableTypes(names) => write!(
                formatter,
                "变量类型引用未知变量 / variable types reference unknown variables: {}",
                names.join(", ")
            ),
            Self::UnsupportedVariableType(value) => {
                write!(
                    formatter,
                    "不支持的变量类型 / unsupported variable type: {value}"
                )
            }
            Self::LowerBoundMustNotBeNan(name) => {
                write!(
                    formatter,
                    "变量下界不能为 NaN / lower bound must not be NaN: {name}"
                )
            }
            Self::UpperBoundMustNotBeNan(name) => {
                write!(
                    formatter,
                    "变量上界不能为 NaN / upper bound must not be NaN: {name}"
                )
            }
            Self::LowerBoundExceedsUpperBound(name) => write!(
                formatter,
                "变量下界大于上界 / lower bound exceeds upper bound: {name}"
            ),
            Self::BinaryBoundsOutsideUnitInterval(name) => write!(
                formatter,
                "二元变量边界必须在 [0, 1] 内 / binary bounds must be within [0, 1]: {name}"
            ),
            Self::NonFiniteObjectiveCoefficient(name) => write!(
                formatter,
                "目标系数必须有限 / objective coefficient must be finite: {name}"
            ),
            Self::NonFiniteObjectiveConstant => write!(
                formatter,
                "目标常数必须有限 / objective constant must be finite"
            ),
            Self::InvalidConstraintName => write!(
                formatter,
                "约束名必须是非空字符串 / constraint names must be non-empty strings"
            ),
            Self::NonFiniteConstraintCoefficient {
                constraint,
                variable,
            } => write!(
                formatter,
                "约束系数必须有限 / constraint coefficient must be finite: {constraint}.{variable}"
            ),
            Self::NonFiniteRightHandSide(name) => write!(
                formatter,
                "约束右端项必须有限 / right-hand side must be finite: {name}"
            ),
            Self::UnsupportedConstraintSense(value) => write!(
                formatter,
                "不支持的约束方向 / unsupported constraint sense: {value}"
            ),
        }
    }
}

impl std::error::Error for LinearTriadMaterializationError {}

fn normalize_variable_type(
    value: &str,
) -> Result<LinearTriadMaterializedVariableType, LinearTriadMaterializationError> {
    match value.trim().to_lowercase().as_str() {
        "continuous" => Ok(LinearTriadMaterializedVariableType::Continuous),
        "integer" => Ok(LinearTriadMaterializedVariableType::Integer),
        "binary" => Ok(LinearTriadMaterializedVariableType::Binary),
        _ => Err(LinearTriadMaterializationError::UnsupportedVariableType(
            value.to_string(),
        )),
    }
}

fn normalize_constraint_sense(
    value: &str,
) -> Result<LinearTriadMaterializedConstraintSense, LinearTriadMaterializationError> {
    match value {
        "<" | "<=" | "=<" => Ok(LinearTriadMaterializedConstraintSense::LessEqual),
        ">" | ">=" | "=>" => Ok(LinearTriadMaterializedConstraintSense::GreaterEqual),
        "=" | "==" => Ok(LinearTriadMaterializedConstraintSense::Equal),
        _ => Err(LinearTriadMaterializationError::UnsupportedConstraintSense(
            value.to_string(),
        )),
    }
}

fn append_referenced_variable(
    name: &str,
    variables: &mut Vec<String>,
    seen: &mut HashSet<String>,
) -> Result<(), LinearTriadMaterializationError> {
    if name.is_empty() {
        return Err(LinearTriadMaterializationError::InvalidVariableName);
    }
    if seen.insert(name.to_string()) {
        variables.push(name.to_string());
    }
    Ok(())
}

fn latest_values<V: Clone>(entries: &[(String, V)]) -> HashMap<String, V> {
    entries
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// 校验 Python 线性三角模型快照并生成外部求解器物化计划。
/// Validate a Python linear-triad snapshot and build an external-solver materialization plan.
pub fn plan_linear_triad_materialization(
    input: &LinearTriadMaterializationInput,
) -> Result<LinearTriadMaterializationPlan, LinearTriadMaterializationError> {
    let mut variable_names = Vec::new();
    let mut seen_variables = HashSet::new();

    for name in &input.variables {
        if name.is_empty() {
            return Err(LinearTriadMaterializationError::InvalidVariableName);
        }
        if !seen_variables.insert(name.clone()) {
            return Err(LinearTriadMaterializationError::DuplicateVariable(
                name.clone(),
            ));
        }
        variable_names.push(name.clone());
    }

    for (name, _) in &input.objective {
        append_referenced_variable(name, &mut variable_names, &mut seen_variables)?;
    }
    for (name, _) in &input.lower_bounds {
        append_referenced_variable(name, &mut variable_names, &mut seen_variables)?;
    }
    for (name, _) in &input.upper_bounds {
        append_referenced_variable(name, &mut variable_names, &mut seen_variables)?;
    }
    for (_, terms) in &input.constraints {
        for (name, _) in terms {
            append_referenced_variable(name, &mut variable_names, &mut seen_variables)?;
        }
    }

    if variable_names.is_empty() {
        return Err(LinearTriadMaterializationError::NoVariables);
    }

    let unknown_variable_types = input
        .variable_types
        .iter()
        .map(|(name, _)| name)
        .filter(|name| !seen_variables.contains(*name))
        .cloned()
        .collect::<BTreeSet<_>>();
    if !unknown_variable_types.is_empty() {
        return Err(LinearTriadMaterializationError::UnknownVariableTypes(
            unknown_variable_types.into_iter().collect(),
        ));
    }

    let variable_types = latest_values(&input.variable_types);
    let lower_bounds = latest_values(&input.lower_bounds);
    let upper_bounds = latest_values(&input.upper_bounds);
    let mut variables = Vec::with_capacity(variable_names.len());

    for name in variable_names {
        let variable_type = match variable_types.get(&name) {
            Some(value) => normalize_variable_type(value)?,
            None => LinearTriadMaterializedVariableType::Continuous,
        };
        let lower_bound = lower_bounds.get(&name).copied().unwrap_or(0.0);
        if lower_bound.is_nan() {
            return Err(LinearTriadMaterializationError::LowerBoundMustNotBeNan(
                name,
            ));
        }
        let upper_bound = upper_bounds.get(&name).copied().unwrap_or_else(|| {
            if variable_type == LinearTriadMaterializedVariableType::Binary {
                1.0
            } else {
                f64::INFINITY
            }
        });
        if upper_bound.is_nan() {
            return Err(LinearTriadMaterializationError::UpperBoundMustNotBeNan(
                name,
            ));
        }
        if lower_bound > upper_bound {
            return Err(LinearTriadMaterializationError::LowerBoundExceedsUpperBound(name));
        }
        if variable_type == LinearTriadMaterializedVariableType::Binary
            && !(lower_bound.is_finite()
                && upper_bound.is_finite()
                && 0.0 <= lower_bound
                && lower_bound <= upper_bound
                && upper_bound <= 1.0)
        {
            return Err(LinearTriadMaterializationError::BinaryBoundsOutsideUnitInterval(name));
        }
        variables.push(LinearTriadMaterializedVariable {
            name,
            variable_type,
            lower_bound,
            upper_bound,
        });
    }

    let mut objective = Vec::with_capacity(input.objective.len());
    for (variable, coefficient) in &input.objective {
        if !coefficient.is_finite() {
            return Err(
                LinearTriadMaterializationError::NonFiniteObjectiveCoefficient(variable.clone()),
            );
        }
        objective.push(LinearTriadMaterializedTerm {
            variable: variable.clone(),
            coefficient: *coefficient,
        });
    }
    if !input.objective_constant.is_finite() {
        return Err(LinearTriadMaterializationError::NonFiniteObjectiveConstant);
    }

    let rhs_values = latest_values(&input.rhs);
    let sense_values = latest_values(&input.senses);
    let mut constraints = Vec::with_capacity(input.constraints.len());
    for (name, input_terms) in &input.constraints {
        if name.is_empty() {
            return Err(LinearTriadMaterializationError::InvalidConstraintName);
        }
        let mut terms = Vec::with_capacity(input_terms.len());
        for (variable, coefficient) in input_terms {
            if !coefficient.is_finite() {
                return Err(
                    LinearTriadMaterializationError::NonFiniteConstraintCoefficient {
                        constraint: name.clone(),
                        variable: variable.clone(),
                    },
                );
            }
            terms.push(LinearTriadMaterializedTerm {
                variable: variable.clone(),
                coefficient: *coefficient,
            });
        }
        let rhs = rhs_values.get(name).copied().unwrap_or(0.0);
        if !rhs.is_finite() {
            return Err(LinearTriadMaterializationError::NonFiniteRightHandSide(
                name.clone(),
            ));
        }
        let sense = match sense_values.get(name) {
            Some(value) => normalize_constraint_sense(value)?,
            None => LinearTriadMaterializedConstraintSense::LessEqual,
        };
        constraints.push(LinearTriadMaterializedConstraint {
            name: name.clone(),
            sense,
            rhs,
            terms,
        });
    }

    Ok(LinearTriadMaterializationPlan {
        name: input.name.clone(),
        variables,
        objective,
        objective_constant: input.objective_constant,
        constraints,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> LinearTriadMaterializationInput {
        LinearTriadMaterializationInput {
            name: "triad".to_string(),
            variables: vec!["x".to_string(), "y".to_string()],
            variable_types: Vec::new(),
            lower_bounds: Vec::new(),
            upper_bounds: Vec::new(),
            objective: Vec::new(),
            objective_constant: 0.0,
            constraints: Vec::new(),
            rhs: Vec::new(),
            senses: Vec::new(),
        }
    }

    #[test]
    fn variables_follow_input_order_and_only_declared_duplicates_fail() {
        let mut model = input();
        model.objective = vec![("y".to_string(), 1.0), ("objective_only".to_string(), 2.0)];
        model.lower_bounds = vec![("lower_only".to_string(), -1.0), ("x".to_string(), -2.0)];
        model.upper_bounds = vec![("upper_only".to_string(), 3.0), ("x".to_string(), 4.0)];
        model.constraints = vec![(
            "c1".to_string(),
            vec![("y".to_string(), 1.0), ("constraint_only".to_string(), 1.0)],
        )];

        let plan = plan_linear_triad_materialization(&model).unwrap();

        assert_eq!(
            plan.variables
                .iter()
                .map(|variable| variable.name.as_str())
                .collect::<Vec<_>>(),
            [
                "x",
                "y",
                "objective_only",
                "lower_only",
                "upper_only",
                "constraint_only",
            ]
        );

        model.variables = vec!["x".to_string(), "x".to_string()];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::DuplicateVariable(
                "x".to_string()
            ))
        );
    }

    #[test]
    fn referenced_variables_can_define_an_empty_explicit_variable_list() {
        let mut model = input();
        model.variables.clear();
        model.objective = vec![("objective_only".to_string(), 2.0)];
        model.constraints = vec![("c1".to_string(), vec![("constraint_only".to_string(), 1.0)])];

        let plan = plan_linear_triad_materialization(&model).unwrap();

        assert_eq!(
            plan.variables
                .iter()
                .map(|variable| variable.name.as_str())
                .collect::<Vec<_>>(),
            ["objective_only", "constraint_only"]
        );
    }

    #[test]
    fn variable_types_define_default_bounds_and_accept_whitespace_and_case() {
        let mut model = input();
        model.variable_types = vec![
            ("x".to_string(), " InTeGeR ".to_string()),
            ("y".to_string(), "BINARY".to_string()),
        ];

        let plan = plan_linear_triad_materialization(&model).unwrap();

        assert_eq!(
            plan.variables,
            [
                LinearTriadMaterializedVariable {
                    name: "x".to_string(),
                    variable_type: LinearTriadMaterializedVariableType::Integer,
                    lower_bound: 0.0,
                    upper_bound: f64::INFINITY,
                },
                LinearTriadMaterializedVariable {
                    name: "y".to_string(),
                    variable_type: LinearTriadMaterializedVariableType::Binary,
                    lower_bound: 0.0,
                    upper_bound: 1.0,
                },
            ]
        );
    }

    #[test]
    fn objective_constraints_and_sense_aliases_preserve_order_and_defaults() {
        let mut model = input();
        model.objective = vec![("y".to_string(), 2.0), ("x".to_string(), 3.0)];
        model.objective_constant = 5.0;
        model.constraints = vec![
            (
                "less".to_string(),
                vec![("y".to_string(), 4.0), ("x".to_string(), 5.0)],
            ),
            ("default".to_string(), vec![("x".to_string(), 1.0)]),
            ("greater".to_string(), vec![("y".to_string(), 1.0)]),
            ("equal".to_string(), vec![("x".to_string(), 1.0)]),
        ];
        model.senses = vec![
            ("less".to_string(), "=<".to_string()),
            ("greater".to_string(), "=>".to_string()),
            ("equal".to_string(), "=".to_string()),
        ];

        let plan = plan_linear_triad_materialization(&model).unwrap();

        assert_eq!(
            plan.objective
                .iter()
                .map(|term| (term.variable.as_str(), term.coefficient))
                .collect::<Vec<_>>(),
            [("y", 2.0), ("x", 3.0)]
        );
        assert_eq!(plan.objective_constant, 5.0);
        assert_eq!(
            plan.constraints
                .iter()
                .map(|constraint| (constraint.name.as_str(), constraint.sense))
                .collect::<Vec<_>>(),
            [
                ("less", LinearTriadMaterializedConstraintSense::LessEqual),
                ("default", LinearTriadMaterializedConstraintSense::LessEqual),
                (
                    "greater",
                    LinearTriadMaterializedConstraintSense::GreaterEqual
                ),
                ("equal", LinearTriadMaterializedConstraintSense::Equal),
            ]
        );
        assert_eq!(
            plan.constraints[0]
                .terms
                .iter()
                .map(|term| (term.variable.as_str(), term.coefficient))
                .collect::<Vec<_>>(),
            [("y", 4.0), ("x", 5.0)]
        );
        assert_eq!(plan.constraints[0].rhs, 0.0);
    }

    #[test]
    fn every_published_sense_alias_has_one_stable_materialized_form() {
        for (input_sense, expected) in [
            ("<", LinearTriadMaterializedConstraintSense::LessEqual),
            ("<=", LinearTriadMaterializedConstraintSense::LessEqual),
            ("=<", LinearTriadMaterializedConstraintSense::LessEqual),
            (">", LinearTriadMaterializedConstraintSense::GreaterEqual),
            (">=", LinearTriadMaterializedConstraintSense::GreaterEqual),
            ("=>", LinearTriadMaterializedConstraintSense::GreaterEqual),
            ("=", LinearTriadMaterializedConstraintSense::Equal),
            ("==", LinearTriadMaterializedConstraintSense::Equal),
        ] {
            let mut model = input();
            model.constraints = vec![("c1".to_string(), vec![("x".to_string(), 1.0)])];
            model.senses = vec![("c1".to_string(), input_sense.to_string())];

            let plan = plan_linear_triad_materialization(&model).unwrap();

            assert_eq!(plan.constraints[0].sense, expected);
        }
    }

    #[test]
    fn unknown_variable_types_are_reported_in_sorted_order() {
        let mut model = input();
        model.variable_types = vec![
            ("z".to_string(), "binary".to_string()),
            ("a".to_string(), "integer".to_string()),
        ];

        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::UnknownVariableTypes(vec![
                "a".to_string(),
                "z".to_string()
            ]))
        );
    }

    #[test]
    fn invalid_bounds_types_and_coefficients_are_rejected() {
        let mut model = input();
        model.variable_types = vec![("x".to_string(), "semi_integer".to_string())];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::UnsupportedVariableType(
                "semi_integer".to_string()
            ))
        );

        let mut model = input();
        model.lower_bounds = vec![("x".to_string(), f64::NAN)];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::LowerBoundMustNotBeNan(
                "x".to_string()
            ))
        );

        let mut model = input();
        model.lower_bounds = vec![("x".to_string(), 2.0)];
        model.upper_bounds = vec![("x".to_string(), 1.0)];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::LowerBoundExceedsUpperBound("x".to_string()))
        );

        let mut model = input();
        model.variable_types = vec![("y".to_string(), "binary".to_string())];
        model.upper_bounds = vec![("y".to_string(), 2.0)];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::BinaryBoundsOutsideUnitInterval("y".to_string()))
        );

        let mut model = input();
        model.objective = vec![("x".to_string(), f64::INFINITY)];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::NonFiniteObjectiveCoefficient("x".to_string()))
        );

        let mut model = input();
        model.objective_constant = f64::NAN;
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::NonFiniteObjectiveConstant)
        );

        let mut model = input();
        model.constraints = vec![("c1".to_string(), vec![("x".to_string(), f64::NAN)])];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(
                LinearTriadMaterializationError::NonFiniteConstraintCoefficient {
                    constraint: "c1".to_string(),
                    variable: "x".to_string(),
                }
            )
        );

        let mut model = input();
        model.constraints = vec![("c1".to_string(), vec![("x".to_string(), 1.0)])];
        model.rhs = vec![("c1".to_string(), f64::INFINITY)];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::NonFiniteRightHandSide(
                "c1".to_string()
            ))
        );

        let mut model = input();
        model.constraints = vec![("c1".to_string(), vec![("x".to_string(), 1.0)])];
        model.senses = vec![("c1".to_string(), "!=".to_string())];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::UnsupportedConstraintSense(
                "!=".to_string()
            ))
        );

        let mut model = input();
        model.constraints = vec![(String::new(), vec![("x".to_string(), 1.0)])];
        assert_eq!(
            plan_linear_triad_materialization(&model),
            Err(LinearTriadMaterializationError::InvalidConstraintName)
        );
    }
}
