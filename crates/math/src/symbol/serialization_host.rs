//! 宿主符号序列化协议。
//! Host symbol serialization protocol.
//!
//! 本模块负责文本结构与决策，数值格式和对象协议由宿主回调提供。
//! This module owns textual structure and decisions; host callbacks provide numeric
//! formatting and object protocols.

/// 从文本恢复的数值种类及原始片段。
/// Restored number kind and original text fragments.
///
/// Rust 只负责基线 Python `deserialize_number` 的分类决策；实际
/// `int`、`float` 与 `Fraction` 构造仍由宿主协议执行，以保留任意精度、
/// Unicode 数字、空白、错误类型和异常身份。
/// Rust owns only the baseline Python `deserialize_number` classification
/// decision. The host protocol still constructs `int`, `float`, and `Fraction`
/// values so arbitrary precision, Unicode digits, whitespace, error types, and
/// exception identities remain observable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeserializedNumberText<Text> {
    /// 整数文本 / Integer text
    Integer(Text),
    /// 浮点文本 / Floating-point text
    Float(Text),
    /// 分数分子与分母文本 / Fraction numerator and denominator text
    Fraction {
        /// 分子文本 / Numerator text
        numerator: Text,
        /// 分母文本 / Denominator text
        denominator: Text,
    },
}

/// 数值文本分类所需的宿主字符串协议。
/// Host string protocol required for numeric-text classification.
pub trait DeserializedNumberTextRuntime<Text> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 执行宿主字符串包含协议。
    /// Execute the host string-containment protocol.
    fn contains(&mut self, text: &Text, needle: &str) -> Result<bool, Self::Error>;

    /// 执行宿主小写转换后检查 ASCII `e`。
    /// Execute lowercase conversion through the host, then check for ASCII `e`.
    fn lower_contains_e(&mut self, text: &Text) -> Result<bool, Self::Error>;

    /// 按第一个分隔符拆分，并保留宿主的前两项读取语义。
    /// Split at the first separator and preserve host semantics for reading the
    /// first two items.
    fn split_first_two(
        &mut self,
        text: &Text,
        separator: &str,
    ) -> Result<(Text, Text), Self::Error>;
}

/// 按既有 Python `deserialize_number` 语义选择数值构造路径。
/// Select the numeric construction path using the established Python
/// `deserialize_number` semantics.
///
/// 第一个斜杠具有最高优先级；没有斜杠时，点号或大小写不敏感的 `e`
/// 选择浮点路径，其余文本选择整数路径。包含、`lower`、`split` 与两项索引
/// 都由宿主协议按原始顺序执行。
/// The first slash has highest priority. Without a slash, a dot or a
/// case-insensitive `e` selects the floating-point path; all remaining text
/// selects the integer path. Containment, `lower`, `split`, and the two item
/// reads are executed in their original order through the host protocol.
pub fn deserialize_number_text<Text, R>(
    text: &Text,
    runtime: &mut R,
) -> Result<DeserializedNumberText<Text>, R::Error>
where
    Text: Clone,
    R: DeserializedNumberTextRuntime<Text>,
{
    if runtime.contains(text, "/")? {
        let (numerator, denominator) = runtime.split_first_two(text, "/")?;
        Ok(DeserializedNumberText::Fraction {
            numerator,
            denominator,
        })
    } else if runtime.contains(text, ".")? || runtime.lower_contains_e(text)? {
        Ok(DeserializedNumberText::Float(text.clone()))
    } else {
        Ok(DeserializedNumberText::Integer(text.clone()))
    }
}

/// 数值文本序列化所需的宿主对象协议。
/// Host object protocol required for number-text serialization.
pub trait SerializedNumberTextRuntime<Value> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 判断值是否为既有 `Fraction` 域。
    /// Check whether the value belongs to the established `Fraction` domain.
    fn is_fraction(&mut self, value: &Value) -> Result<bool, Self::Error>;

    /// 读取并格式化分子。
    /// Read and format the numerator.
    fn format_numerator(&mut self, value: &Value) -> Result<String, Self::Error>;

    /// 读取并格式化分母。
    /// Read and format the denominator.
    fn format_denominator(&mut self, value: &Value) -> Result<String, Self::Error>;

    /// 通过宿主 `repr` 协议格式化非分数值。
    /// Format a non-fraction value through the host `repr` protocol.
    fn repr(&mut self, value: &Value) -> Result<String, Self::Error>;
}

/// 按既有 Python `serialize_number` 语义生成数值文本。
/// Generate number text using the established Python `serialize_number`
/// semantics.
///
/// Rust 决定 `Fraction` 分支并拼接斜杠；宿主按原顺序执行类型判定、
/// 分子/分母读取与格式化，或执行非分数值的 `repr`。
/// Rust decides the `Fraction` branch and inserts the slash. The host executes
/// type classification, numerator/denominator reads and formatting in their
/// original order, or `repr` for non-fraction values.
pub fn serialize_number_text<Value, R>(value: &Value, runtime: &mut R) -> Result<String, R::Error>
where
    R: SerializedNumberTextRuntime<Value>,
{
    if runtime.is_fraction(value)? {
        // 保留 f-string 的读取和格式化顺序。
        // Preserve the f-string read and formatting order.
        let numerator = runtime.format_numerator(value)?;
        let denominator = runtime.format_denominator(value)?;
        Ok(format!("{numerator}/{denominator}"))
    } else {
        runtime.repr(value)
    }
}

/// 标准多项式文本项。
/// Canonical polynomial text term.
///
/// `is_constant` 来自宿主项协议，不能仅由幂次列表是否为空推断。
/// `is_constant` comes from the host term protocol and cannot be inferred solely from
/// whether the power list is empty.
#[derive(Clone, Debug, PartialEq)]
pub struct CanonicalPolynomialTextTerm<C, S, P> {
    /// 系数句柄 / Coefficient handle
    pub coefficient: C,
    /// 保持宿主顺序的符号幂次 / Symbol powers in host order
    pub powers: Vec<(S, P)>,
    /// 宿主项是否标记为常数 / Whether the host term is marked constant
    pub is_constant: bool,
}

/// 标准多项式文本宿主协议。
/// Host protocol for canonical polynomial text.
///
/// 实现方保留 Python 或其它宿主的比较、格式化与异常语义；Rust 负责项顺序、系数省略、
/// 乘号和加法拼接。
/// Implementors retain host comparison, formatting, and exception semantics; Rust owns
/// term order, coefficient omission, multiplication signs, and addition joining.
pub trait CanonicalPolynomialTextRuntime<C, S, P> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 判断系数是否等于一。
    /// Check whether a coefficient equals one.
    fn coefficient_is_one(&mut self, coefficient: &C) -> Result<bool, Self::Error>;

    /// 判断系数是否等于负一。
    /// Check whether a coefficient equals negative one.
    fn coefficient_is_negative_one(&mut self, coefficient: &C) -> Result<bool, Self::Error>;

    /// 按宿主数值格式生成无正号文本。
    /// Format a number without a leading plus sign through the host.
    fn format_number(&mut self, coefficient: &C) -> Result<String, Self::Error>;

    /// 判断幂次是否等于一。
    /// Check whether a power equals one.
    fn power_is_one(&mut self, power: &P) -> Result<bool, Self::Error>;

    /// 按宿主 `str` 协议转换符号。
    /// Convert a symbol through the host `str` protocol.
    fn stringify_symbol(&mut self, symbol: &S) -> Result<String, Self::Error>;

    /// 按宿主格式协议转换符号。
    /// Convert a symbol through the host formatting protocol.
    fn format_symbol(&mut self, symbol: &S) -> Result<String, Self::Error>;

    /// 按宿主格式协议格式化幂次。
    /// Format a power through the host formatting protocol.
    fn format_power(&mut self, power: &P) -> Result<String, Self::Error>;
}

/// 将宿主标准多项式序列化为既有数学文本。
/// Serialize a host canonical polynomial to the established mathematical text.
pub fn serialize_canonical_polynomial_text<C, S, P, R>(
    is_zero: bool,
    terms: &[CanonicalPolynomialTextTerm<C, S, P>],
    runtime: &mut R,
) -> Result<String, R::Error>
where
    R: CanonicalPolynomialTextRuntime<C, S, P>,
{
    if is_zero {
        return Ok("0".to_string());
    }

    let mut parts = Vec::with_capacity(terms.len());
    for term in terms {
        if term.is_constant {
            parts.push(runtime.format_number(&term.coefficient)?);
            continue;
        }

        let mut text = String::new();
        if runtime.coefficient_is_one(&term.coefficient)? {
            // Rust owns the omission decision; the host only answers the comparison.
            // Rust 负责省略决策，宿主只回答比较结果。
        } else if runtime.coefficient_is_negative_one(&term.coefficient)? {
            text.push('-');
        } else {
            text.push_str(&runtime.format_number(&term.coefficient)?);
            text.push_str(" * ");
        }

        let mut powers = Vec::with_capacity(term.powers.len());
        for (symbol, power) in &term.powers {
            if runtime.power_is_one(power)? {
                powers.push(runtime.stringify_symbol(symbol)?);
            } else {
                let symbol = runtime.format_symbol(symbol)?;
                powers.push(format!("{symbol}^{}", runtime.format_power(power)?));
            }
        }
        text.push_str(&powers.join(" * "));
        parts.push(text);
    }

    Ok(parts.join(" + "))
}

/// 既有符号文本中的比较运算符。
/// Comparison operator used by the established symbol text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextComparison {
    /// 小于 / Less than
    Less,
    /// 小于等于 / Less than or equal
    LessEqual,
    /// 大于 / Greater than
    Greater,
    /// 大于等于 / Greater than or equal
    GreaterEqual,
    /// 等于 / Equal
    Equal,
    /// 不等于 / Not equal
    NotEqual,
}

impl TextComparison {
    /// 获取 ASCII 比较符号。
    /// Get the ASCII comparison symbol.
    pub fn ascii_symbol(self) -> &'static str {
        match self {
            Self::Less => "<",
            Self::LessEqual => "<=",
            Self::Greater => ">",
            Self::GreaterEqual => ">=",
            Self::Equal => "==",
            Self::NotEqual => "!=",
        }
    }

    /// 从 ASCII 比较符号解析。
    /// Parse an ASCII comparison symbol.
    pub fn from_ascii(symbol: &str) -> Option<Self> {
        match symbol {
            "<" => Some(Self::Less),
            "<=" => Some(Self::LessEqual),
            ">" => Some(Self::Greater),
            ">=" => Some(Self::GreaterEqual),
            "==" => Some(Self::Equal),
            "!=" => Some(Self::NotEqual),
            _ => None,
        }
    }

    /// 判断是否为严格比较。
    /// Check whether this is a strict comparison.
    pub fn is_strict(self) -> bool {
        matches!(self, Self::Less | Self::Greater | Self::NotEqual)
    }

    /// 获取逻辑取反后的比较。
    /// Get the logically negated comparison.
    pub fn negated(self) -> Self {
        match self {
            Self::Less => Self::GreaterEqual,
            Self::LessEqual => Self::Greater,
            Self::Greater => Self::LessEqual,
            Self::GreaterEqual => Self::Less,
            Self::Equal => Self::NotEqual,
            Self::NotEqual => Self::Equal,
        }
    }

    /// 获取左右操作数互换后的比较。
    /// Get the comparison after swapping operands.
    pub fn reversed(self) -> Self {
        match self {
            Self::Less => Self::Greater,
            Self::LessEqual => Self::GreaterEqual,
            Self::Greater => Self::Less,
            Self::GreaterEqual => Self::LessEqual,
            Self::Equal => Self::Equal,
            Self::NotEqual => Self::NotEqual,
        }
    }
}

/// 既有 Python 不等式支持的合法变换。
/// Valid transformations supported by established Python inequalities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextInequalityTransform {
    /// 对比较关系执行逻辑取反，保留左右操作数。
    /// Logically negate the comparison while preserving both operands.
    LogicalNegation,
    /// 交换左右操作数并反转比较关系。
    /// Swap both operands and reverse the comparison.
    ReverseOperands,
}

impl TextInequalityTransform {
    /// 从公开操作名解析变换。
    /// Parse a transformation from its public operation name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "negated" => Some(Self::LogicalNegation),
            "reversed" => Some(Self::ReverseOperands),
            _ => None,
        }
    }
}

/// 不等式变换后的左右操作数与比较关系。
/// Operands and comparison produced by an inequality transformation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformedTextInequality<T> {
    /// 变换后的左侧操作数 / Transformed left operand
    pub left: T,
    /// 变换后的右侧操作数 / Transformed right operand
    pub right: T,
    /// 变换后的比较关系 / Transformed comparison
    pub comparison: TextComparison,
}

/// 以 Rust 作为不等式变换方向与操作数顺序的唯一权威。
/// Make Rust the sole authority for inequality direction and operand order.
pub fn transform_text_inequality<T: Clone>(
    left: T,
    right: T,
    comparison: TextComparison,
    transform: TextInequalityTransform,
) -> TransformedTextInequality<T> {
    match transform {
        TextInequalityTransform::LogicalNegation => TransformedTextInequality {
            left,
            right,
            comparison: comparison.negated(),
        },
        TextInequalityTransform::ReverseOperands => TransformedTextInequality {
            left: right,
            right: left,
            comparison: comparison.reversed(),
        },
    }
}

/// 不等式文本分解结果。
/// Parsed inequality text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitTextInequality {
    /// 比较运算符 / Comparison operator
    pub comparison: TextComparison,
    /// 左侧文本 / Left-hand text
    pub left: String,
    /// 右侧文本 / Right-hand text
    pub right: String,
}

/// 按既有优先级拆分不等式文本。
/// Split inequality text using the established operator priority.
pub fn split_text_inequality(text: &str) -> SplitTextInequality {
    const OPERATORS: [TextComparison; 6] = [
        TextComparison::LessEqual,
        TextComparison::GreaterEqual,
        TextComparison::Equal,
        TextComparison::NotEqual,
        TextComparison::Less,
        TextComparison::Greater,
    ];

    for comparison in OPERATORS {
        let symbol = comparison.ascii_symbol();
        if let Some(index) = text.find(symbol) {
            return SplitTextInequality {
                comparison,
                left: text[..index].trim().to_string(),
                right: text[index + symbol.len()..].trim().to_string(),
            };
        }
    }

    SplitTextInequality {
        comparison: TextComparison::LessEqual,
        left: text.trim().to_string(),
        right: "0".to_string(),
    }
}

/// 拼接既有不等式文本。
/// Join established inequality text.
pub fn format_text_inequality(left: &str, comparison: TextComparison, right: &str) -> String {
    format!("{left} {} {right}", comparison.ascii_symbol())
}

/// 序列化命名空间符号标识。
/// Serialize a namespaced symbol identity.
pub fn serialize_namespaced_identity(namespace: &str, name: &str) -> String {
    if namespace.is_empty() {
        name.to_string()
    } else {
        format!("{namespace}.{name}")
    }
}

/// 从命名空间符号标识中恢复名称。
/// Restore a name from a namespaced symbol identity.
pub fn deserialize_namespaced_identity(namespace: &str, data: &str) -> String {
    if namespace.is_empty() {
        return data.to_string();
    }

    let prefix = format!("{namespace}.");
    data.strip_prefix(&prefix).unwrap_or(data).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct NumberTextRuntime {
        calls: Vec<&'static str>,
    }

    impl DeserializedNumberTextRuntime<String> for NumberTextRuntime {
        type Error = ();

        fn contains(&mut self, text: &String, needle: &str) -> Result<bool, Self::Error> {
            self.calls.push(match needle {
                "/" => "contains:/",
                "." => "contains:.",
                _ => "contains:other",
            });
            Ok(text.contains(needle))
        }

        fn lower_contains_e(&mut self, text: &String) -> Result<bool, Self::Error> {
            self.calls.push("lower_contains:e");
            Ok(text.to_lowercase().contains('e'))
        }

        fn split_first_two(
            &mut self,
            text: &String,
            separator: &str,
        ) -> Result<(String, String), Self::Error> {
            self.calls.push("split:/");
            let (numerator, denominator) = text.split_once(separator).unwrap();
            Ok((numerator.to_string(), denominator.to_string()))
        }
    }

    fn classify(text: &str) -> DeserializedNumberText<String> {
        deserialize_number_text(&text.to_string(), &mut NumberTextRuntime::default()).unwrap()
    }

    #[test]
    fn number_text_classification_uses_fraction_then_float_then_integer_priority() {
        assert_eq!(
            classify(" 3/4 "),
            DeserializedNumberText::Fraction {
                numerator: " 3".to_string(),
                denominator: "4 ".to_string(),
            }
        );
        assert_eq!(
            classify("1/2.0"),
            DeserializedNumberText::Fraction {
                numerator: "1".to_string(),
                denominator: "2.0".to_string(),
            }
        );
        assert_eq!(
            classify("1e3"),
            DeserializedNumberText::Float("1e3".to_string())
        );
        assert_eq!(
            classify("3.14"),
            DeserializedNumberText::Float("3.14".to_string())
        );
        assert_eq!(
            classify("-5"),
            DeserializedNumberText::Integer("-5".to_string())
        );
    }

    #[test]
    fn number_text_classification_preserves_first_slash_and_unicode_case_mapping() {
        assert_eq!(
            classify("1/2/3"),
            DeserializedNumberText::Fraction {
                numerator: "1".to_string(),
                denominator: "2/3".to_string(),
            }
        );
        assert_eq!(
            classify("1\u{212A}"),
            DeserializedNumberText::Integer("1\u{212A}".to_string())
        );
        assert_eq!(
            classify("1\u{FF25}"),
            DeserializedNumberText::Integer("1\u{FF25}".to_string())
        );
        assert_eq!(
            classify("1E"),
            DeserializedNumberText::Float("1E".to_string())
        );
    }

    #[test]
    fn number_text_classification_short_circuits_host_protocols() {
        let mut fraction_runtime = NumberTextRuntime::default();
        deserialize_number_text(&"1/2".to_string(), &mut fraction_runtime).unwrap();
        assert_eq!(fraction_runtime.calls, ["contains:/", "split:/"]);

        let mut float_runtime = NumberTextRuntime::default();
        deserialize_number_text(&"1.5".to_string(), &mut float_runtime).unwrap();
        assert_eq!(float_runtime.calls, ["contains:/", "contains:."]);

        let mut integer_runtime = NumberTextRuntime::default();
        deserialize_number_text(&"15".to_string(), &mut integer_runtime).unwrap();
        assert_eq!(
            integer_runtime.calls,
            ["contains:/", "contains:.", "lower_contains:e"]
        );
    }

    #[derive(Default)]
    struct NumberSerializeRuntime {
        calls: Vec<&'static str>,
    }

    impl SerializedNumberTextRuntime<u32> for NumberSerializeRuntime {
        type Error = ();

        fn is_fraction(&mut self, value: &u32) -> Result<bool, Self::Error> {
            self.calls.push("is_fraction");
            Ok(*value > 9)
        }

        fn format_numerator(&mut self, value: &u32) -> Result<String, Self::Error> {
            self.calls.push("format_numerator");
            Ok((value / 2).to_string())
        }

        fn format_denominator(&mut self, _value: &u32) -> Result<String, Self::Error> {
            self.calls.push("format_denominator");
            Ok("2".to_string())
        }

        fn repr(&mut self, value: &u32) -> Result<String, Self::Error> {
            self.calls.push("repr");
            Ok(value.to_string())
        }
    }

    #[test]
    fn number_text_serialization_preserves_fraction_and_repr_branch_order() {
        let mut fraction_runtime = NumberSerializeRuntime::default();
        assert_eq!(
            serialize_number_text(&10, &mut fraction_runtime).unwrap(),
            "5/2"
        );
        assert_eq!(
            fraction_runtime.calls,
            ["is_fraction", "format_numerator", "format_denominator"]
        );

        let mut repr_runtime = NumberSerializeRuntime::default();
        assert_eq!(serialize_number_text(&7, &mut repr_runtime).unwrap(), "7");
        assert_eq!(repr_runtime.calls, ["is_fraction", "repr"]);
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Runtime {
        calls: Vec<String>,
    }

    impl Runtime {
        fn new() -> Self {
            Self { calls: Vec::new() }
        }
    }

    impl CanonicalPolynomialTextRuntime<String, String, String> for Runtime {
        type Error = ();

        fn coefficient_is_one(&mut self, coefficient: &String) -> Result<bool, Self::Error> {
            self.calls.push(format!("coefficient_is_one:{coefficient}"));
            Ok(coefficient == "1")
        }

        fn coefficient_is_negative_one(
            &mut self,
            coefficient: &String,
        ) -> Result<bool, Self::Error> {
            self.calls
                .push(format!("coefficient_is_negative_one:{coefficient}"));
            Ok(coefficient == "-1")
        }

        fn format_number(&mut self, coefficient: &String) -> Result<String, Self::Error> {
            self.calls.push(format!("format_number:{coefficient}"));
            Ok(coefficient.clone())
        }

        fn power_is_one(&mut self, power: &String) -> Result<bool, Self::Error> {
            self.calls.push(format!("power_is_one:{power}"));
            Ok(power == "1")
        }

        fn stringify_symbol(&mut self, symbol: &String) -> Result<String, Self::Error> {
            self.calls.push(format!("stringify_symbol:{symbol}"));
            Ok(symbol.clone())
        }

        fn format_symbol(&mut self, symbol: &String) -> Result<String, Self::Error> {
            self.calls.push(format!("format_symbol:{symbol}"));
            Ok(symbol.clone())
        }

        fn format_power(&mut self, power: &String) -> Result<String, Self::Error> {
            self.calls.push(format!("format_power:{power}"));
            Ok(power.clone())
        }
    }

    #[test]
    fn canonical_text_preserves_order_coefficient_rules_and_powers() {
        let terms = vec![
            CanonicalPolynomialTextTerm {
                coefficient: "1".to_string(),
                powers: vec![
                    ("x".to_string(), "2".to_string()),
                    ("y".to_string(), "1".to_string()),
                ],
                is_constant: false,
            },
            CanonicalPolynomialTextTerm {
                coefficient: "-1".to_string(),
                powers: vec![("z".to_string(), "1".to_string())],
                is_constant: false,
            },
            CanonicalPolynomialTextTerm {
                coefficient: "2.5".to_string(),
                powers: Vec::new(),
                is_constant: true,
            },
        ];
        let mut runtime = Runtime::new();

        let text = serialize_canonical_polynomial_text(false, &terms, &mut runtime).unwrap();

        assert_eq!(text, "x^2 * y + -z + 2.5");
        assert_eq!(
            runtime.calls,
            [
                "coefficient_is_one:1",
                "power_is_one:2",
                "format_symbol:x",
                "format_power:2",
                "power_is_one:1",
                "stringify_symbol:y",
                "coefficient_is_one:-1",
                "coefficient_is_negative_one:-1",
                "power_is_one:1",
                "stringify_symbol:z",
                "format_number:2.5",
            ]
        );
    }

    #[test]
    fn zero_short_circuits_host_protocol_calls() {
        let mut runtime = Runtime::new();
        let text = serialize_canonical_polynomial_text(true, &Vec::new(), &mut runtime).unwrap();

        assert_eq!(text, "0");
        assert!(runtime.calls.is_empty());
    }

    #[test]
    fn text_comparison_matches_python_properties() {
        assert!(TextComparison::Less.is_strict());
        assert!(!TextComparison::LessEqual.is_strict());
        assert!(TextComparison::NotEqual.is_strict());
        assert_eq!(TextComparison::Less.negated(), TextComparison::GreaterEqual);
        assert_eq!(TextComparison::Equal.negated(), TextComparison::NotEqual);
        assert_eq!(
            TextComparison::LessEqual.reversed(),
            TextComparison::GreaterEqual
        );
        assert_eq!(
            TextComparison::NotEqual.reversed(),
            TextComparison::NotEqual
        );
    }

    #[test]
    fn text_inequality_transform_matches_python_operand_semantics() {
        assert_eq!(
            transform_text_inequality(
                "left",
                "right",
                TextComparison::LessEqual,
                TextInequalityTransform::LogicalNegation,
            ),
            TransformedTextInequality {
                left: "left",
                right: "right",
                comparison: TextComparison::Greater,
            }
        );
        assert_eq!(
            transform_text_inequality(
                "left",
                "right",
                TextComparison::LessEqual,
                TextInequalityTransform::ReverseOperands,
            ),
            TransformedTextInequality {
                left: "right",
                right: "left",
                comparison: TextComparison::GreaterEqual,
            }
        );
        assert_eq!(
            TextInequalityTransform::from_name("negated"),
            Some(TextInequalityTransform::LogicalNegation)
        );
        assert_eq!(
            TextInequalityTransform::from_name("reversed"),
            Some(TextInequalityTransform::ReverseOperands)
        );
        assert_eq!(TextInequalityTransform::from_name("other"), None);
    }

    #[test]
    fn inequality_split_preserves_operator_priority_and_default() {
        assert_eq!(
            split_text_inequality(" x > y < z "),
            SplitTextInequality {
                comparison: TextComparison::Less,
                left: "x > y".to_string(),
                right: "z".to_string(),
            }
        );
        assert_eq!(
            split_text_inequality("x + 1"),
            SplitTextInequality {
                comparison: TextComparison::LessEqual,
                left: "x + 1".to_string(),
                right: "0".to_string(),
            }
        );
        assert_eq!(
            format_text_inequality("x", TextComparison::NotEqual, "y"),
            "x != y"
        );
    }

    #[test]
    fn symbol_identity_only_strips_exact_namespace_prefix() {
        assert_eq!(serialize_namespaced_identity("", "x"), "x");
        assert_eq!(serialize_namespaced_identity("ns", "x"), "ns.x");
        assert_eq!(deserialize_namespaced_identity("", "ns.x"), "ns.x");
        assert_eq!(deserialize_namespaced_identity("ns", "ns.x"), "x");
        assert_eq!(deserialize_namespaced_identity("ns1", "ns2.x"), "ns2.x");
    }
}
