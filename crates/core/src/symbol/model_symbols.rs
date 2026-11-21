//! Python 兼容的模型符号语义 / Python-compatible model-symbol semantics.
//!
//! 本模块承载 Python 门面原先自行实现的小型模型符号规则：令牌描述、
//! 表达式注册、量值转换、边界类型注册、符号组合和属性图展平。Python
//! 仅负责公开类型和协议回调；规则、遍历顺序与状态变更在此执行。
//!
//! This module owns the small model-symbol rules previously implemented by
//! Python facades: token descriptions, expression registration, quantity
//! conversion, boundary-type registration, symbol combinations, and property
//! graph flattening. Python retains only public types and protocol callbacks.

use std::fmt::{Display, Formatter};

/// 与宿主令牌等价的稳定快照 / Stable snapshot equivalent to a host token.
///
/// `index` 保存十进制文本，以免 Rust 整数宽度改变 Python 任意精度整数的语义。
/// `index` stores decimal text so Rust integer width cannot change Python's
/// arbitrary-precision integer semantics.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SymbolToken {
    name: String,
    index: String,
}

impl SymbolToken {
    /// 创建令牌快照 / Create a token snapshot.
    pub fn new(name: impl Into<String>, index: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            index: index.into(),
        }
    }

    /// 返回令牌名称 / Return the token name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 返回令牌索引文本 / Return the token index text.
    pub fn index(&self) -> &str {
        &self.index
    }
}

impl Display for SymbolToken {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}[{}]", self.name, self.index)
    }
}

/// 中间符号的不可变快照 / Immutable intermediate-symbol snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntermediateSymbolDescriptor {
    token: SymbolToken,
    expression_name: String,
}

impl IntermediateSymbolDescriptor {
    /// 创建中间符号快照 / Create an intermediate-symbol snapshot.
    pub fn new(token: SymbolToken, expression_name: impl Into<String>) -> Self {
        Self {
            token,
            expression_name: expression_name.into(),
        }
    }

    /// 返回关联令牌 / Return the associated token.
    pub fn token(&self) -> &SymbolToken {
        &self.token
    }

    /// 返回符号名称 / Return the symbol name.
    pub fn name(&self) -> &str {
        self.token.name()
    }

    /// 返回令牌索引文本 / Return the token index text.
    pub fn index(&self) -> &str {
        self.token.index()
    }

    /// 返回表达式名称 / Return the expression name.
    pub fn expression_name(&self) -> &str {
        &self.expression_name
    }
}

impl Display for IntermediateSymbolDescriptor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}({})", self.expression_name, self.token)
    }
}

/// 中间符号表达式注册表 / Intermediate-symbol expression registry.
#[derive(Clone, Debug, Default)]
pub struct IntermediateSymbolExpressionRegistry {
    entries: Vec<(String, String)>,
}

impl IntermediateSymbolExpressionRegistry {
    /// 注册或覆盖表达式并返回旧值 / Register or replace an expression and return its old value.
    pub fn register(
        &mut self,
        expression_name: impl Into<String>,
        expression: impl Into<String>,
    ) -> Option<String> {
        let expression_name = expression_name.into();
        let expression = expression.into();
        if let Some((_, current)) = self
            .entries
            .iter_mut()
            .find(|(name, _)| name == &expression_name)
        {
            return Some(std::mem::replace(current, expression));
        }
        self.entries.push((expression_name, expression));
        None
    }

    /// 查找表达式 / Resolve an expression.
    pub fn resolve(&self, expression_name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(name, _)| name == expression_name)
            .map(|(_, expression)| expression.as_str())
    }

    /// 判断表达式是否已注册 / Check whether an expression is registered.
    pub fn contains(&self, expression_name: &str) -> bool {
        self.entries.iter().any(|(name, _)| name == expression_name)
    }

    /// 返回注册数量 / Return the registered count.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 按 Python 插入顺序迭代注册项 / Iterate entries in Python insertion order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|(name, expression)| (name.as_str(), expression.as_str()))
    }

    /// 判断注册表是否为空 / Check whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 清空注册表 / Clear the registry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// 保持插入值身份的键值注册表 / Keyed registry preserving stored value identity.
#[derive(Clone, Debug)]
pub struct KeyedValueRegistry<V> {
    entries: Vec<(String, V)>,
}

impl<V> Default for KeyedValueRegistry<V> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<V> KeyedValueRegistry<V> {
    /// 注册或覆盖值并返回旧值 / Register or replace a value and return its old value.
    pub fn register(&mut self, key: impl Into<String>, value: V) -> Option<V> {
        let key = key.into();
        if let Some((_, current)) = self.entries.iter_mut().find(|(name, _)| name == &key) {
            return Some(std::mem::replace(current, value));
        }
        self.entries.push((key, value));
        None
    }

    /// 查找值 / Look up a value.
    pub fn lookup(&self, key: &str) -> Option<&V> {
        self.entries
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// 判断键是否存在 / Check whether a key exists.
    pub fn contains(&self, key: &str) -> bool {
        self.entries.iter().any(|(name, _)| name == key)
    }

    /// 返回注册数量 / Return the registered count.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 按 Python 插入顺序迭代注册项 / Iterate entries in Python insertion order.
    pub fn entries(&self) -> impl Iterator<Item = (&String, &V)> {
        self.entries.iter().map(|(name, value)| (name, value))
    }

    /// 判断注册表是否为空 / Check whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 清空注册表 / Clear the registry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// 量符号转换 / Quantity-symbol conversion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantitySymbolConversion {
    scale: f64,
    offset: f64,
}

impl Default for QuantitySymbolConversion {
    fn default() -> Self {
        Self::new(1.0, 0.0)
    }
}

impl QuantitySymbolConversion {
    /// 创建转换器 / Create a converter.
    pub fn new(scale: f64, offset: f64) -> Self {
        Self { scale, offset }
    }

    /// 按既有的“乘法后加法”顺序转换值 / Convert with the established multiply-then-add order.
    pub fn convert_value(&self, value: f64) -> f64 {
        value * self.scale + self.offset
    }
}

/// Python 公开变量类型 / Python public variable types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryVariableType {
    /// 连续变量 / Continuous variable.
    Continuous,
    /// 整数变量 / Integer variable.
    Integer,
    /// 二元变量 / Binary variable.
    Binary,
    /// 半连续变量 / Semi-continuous variable.
    SemiContinuous,
    /// 半整数变量 / Semi-integer variable.
    SemiInteger,
}

impl BoundaryVariableType {
    /// 从 Python 枚举值解析 / Parse from a Python enum value.
    pub fn from_python_value(value: &str) -> Option<Self> {
        match value {
            "continuous" => Some(Self::Continuous),
            "integer" => Some(Self::Integer),
            "binary" => Some(Self::Binary),
            "semi_continuous" => Some(Self::SemiContinuous),
            "semi_integer" => Some(Self::SemiInteger),
            _ => None,
        }
    }

    /// 返回 Python 枚举值 / Return the Python enum value.
    pub fn python_value(self) -> &'static str {
        match self {
            Self::Continuous => "continuous",
            Self::Integer => "integer",
            Self::Binary => "binary",
            Self::SemiContinuous => "semi_continuous",
            Self::SemiInteger => "semi_integer",
        }
    }
}

/// 保留顺序的符号令牌组合 / Ordered symbol-token combination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolTokenCombination {
    name: String,
    tokens: Vec<SymbolToken>,
}

impl SymbolTokenCombination {
    /// 创建组合 / Create a combination.
    pub fn new(name: impl Into<String>, tokens: Vec<SymbolToken>) -> Self {
        Self {
            name: name.into(),
            tokens,
        }
    }

    /// 返回组合名称 / Return the combination name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 返回令牌快照 / Return token snapshots.
    pub fn tokens(&self) -> &[SymbolToken] {
        &self.tokens
    }

    /// 返回组合大小 / Return the combination size.
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    /// 判断组合是否为空 / Check whether the combination is empty.
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// 判断是否包含令牌 / Check whether a token is contained.
    pub fn contains(&self, token: &SymbolToken) -> bool {
        self.tokens.contains(token)
    }
}

impl Display for SymbolTokenCombination {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "SymbolCombination({}, size={})",
            self.name,
            self.tokens.len()
        )
    }
}

/// 属性图展平所需的最小宿主协议 / Minimal host protocol required by property-graph flattening.
pub trait FlattenRuntime {
    /// 当前图节点 / Current graph node.
    type Node;
    /// 输出令牌 / Output token.
    type Token;
    /// 宿主协议错误 / Host protocol error.
    type Error;

    /// 判断节点是否存在 `tokens` 属性 / Check for a `tokens` attribute.
    fn has_tokens(&mut self, node: &Self::Node) -> Result<bool, Self::Error>;
    /// 读取 `tokens` 可迭代子节点 / Read the `tokens` iterable children.
    fn tokens(&mut self, node: &Self::Node) -> Result<Vec<Self::Node>, Self::Error>;
    /// 判断节点是否存在 `token` 属性 / Check for a `token` attribute.
    fn has_token(&mut self, node: &Self::Node) -> Result<bool, Self::Error>;
    /// 读取 `token` 属性 / Read the `token` attribute.
    fn token(&mut self, node: &Self::Node) -> Result<Self::Token, Self::Error>;
    /// 判断节点是否存在 `name` 属性 / Check for a `name` attribute.
    fn has_name(&mut self, node: &Self::Node) -> Result<bool, Self::Error>;
    /// 判断节点是否存在 `index` 属性 / Check for an `index` attribute.
    fn has_index(&mut self, node: &Self::Node) -> Result<bool, Self::Error>;
    /// 将令牌型节点本身追加到结果 / Append a token-like node itself.
    fn append_node(&mut self, node: &Self::Node) -> Result<Self::Token, Self::Error>;
}

/// 属性图展平工具 / Property-graph flattening utility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlattenUtility {
    max_depth: i64,
}

impl Default for FlattenUtility {
    fn default() -> Self {
        Self::new(100)
    }
}

impl FlattenUtility {
    /// 创建展平工具 / Create a flattening utility.
    pub fn new(max_depth: i64) -> Self {
        Self { max_depth }
    }

    /// 返回最大深度 / Return the maximum depth.
    pub fn max_depth(&self) -> i64 {
        self.max_depth
    }

    /// 按既有属性优先级展平图 / Flatten a graph with the established attribute precedence.
    pub fn flatten<Runtime>(
        &self,
        node: &Runtime::Node,
        runtime: &mut Runtime,
    ) -> Result<Vec<Runtime::Token>, Runtime::Error>
    where
        Runtime: FlattenRuntime,
    {
        let mut result = Vec::new();
        self.flatten_recursive(node, 0, runtime, &mut result)?;
        Ok(result)
    }

    fn flatten_recursive<Runtime>(
        &self,
        node: &Runtime::Node,
        depth: i64,
        runtime: &mut Runtime,
        result: &mut Vec<Runtime::Token>,
    ) -> Result<(), Runtime::Error>
    where
        Runtime: FlattenRuntime,
    {
        if depth >= self.max_depth {
            return Ok(());
        }

        if runtime.has_tokens(node)? {
            for child in runtime.tokens(node)? {
                self.flatten_recursive(&child, depth + 1, runtime, result)?;
            }
        } else if runtime.has_token(node)? {
            result.push(runtime.token(node)?);
        } else if runtime.has_name(node)? && runtime.has_index(node)? {
            result.push(runtime.append_node(node)?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intermediate_symbol_uses_token_order_and_display() {
        let symbol =
            IntermediateSymbolDescriptor::new(SymbolToken::new("x", "-9007199254740993"), "sum");
        assert_eq!(symbol.name(), "x");
        assert_eq!(symbol.index(), "-9007199254740993");
        assert_eq!(symbol.to_string(), "sum(x[-9007199254740993])");
    }

    #[test]
    fn expression_registry_replaces_by_expression_name() {
        let mut registry = IntermediateSymbolExpressionRegistry::default();
        assert_eq!(registry.register("sum", "x + 1"), None);
        assert_eq!(registry.register("sum", "x + 2"), Some("x + 1".to_string()));
        assert_eq!(registry.resolve("sum"), Some("x + 2"));
        registry.register("last", "x + 3");
        registry.register("first", "x + 4");
        assert_eq!(
            registry.entries().collect::<Vec<_>>(),
            vec![("sum", "x + 2"), ("last", "x + 3"), ("first", "x + 4")]
        );
        assert!(registry.contains("sum"));
        assert_eq!(registry.len(), 3);
        registry.clear();
        assert!(registry.is_empty());
    }

    #[test]
    fn quantity_conversion_preserves_multiply_then_add_order() {
        let conversion = QuantitySymbolConversion::new(2.0, 3.0);
        assert_eq!(conversion.convert_value(5.0), 13.0);
        assert!(conversion.convert_value(f64::NAN).is_nan());
    }

    #[test]
    fn token_combination_keeps_order_and_value_membership() {
        let first = SymbolToken::new("a", "0");
        let second = SymbolToken::new("b", "1");
        let combination = SymbolTokenCombination::new("group", vec![first.clone(), second.clone()]);
        assert_eq!(combination.tokens(), &[first.clone(), second.clone()]);
        assert!(combination.contains(&first));
        assert!(!combination.contains(&SymbolToken::new("c", "2")));
        assert_eq!(combination.to_string(), "SymbolCombination(group, size=2)");
    }

    #[derive(Clone, Debug)]
    enum Node {
        Branch(Vec<Node>),
        TokenAttribute(String),
        TokenLike(String),
        Opaque,
    }

    #[derive(Default)]
    struct Runtime;

    impl FlattenRuntime for Runtime {
        type Node = Node;
        type Token = String;
        type Error = ();

        fn has_tokens(&mut self, node: &Self::Node) -> Result<bool, Self::Error> {
            Ok(matches!(node, Node::Branch(_)))
        }

        fn tokens(&mut self, node: &Self::Node) -> Result<Vec<Self::Node>, Self::Error> {
            match node {
                Node::Branch(children) => Ok(children.clone()),
                _ => Ok(Vec::new()),
            }
        }

        fn has_token(&mut self, node: &Self::Node) -> Result<bool, Self::Error> {
            Ok(matches!(node, Node::TokenAttribute(_)))
        }

        fn token(&mut self, node: &Self::Node) -> Result<Self::Token, Self::Error> {
            match node {
                Node::TokenAttribute(token) => Ok(token.clone()),
                _ => Err(()),
            }
        }

        fn has_name(&mut self, node: &Self::Node) -> Result<bool, Self::Error> {
            Ok(matches!(node, Node::TokenLike(_)))
        }

        fn has_index(&mut self, node: &Self::Node) -> Result<bool, Self::Error> {
            Ok(matches!(node, Node::TokenLike(_)))
        }

        fn append_node(&mut self, node: &Self::Node) -> Result<Self::Token, Self::Error> {
            match node {
                Node::TokenLike(token) => Ok(token.clone()),
                _ => Err(()),
            }
        }
    }

    #[test]
    fn flatten_preserves_attribute_precedence_and_order() {
        let graph = Node::Branch(vec![
            Node::TokenAttribute("token-attribute".to_string()),
            Node::Branch(vec![
                Node::TokenLike("token-like".to_string()),
                Node::Opaque,
            ]),
        ]);
        let result = FlattenUtility::new(100)
            .flatten::<Runtime>(&graph, &mut Runtime)
            .unwrap();
        assert_eq!(
            result,
            vec!["token-attribute".to_string(), "token-like".to_string()]
        );
    }

    #[test]
    fn flatten_stops_at_configured_depth() {
        let graph = Node::Branch(vec![Node::Branch(vec![Node::TokenAttribute(
            "hidden".to_string(),
        )])]);
        assert!(
            FlattenUtility::new(1)
                .flatten::<Runtime>(&graph, &mut Runtime)
                .unwrap()
                .is_empty()
        );
        assert!(
            FlattenUtility::new(0)
                .flatten::<Runtime>(&Node::TokenAttribute("hidden".to_string()), &mut Runtime)
                .unwrap()
                .is_empty()
        );
        assert!(
            FlattenUtility::new(-1)
                .flatten::<Runtime>(&Node::TokenAttribute("hidden".to_string()), &mut Runtime)
                .unwrap()
                .is_empty()
        );
    }
}
