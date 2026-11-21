//! 宿主表达式树的规范化与布尔求值。
//! Host expression tree normalization and boolean evaluation.
//!
//! 本模块负责结构遍历和折叠决策，具体的宿主值运算通过 [`HostExpressionRuntime`] 回调。
//! This module owns structural traversal and folding decisions, while concrete host-value
//! operations are supplied through [`HostExpressionRuntime`].

/// 宿主二元运算符。
/// Host binary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostBinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    And,
    Or,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

/// 宿主一元运算符。
/// Host unary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostUnaryOperator {
    Negate,
    Not,
}

/// 由宿主解码后的表达式树。
/// Expression tree decoded by the host.
///
/// `T` 是宿主节点或值句柄。叶节点可代表常量、引用或自定义表达式；Rust 只负责结构，
/// 不规定句柄内部的对象协议。
/// `T` is a host node or value handle. Leaves may represent constants, references, or
/// custom expressions; Rust owns the structure and does not prescribe the handle protocol.
#[derive(Debug, Clone, PartialEq)]
pub enum HostExpression<T> {
    /// 可参与常量折叠判断的常量节点。
    /// Constant node eligible for structural constant-folding decisions.
    Constant(T),
    /// 由常量折叠产生的值，需要由宿主重新包装为常量节点。
    /// Value produced by constant folding, to be repackaged as a constant node by the host.
    FoldedConstant(T),
    /// 路径引用节点。
    /// Path-reference node.
    Reference(T),
    /// 宿主定义的不透明表达式节点。
    /// Host-defined opaque expression node.
    Custom(T),
    /// 二元表达式。
    /// Binary expression.
    Binary {
        /// 原始宿主节点，用于在整棵子树为常量时调用宿主求值。
        /// Original host node, used to evaluate the subtree when every child is constant.
        source: T,
        operator: HostBinaryOperator,
        left: Box<HostExpression<T>>,
        right: Box<HostExpression<T>>,
    },
    /// 一元表达式。
    /// Unary expression.
    Unary {
        /// 原始宿主节点，用于在整棵子树为常量时调用宿主求值。
        /// Original host node, used to evaluate the subtree when every child is constant.
        source: T,
        operator: HostUnaryOperator,
        operand: Box<HostExpression<T>>,
    },
    /// 布尔表达式包装节点。
    /// Boolean-expression adapter node.
    BooleanAdapter { inner: Box<HostExpression<T>> },
}

impl<T> HostExpression<T> {
    /// 判断节点是否属于宿主常量折叠域。
    /// Check whether the node belongs to the host constant-folding domain.
    pub fn is_constant(&self) -> bool {
        match self {
            Self::Constant(_) | Self::FoldedConstant(_) => true,
            Self::Reference(_) | Self::Custom(_) | Self::BooleanAdapter { .. } => false,
            Self::Binary { left, right, .. } => left.is_constant() && right.is_constant(),
            Self::Unary { operand, .. } => operand.is_constant(),
        }
    }
}

/// 宿主表达式值协议。
/// Host expression value protocol.
///
/// 实现方保留任意值、对象身份、异常和真值语义；本模块只规定遍历顺序与折叠边界。
/// Implementors retain arbitrary values, object identity, exceptions, and truthiness;
/// this module only prescribes traversal order and the folding boundary.
pub trait HostExpressionRuntime<T> {
    /// 宿主求值错误。
    /// Host evaluation error.
    type Error;

    /// 求值一个叶节点。
    /// Evaluate a leaf node.
    fn evaluate_leaf(&mut self, source: &T) -> Result<T, Self::Error>;

    /// 按宿主语义求值一棵已确认全为常量的二元或一元子树。
    /// Evaluate a binary or unary subtree already proven constant under host semantics.
    fn evaluate_constant_expression(&mut self, source: &T) -> Result<T, Self::Error>;

    /// 按宿主协议应用二元运算符。
    /// Apply a binary operator through the host protocol.
    fn apply_binary(
        &mut self,
        operator: HostBinaryOperator,
        left: &T,
        right: &T,
    ) -> Result<T, Self::Error>;

    /// 按宿主协议应用一元运算符。
    /// Apply a unary operator through the host protocol.
    fn apply_unary(&mut self, operator: HostUnaryOperator, operand: &T) -> Result<T, Self::Error>;

    /// 按宿主协议获取布尔真值。
    /// Obtain a boolean truth value through the host protocol.
    fn to_boolean(&mut self, value: &T) -> Result<bool, Self::Error>;
}

/// 宿主表达式序列化协议。
/// Host expression serialization protocol.
///
/// Rust 负责结构遍历、括号和运算符符号；实现方只负责把叶节点转换为自身文本表示。
/// Rust owns structural traversal, parentheses, and operator symbols; implementors only
/// convert leaf nodes to their host-specific textual representation.
pub trait HostExpressionSerializationRuntime<T> {
    /// 宿主序列化错误。
    /// Host serialization error.
    type Error;

    /// 序列化常量叶节点。
    /// Serialize a constant leaf.
    fn serialize_constant(&mut self, source: &T) -> Result<String, Self::Error>;

    /// 序列化引用叶节点。
    /// Serialize a reference leaf.
    fn serialize_reference(&mut self, source: &T) -> Result<String, Self::Error>;

    /// 序列化宿主自定义叶节点。
    /// Serialize a host-defined custom leaf.
    fn serialize_custom(&mut self, source: &T) -> Result<String, Self::Error>;
}

fn binary_operator_serialization_symbol(operator: HostBinaryOperator) -> &'static str {
    match operator {
        HostBinaryOperator::Add => "+",
        HostBinaryOperator::Subtract => "-",
        HostBinaryOperator::Multiply => "*",
        HostBinaryOperator::Divide => "/",
        HostBinaryOperator::And => "&&",
        HostBinaryOperator::Or => "||",
        HostBinaryOperator::Equal => "==",
        HostBinaryOperator::NotEqual => "!=",
        HostBinaryOperator::Less => "<",
        HostBinaryOperator::LessOrEqual => "<=",
        HostBinaryOperator::Greater => ">",
        HostBinaryOperator::GreaterOrEqual => ">=",
    }
}

fn unary_operator_serialization_symbol(operator: HostUnaryOperator) -> &'static str {
    match operator {
        HostUnaryOperator::Negate => "-",
        HostUnaryOperator::Not => "!",
    }
}

/// 将宿主表达式树序列化为前缀 S-表达式。
/// Serialize a host expression tree as a prefix S-expression.
pub fn serialize_host_expression<T, R>(
    expression: &HostExpression<T>,
    runtime: &mut R,
) -> Result<String, R::Error>
where
    R: HostExpressionSerializationRuntime<T>,
{
    match expression {
        HostExpression::Constant(source) | HostExpression::FoldedConstant(source) => {
            runtime.serialize_constant(source)
        }
        HostExpression::Reference(source) => runtime.serialize_reference(source),
        HostExpression::Custom(source) => runtime.serialize_custom(source),
        HostExpression::Binary {
            operator,
            left,
            right,
            ..
        } => {
            let left = serialize_host_expression(left, runtime)?;
            let right = serialize_host_expression(right, runtime)?;
            Ok(format!(
                "({} {} {})",
                binary_operator_serialization_symbol(*operator),
                left,
                right
            ))
        }
        HostExpression::Unary {
            operator, operand, ..
        } => {
            let operand = serialize_host_expression(operand, runtime)?;
            Ok(format!(
                "({} {})",
                unary_operator_serialization_symbol(*operator),
                operand
            ))
        }
        HostExpression::BooleanAdapter { inner } => serialize_host_expression(inner, runtime),
    }
}

/// 递归规范化宿主表达式树。
/// Recursively normalize a host expression tree.
///
/// 叶节点保持原有宿主句柄。二元或一元子树只在所有子节点都属于常量域时调用
/// [`HostExpressionRuntime::evaluate_constant_expression`]；否则保留运算节点并重建子树。
/// Leaf handles are preserved. Binary and unary subtrees call
/// [`HostExpressionRuntime::evaluate_constant_expression`] only when every child belongs to
/// the constant domain; otherwise the operator node is retained with rebuilt children.
pub fn normalize_host_expression<T, R>(
    expression: HostExpression<T>,
    runtime: &mut R,
) -> Result<HostExpression<T>, R::Error>
where
    R: HostExpressionRuntime<T>,
{
    match expression {
        HostExpression::Constant(source) => Ok(HostExpression::Constant(source)),
        HostExpression::FoldedConstant(value) => Ok(HostExpression::FoldedConstant(value)),
        HostExpression::Reference(source) => Ok(HostExpression::Reference(source)),
        HostExpression::Custom(source) => Ok(HostExpression::Custom(source)),
        HostExpression::Binary {
            source,
            operator,
            left,
            right,
        } => {
            let left = normalize_host_expression(*left, runtime)?;
            let right = normalize_host_expression(*right, runtime)?;
            if left.is_constant() && right.is_constant() {
                runtime
                    .evaluate_constant_expression(&source)
                    .map(HostExpression::FoldedConstant)
            } else {
                Ok(HostExpression::Binary {
                    source,
                    operator,
                    left: Box::new(left),
                    right: Box::new(right),
                })
            }
        }
        HostExpression::Unary {
            source,
            operator,
            operand,
        } => {
            let operand = normalize_host_expression(*operand, runtime)?;
            if operand.is_constant() {
                runtime
                    .evaluate_constant_expression(&source)
                    .map(HostExpression::FoldedConstant)
            } else {
                Ok(HostExpression::Unary {
                    source,
                    operator,
                    operand: Box::new(operand),
                })
            }
        }
        HostExpression::BooleanAdapter { inner } => {
            let normalized = normalize_host_expression(*inner, runtime)?;
            if matches!(normalized, HostExpression::BooleanAdapter { .. }) {
                Ok(normalized)
            } else {
                Ok(HostExpression::BooleanAdapter {
                    inner: Box::new(normalized),
                })
            }
        }
    }
}

/// 按宿主语义求值表达式并返回布尔结果。
/// Evaluate an expression through the host protocol and return a boolean result.
///
/// 子节点最先求值，随后才应用父运算符；这保留了宿主二元节点既有的先求两侧、再应用
/// `and`/`or` 的顺序。
/// Children are evaluated first and the parent operator is applied afterwards. This preserves
/// the host binary-node order of evaluating both sides before applying `and`/`or`.
pub fn evaluate_host_boolean<T, R>(
    expression: &HostExpression<T>,
    runtime: &mut R,
) -> Result<bool, R::Error>
where
    R: HostExpressionRuntime<T>,
{
    let value = evaluate_host_value(expression, runtime)?;
    runtime.to_boolean(&value)
}

/// 按宿主语义求值表达式并返回原始宿主值。
/// Evaluate an expression through the host protocol and return the original host value.
///
/// 本入口不执行布尔转换，适用于需要保留任意对象身份、容器、精确数值或非布尔
/// 运算结果的公开表达式节点。
/// This entry performs no boolean conversion and is suitable for public expression nodes
/// that must retain arbitrary object identity, containers, exact values, or non-boolean
/// operation results.
pub fn evaluate_host_expression<T, R>(
    expression: &HostExpression<T>,
    runtime: &mut R,
) -> Result<T, R::Error>
where
    R: HostExpressionRuntime<T>,
{
    evaluate_host_value(expression, runtime)
}

fn evaluate_host_value<T, R>(expression: &HostExpression<T>, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostExpressionRuntime<T>,
{
    match expression {
        HostExpression::Constant(source)
        | HostExpression::FoldedConstant(source)
        | HostExpression::Reference(source)
        | HostExpression::Custom(source) => runtime.evaluate_leaf(source),
        HostExpression::Binary {
            operator,
            left,
            right,
            ..
        } => {
            let left = evaluate_host_value(left, runtime)?;
            let right = evaluate_host_value(right, runtime)?;
            runtime.apply_binary(*operator, &left, &right)
        }
        HostExpression::Unary {
            operator, operand, ..
        } => {
            let operand = evaluate_host_value(operand, runtime)?;
            runtime.apply_unary(*operator, &operand)
        }
        HostExpression::BooleanAdapter { inner } => evaluate_host_value(inner, runtime),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Value {
        Number(i64),
        Boolean(bool),
        Reference(&'static str, i64),
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Source {
        name: &'static str,
        value: Option<Value>,
    }

    impl Source {
        fn constant(name: &'static str, value: Value) -> Self {
            Self {
                name,
                value: Some(value),
            }
        }

        fn reference(name: &'static str, value: i64) -> Self {
            Self {
                name,
                value: Some(Value::Reference(name, value)),
            }
        }

        fn operator(name: &'static str) -> Self {
            Self { name, value: None }
        }
    }

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
    }

    impl Runtime {
        fn record(&mut self, event: impl Into<String>) {
            self.events.push(event.into());
        }
    }

    impl HostExpressionRuntime<Source> for Runtime {
        type Error = &'static str;

        fn evaluate_leaf(&mut self, source: &Source) -> Result<Source, Self::Error> {
            self.record(format!("leaf:{}", source.name));
            Ok(source.clone())
        }

        fn evaluate_constant_expression(&mut self, source: &Source) -> Result<Source, Self::Error> {
            self.record(format!("fold:{}", source.name));
            source
                .value
                .clone()
                .map(|value| Source::constant(source.name, value))
                .ok_or("constant source has no value")
        }

        fn apply_binary(
            &mut self,
            operator: HostBinaryOperator,
            left: &Source,
            right: &Source,
        ) -> Result<Source, Self::Error> {
            self.record(format!("binary:{operator:?}"));
            let value = match (left.value.as_ref(), right.value.as_ref()) {
                (Some(Value::Number(left)), Some(Value::Number(right))) => match operator {
                    HostBinaryOperator::Add => Value::Number(left + right),
                    HostBinaryOperator::Subtract => Value::Number(left - right),
                    HostBinaryOperator::Multiply => Value::Number(left * right),
                    HostBinaryOperator::Divide => Value::Number(left / right),
                    HostBinaryOperator::Less => Value::Boolean(left < right),
                    HostBinaryOperator::LessOrEqual => Value::Boolean(left <= right),
                    HostBinaryOperator::Greater => Value::Boolean(left > right),
                    HostBinaryOperator::GreaterOrEqual => Value::Boolean(left >= right),
                    HostBinaryOperator::Equal => Value::Boolean(left == right),
                    HostBinaryOperator::NotEqual => Value::Boolean(left != right),
                    HostBinaryOperator::And | HostBinaryOperator::Or => {
                        return Err("numeric logical operator");
                    }
                },
                (Some(Value::Boolean(left)), Some(Value::Boolean(right))) => match operator {
                    HostBinaryOperator::And => Value::Boolean(*left && *right),
                    HostBinaryOperator::Or => Value::Boolean(*left || *right),
                    HostBinaryOperator::Equal => Value::Boolean(left == right),
                    HostBinaryOperator::NotEqual => Value::Boolean(left != right),
                    _ => return Err("boolean arithmetic operator"),
                },
                _ => return Err("incompatible test operands"),
            };
            Ok(Source::constant("applied", value))
        }

        fn apply_unary(
            &mut self,
            operator: HostUnaryOperator,
            operand: &Source,
        ) -> Result<Source, Self::Error> {
            self.record(format!("unary:{operator:?}"));
            let value = match (operator, operand.value.as_ref()) {
                (HostUnaryOperator::Negate, Some(Value::Number(value))) => Value::Number(-value),
                (HostUnaryOperator::Not, Some(Value::Boolean(value))) => Value::Boolean(!value),
                _ => return Err("invalid unary operand"),
            };
            Ok(Source::constant("applied", value))
        }

        fn to_boolean(&mut self, value: &Source) -> Result<bool, Self::Error> {
            self.record(format!("bool:{}", value.name));
            match value.value.as_ref() {
                Some(Value::Boolean(value)) => Ok(*value),
                Some(Value::Number(value)) => Ok(*value != 0),
                Some(Value::Reference(_, value)) => Ok(*value != 0),
                None => Err("missing truth value"),
            }
        }
    }

    fn number(name: &'static str, value: i64) -> HostExpression<Source> {
        HostExpression::Constant(Source::constant(name, Value::Number(value)))
    }

    #[test]
    fn constant_tree_folds_once_after_normalizing_children() {
        let expression = HostExpression::Binary {
            source: Source::constant("total", Value::Number(5)),
            operator: HostBinaryOperator::Add,
            left: Box::new(number("left", 2)),
            right: Box::new(number("right", 3)),
        };
        let mut runtime = Runtime::default();

        let normalized = normalize_host_expression(expression, &mut runtime).unwrap();

        assert_eq!(
            normalized,
            HostExpression::FoldedConstant(Source::constant("total", Value::Number(5)))
        );
        assert_eq!(runtime.events, ["fold:total"]);
    }

    #[test]
    fn mixed_tree_preserves_structure_and_rebuilds_folded_children() {
        let expression = HostExpression::Binary {
            source: Source::operator("multiply"),
            operator: HostBinaryOperator::Multiply,
            left: Box::new(HostExpression::Binary {
                source: Source::constant("inner", Value::Number(5)),
                operator: HostBinaryOperator::Add,
                left: Box::new(number("left", 2)),
                right: Box::new(number("right", 3)),
            }),
            right: Box::new(HostExpression::Reference(Source::reference("x", 7))),
        };
        let mut runtime = Runtime::default();

        let normalized = normalize_host_expression(expression, &mut runtime).unwrap();

        let HostExpression::Binary {
            source,
            operator,
            left,
            right,
        } = normalized
        else {
            panic!("expected rebuilt binary expression");
        };
        assert_eq!(source.name, "multiply");
        assert_eq!(operator, HostBinaryOperator::Multiply);
        assert_eq!(
            *left,
            HostExpression::FoldedConstant(Source::constant("inner", Value::Number(5)))
        );
        assert_eq!(
            right,
            Box::new(HostExpression::Reference(Source::reference("x", 7)))
        );
        assert_eq!(runtime.events, ["fold:inner"]);
    }

    #[test]
    fn boolean_adapter_is_reapplied_unless_normalization_returns_an_adapter() {
        let expression = HostExpression::BooleanAdapter {
            inner: Box::new(HostExpression::Custom(Source::reference("custom", 1))),
        };
        let mut runtime = Runtime::default();

        let normalized = normalize_host_expression(expression, &mut runtime).unwrap();

        assert!(matches!(normalized, HostExpression::BooleanAdapter { .. }));
        assert!(runtime.events.is_empty());

        let nested = normalize_host_expression(
            HostExpression::BooleanAdapter {
                inner: Box::new(normalized),
            },
            &mut runtime,
        )
        .unwrap();
        assert!(matches!(nested, HostExpression::BooleanAdapter { .. }));
    }

    #[test]
    fn evaluation_visits_both_children_before_applying_the_parent() {
        let expression = HostExpression::Binary {
            source: Source::operator("and"),
            operator: HostBinaryOperator::And,
            left: Box::new(HostExpression::Constant(Source::constant(
                "left",
                Value::Boolean(false),
            ))),
            right: Box::new(HostExpression::Reference(Source::reference("right", 1))),
        };
        let mut runtime = Runtime::default();

        let result = evaluate_host_boolean(&expression, &mut runtime);

        assert!(
            result.is_err(),
            "the right reference remains eagerly evaluated"
        );
        assert_eq!(runtime.events, ["leaf:left", "leaf:right", "binary:And"]);
    }

    #[test]
    fn evaluation_delegates_leaf_operator_adapter_and_truth_protocols() {
        let expression = HostExpression::BooleanAdapter {
            inner: Box::new(HostExpression::Unary {
                source: Source::operator("not"),
                operator: HostUnaryOperator::Not,
                operand: Box::new(HostExpression::Custom(Source::constant(
                    "custom",
                    Value::Boolean(false),
                ))),
            }),
        };
        let mut runtime = Runtime::default();

        let result = evaluate_host_boolean(&expression, &mut runtime).unwrap();

        assert!(result);
        assert_eq!(runtime.events, ["leaf:custom", "unary:Not", "bool:applied"]);
    }

    #[test]
    fn raw_evaluation_returns_the_value_without_boolean_conversion() {
        let expression = HostExpression::Binary {
            source: Source::operator("add"),
            operator: HostBinaryOperator::Add,
            left: Box::new(number("left", 2)),
            right: Box::new(number("right", 3)),
        };
        let mut runtime = Runtime::default();

        let result = evaluate_host_expression(&expression, &mut runtime).unwrap();

        assert_eq!(result.value, Some(Value::Number(5)));
        assert_eq!(runtime.events, ["leaf:left", "leaf:right", "binary:Add"]);
    }

    struct RenderRuntime;

    impl HostExpressionSerializationRuntime<&'static str> for RenderRuntime {
        type Error = std::convert::Infallible;

        fn serialize_constant(&mut self, source: &&'static str) -> Result<String, Self::Error> {
            Ok((*source).to_string())
        }

        fn serialize_reference(&mut self, source: &&'static str) -> Result<String, Self::Error> {
            Ok((*source).to_string())
        }

        fn serialize_custom(&mut self, source: &&'static str) -> Result<String, Self::Error> {
            Ok((*source).to_string())
        }
    }

    #[test]
    fn serialization_visits_structure_and_emits_prefix_operators() {
        let expression = HostExpression::Binary {
            source: "operator",
            operator: HostBinaryOperator::Multiply,
            left: Box::new(HostExpression::BooleanAdapter {
                inner: Box::new(HostExpression::Binary {
                    source: "operator",
                    operator: HostBinaryOperator::Add,
                    left: Box::new(HostExpression::Reference("x")),
                    right: Box::new(HostExpression::Constant("1")),
                }),
            }),
            right: Box::new(HostExpression::Custom("2")),
        };

        let serialized = serialize_host_expression(&expression, &mut RenderRuntime).unwrap();

        assert_eq!(serialized, "(* (+ x 1) 2)");
    }
}
