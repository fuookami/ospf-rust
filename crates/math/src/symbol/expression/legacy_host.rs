//! Python 表达式兼容解析宿主。
//! Host compatibility parser for Python expressions.
//!
//! 本模块保留 Python 公开入口已经发布的历史行为，包括宽松词法、零常量回退和
//! S-表达式反序列化规则。宿主负责提供单个 Unicode 码点的字符分类，本模块负责
//! 分词、语法分析和中性语法树构造。
//! This module preserves the historical behavior exposed by the Python entry points,
//! including permissive tokenization, zero-constant fallback, and S-expression
//! deserialization rules. The host supplies per-code-point character classification,
//! while this module owns tokenization, grammar, and neutral syntax-tree construction.

use super::{HostBinaryOperator, HostUnaryOperator};
use std::fmt::{Display, Formatter};

/// 宿主 Unicode 码点及 Python 字符分类。
/// Host Unicode code point and Python character classification.
///
/// 分类位必须来自运行 Python 的 `str.isdigit()`、`str.isalpha()` 和
/// `str.isalnum()` 契约，因而可覆盖 Rust `char` 无法表示和 Unicode 版本不同的码点。
/// Classification bits must come from the host's `str.isdigit()`, `str.isalpha()`,
/// and `str.isalnum()` contract, so Rust `char` limitations and Unicode-version
/// differences remain part of the host boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LegacyCodePoint {
    code_point: u32,
    is_digit: bool,
    is_alpha: bool,
    is_alnum: bool,
}

impl LegacyCodePoint {
    /// 创建宿主码点。 / Create a host code point.
    pub const fn new(code_point: u32, is_digit: bool, is_alpha: bool, is_alnum: bool) -> Self {
        Self {
            code_point,
            is_digit,
            is_alpha,
            is_alnum,
        }
    }

    /// 使用 Rust Unicode 属性创建码点，供不依赖 Python 的 Rust 调用方使用。
    /// Create a code point with Rust Unicode properties for Python-independent callers.
    pub fn from_char(character: char) -> Self {
        Self::new(
            character as u32,
            character.is_numeric(),
            character.is_alphabetic(),
            character.is_alphanumeric(),
        )
    }

    /// 获取 Unicode 码点值。 / Get the Unicode code-point value.
    pub const fn code_point(self) -> u32 {
        self.code_point
    }

    /// 是否满足宿主的 `str.isdigit()`。 / Whether the host `str.isdigit()` is true.
    pub const fn is_digit(self) -> bool {
        self.is_digit
    }

    /// 是否满足宿主的 `str.isalpha()`。 / Whether the host `str.isalpha()` is true.
    pub const fn is_alpha(self) -> bool {
        self.is_alpha
    }

    /// 是否满足宿主的 `str.isalnum()`。 / Whether the host `str.isalnum()` is true.
    pub const fn is_alnum(self) -> bool {
        self.is_alnum
    }
}

/// 原文本中的半开码点区间。 / Half-open code-point span in the source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LegacyTextSpan {
    start: usize,
    end: usize,
}

impl LegacyTextSpan {
    /// 创建半开源文本区间。 / Create a half-open source span.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// 起始码点索引。 / Inclusive code-point start.
    pub const fn start(self) -> usize {
        self.start
    }

    /// 结束码点索引。 / Exclusive code-point end.
    pub const fn end(self) -> usize {
        self.end
    }

    /// 区间长度。 / Span length.
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// 区间是否为空。 / Whether the span is empty.
    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }
}

/// Python 兼容标量词法单元类型。
/// Python-compatible scalar token kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LegacyScalarTokenKind {
    Number,
    Identifier,
    Plus,
    Minus,
    Star,
    Slash,
    LeftParenthesis,
    RightParenthesis,
    EndOfFile,
}

impl LegacyScalarTokenKind {
    /// 回到 Python `TokenType.value` 契约。
    /// Return the Python `TokenType.value` contract.
    pub fn python_value(self) -> &'static str {
        match self {
            Self::Number => "NUMBER",
            Self::Identifier => "IDENT",
            Self::Plus => "PLUS",
            Self::Minus => "MINUS",
            Self::Star => "STAR",
            Self::Slash => "SLASH",
            Self::LeftParenthesis => "LPAREN",
            Self::RightParenthesis => "RPAREN",
            Self::EndOfFile => "EOF",
        }
    }
}

/// Python 兼容标量词法单元。
/// Python-compatible scalar token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyScalarToken {
    kind: LegacyScalarTokenKind,
    span: LegacyTextSpan,
}

impl LegacyScalarToken {
    const fn new(kind: LegacyScalarTokenKind, span: LegacyTextSpan) -> Self {
        Self { kind, span }
    }

    /// 获取词法单元类型。 / Get the token kind.
    pub const fn kind(self) -> LegacyScalarTokenKind {
        self.kind
    }

    /// 获取原文本区间。 / Get the source span.
    pub const fn span(self) -> LegacyTextSpan {
        self.span
    }
}

/// Python 标量解析产生的中性常量。
/// Neutral constant produced by the Python scalar parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyScalarAtom {
    /// 原文本中的整数，包括宿主接受的 Unicode 数字字符。
    /// Integer text from the source, including host-accepted Unicode digits.
    Integer(LegacyTextSpan),
    /// 原文本中的浮点数文本。 / Floating-point source text.
    Float(LegacyTextSpan),
    /// 历史宽松解析器产生的合成整数零。 / Synthetic integer zero from the permissive parser.
    Zero,
}

/// Python S-表达式反序列化产生的中性原子。
/// Neutral atom produced by Python S-expression deserialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacySerdeAtom {
    /// 已按 Python `token[1:-1]` 规则截取的字符串内容。
    /// String content selected by the Python `token[1:-1]` rule.
    Quoted(LegacyTextSpan),
    /// 未加引号的文本；布尔值表示优先尝试浮点转换。
    /// Unquoted text; the boolean requests a float conversion before integer conversion.
    Bare {
        span: LegacyTextSpan,
        prefer_float: bool,
    },
    /// 空输入、未知运算符或空括号产生的合成整数零。
    /// Synthetic integer zero for empty input, unknown operators, or empty parentheses.
    Zero,
}

/// Python 表达式运算符。
/// Python expression operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LegacyExpressionOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Negate,
    And,
    Or,
    Not,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl LegacyExpressionOperator {
    /// 回到 Python `ExpressionOperator.value` 契约。
    /// Return the Python `ExpressionOperator.value` contract.
    pub fn python_value(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "sub",
            Self::Multiply => "mul",
            Self::Divide => "div",
            Self::Negate => "neg",
            Self::And => "and",
            Self::Or => "or",
            Self::Not => "not",
            Self::Equal => "eq",
            Self::NotEqual => "ne",
            Self::Less => "lt",
            Self::LessOrEqual => "le",
            Self::Greater => "gt",
            Self::GreaterOrEqual => "ge",
        }
    }

    fn from_serde_symbol(code_points: &[LegacyCodePoint], span: LegacyTextSpan) -> Option<Self> {
        [
            ("+", Self::Add),
            ("-", Self::Negate),
            ("*", Self::Multiply),
            ("/", Self::Divide),
            ("&&", Self::And),
            ("||", Self::Or),
            ("!", Self::Not),
            ("==", Self::Equal),
            ("!=", Self::NotEqual),
            ("<", Self::Less),
            ("<=", Self::LessOrEqual),
            (">", Self::Greater),
            (">=", Self::GreaterOrEqual),
        ]
        .into_iter()
        .find_map(|(symbol, operator)| {
            span_matches_ascii(code_points, span, symbol.as_bytes()).then_some(operator)
        })
    }
}

/// 与宿主对象无关的表达式语法树。
/// Host-agnostic expression syntax tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegacyExpression<A> {
    Constant(A),
    Reference(LegacyTextSpan),
    Binary {
        operator: LegacyExpressionOperator,
        left: Box<Self>,
        right: Box<Self>,
    },
    Unary {
        operator: LegacyExpressionOperator,
        operand: Box<Self>,
    },
}

/// S-表达式反序列化错误。
/// S-expression deserialization error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacySerdeParseError {
    /// 左括号后缺少运算符词法单元。
    /// The opening parenthesis is not followed by an operator token.
    MissingOperator,
}

impl Display for LegacySerdeParseError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingOperator => formatter.write_str("missing S-expression operator"),
        }
    }
}

impl std::error::Error for LegacySerdeParseError {}

/// 标量表达式解析错误。
/// Scalar-expression parse error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyScalarParseError {
    /// 历史解析器访问了词法序列末尾之后的位置。
    /// The historical parser accessed a position beyond the token sequence.
    TokenIndexOutOfBounds,
}

impl Display for LegacyScalarParseError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TokenIndexOutOfBounds => formatter.write_str("scalar token index out of bounds"),
        }
    }
}

impl std::error::Error for LegacyScalarParseError {}

/// S-表达式词法单元类型。 / S-expression token kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacySerdeTokenKind {
    Atom,
    LeftParenthesis,
    RightParenthesis,
}

/// S-表达式词法单元。 / S-expression token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacySerdeToken {
    kind: LegacySerdeTokenKind,
    span: LegacyTextSpan,
}

impl LegacySerdeToken {
    const fn new(kind: LegacySerdeTokenKind, span: LegacyTextSpan) -> Self {
        Self { kind, span }
    }

    /// 获取词法单元类型。 / Get the token kind.
    pub const fn kind(self) -> LegacySerdeTokenKind {
        self.kind
    }

    /// 获取原文本区间。 / Get the source span.
    pub const fn span(self) -> LegacyTextSpan {
        self.span
    }
}

fn rust_code_points(text: &str) -> Vec<LegacyCodePoint> {
    text.chars().map(LegacyCodePoint::from_char).collect()
}

fn ascii_code_point(code_point: u32, expected: u8) -> bool {
    code_point == u32::from(expected)
}

fn span_matches_ascii(
    code_points: &[LegacyCodePoint],
    span: LegacyTextSpan,
    expected: &[u8],
) -> bool {
    span.len() == expected.len()
        && code_points[span.start()..span.end()]
            .iter()
            .zip(expected)
            .all(|(character, expected)| ascii_code_point(character.code_point(), *expected))
}

fn span_contains_ascii(
    code_points: &[LegacyCodePoint],
    span: LegacyTextSpan,
    expected: u8,
) -> bool {
    code_points[span.start()..span.end()]
        .iter()
        .any(|character| ascii_code_point(character.code_point(), expected))
}

fn is_python_identifier_start(character: LegacyCodePoint) -> bool {
    character.is_alpha() || ascii_code_point(character.code_point(), b'_')
}

fn is_python_identifier_continue(character: LegacyCodePoint) -> bool {
    character.is_alnum() || ascii_code_point(character.code_point(), b'_')
}

/// 按已发布的 Python 标量 Lexer 行为分词。
/// Tokenize according to the published Python scalar lexer behavior.
pub fn tokenize_legacy_scalar_code_points(
    code_points: &[LegacyCodePoint],
) -> Vec<LegacyScalarToken> {
    let mut tokens = Vec::with_capacity(code_points.len() + 1);
    let mut position = 0;

    while position < code_points.len() {
        let character = code_points[position];
        let code_point = character.code_point();

        if matches!(code_point, 0x20 | 0x09 | 0x0A | 0x0D) {
            position += 1;
            continue;
        }

        if character.is_digit()
            || (code_point == u32::from(b'-')
                && position + 1 < code_points.len()
                && code_points[position + 1].is_digit())
        {
            let start = position;
            if code_point == u32::from(b'-') {
                position += 1;
            }
            while position < code_points.len() && code_points[position].is_digit() {
                position += 1;
            }
            if position < code_points.len()
                && ascii_code_point(code_points[position].code_point(), b'.')
            {
                position += 1;
                while position < code_points.len() && code_points[position].is_digit() {
                    position += 1;
                }
            }
            tokens.push(LegacyScalarToken::new(
                LegacyScalarTokenKind::Number,
                LegacyTextSpan::new(start, position),
            ));
            continue;
        }

        if is_python_identifier_start(character) {
            let start = position;
            while position < code_points.len()
                && is_python_identifier_continue(code_points[position])
            {
                position += 1;
            }
            tokens.push(LegacyScalarToken::new(
                LegacyScalarTokenKind::Identifier,
                LegacyTextSpan::new(start, position),
            ));
            continue;
        }

        let kind = match code_point {
            value if ascii_code_point(value, b'+') => Some(LegacyScalarTokenKind::Plus),
            value if ascii_code_point(value, b'-') => Some(LegacyScalarTokenKind::Minus),
            value if ascii_code_point(value, b'*') => Some(LegacyScalarTokenKind::Star),
            value if ascii_code_point(value, b'/') => Some(LegacyScalarTokenKind::Slash),
            value if ascii_code_point(value, b'(') => Some(LegacyScalarTokenKind::LeftParenthesis),
            value if ascii_code_point(value, b')') => Some(LegacyScalarTokenKind::RightParenthesis),
            _ => None,
        };
        if let Some(kind) = kind {
            tokens.push(LegacyScalarToken::new(
                kind,
                LegacyTextSpan::new(position, position + 1),
            ));
            position += 1;
            continue;
        }

        // 历史 Lexer 会跳过未知字符。
        // The historical lexer skips unknown characters.
        position += 1;
    }

    tokens.push(LegacyScalarToken::new(
        LegacyScalarTokenKind::EndOfFile,
        LegacyTextSpan::new(code_points.len(), code_points.len()),
    ));
    tokens
}

/// 按 Rust Unicode 属性分词，供不依赖 Python 的调用方使用。
/// Tokenize with Rust Unicode properties for Python-independent callers.
pub fn tokenize_legacy_scalar_expression(text: &str) -> Vec<LegacyScalarToken> {
    tokenize_legacy_scalar_code_points(&rust_code_points(text))
}

struct LegacyScalarParser<'a> {
    code_points: &'a [LegacyCodePoint],
    tokens: Vec<LegacyScalarToken>,
    position: usize,
}

impl<'a> LegacyScalarParser<'a> {
    fn new(code_points: &'a [LegacyCodePoint], tokens: Vec<LegacyScalarToken>) -> Self {
        Self {
            code_points,
            tokens,
            position: 0,
        }
    }

    fn current(&self) -> Result<LegacyScalarToken, LegacyScalarParseError> {
        self.tokens
            .get(self.position)
            .copied()
            .ok_or(LegacyScalarParseError::TokenIndexOutOfBounds)
    }

    fn advance(&mut self) -> Result<LegacyScalarToken, LegacyScalarParseError> {
        let token = self.current()?;
        self.position += 1;
        Ok(token)
    }

    fn parse_expression(
        &mut self,
    ) -> Result<LegacyExpression<LegacyScalarAtom>, LegacyScalarParseError> {
        let mut left = self.parse_term()?;

        while matches!(
            self.current()?.kind(),
            LegacyScalarTokenKind::Plus | LegacyScalarTokenKind::Minus
        ) {
            let operator = match self.advance()?.kind() {
                LegacyScalarTokenKind::Plus => LegacyExpressionOperator::Add,
                LegacyScalarTokenKind::Minus => LegacyExpressionOperator::Subtract,
                _ => unreachable!("loop only enters for additive tokens"),
            };
            let right = self.parse_term()?;
            left = LegacyExpression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_term(&mut self) -> Result<LegacyExpression<LegacyScalarAtom>, LegacyScalarParseError> {
        let mut left = self.parse_factor()?;

        while matches!(
            self.current()?.kind(),
            LegacyScalarTokenKind::Star | LegacyScalarTokenKind::Slash
        ) {
            let operator = match self.advance()?.kind() {
                LegacyScalarTokenKind::Star => LegacyExpressionOperator::Multiply,
                LegacyScalarTokenKind::Slash => LegacyExpressionOperator::Divide,
                _ => unreachable!("loop only enters for multiplicative tokens"),
            };
            let right = self.parse_factor()?;
            left = LegacyExpression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_factor(
        &mut self,
    ) -> Result<LegacyExpression<LegacyScalarAtom>, LegacyScalarParseError> {
        if self.current()?.kind() == LegacyScalarTokenKind::Minus {
            self.advance()?;
            return Ok(LegacyExpression::Unary {
                operator: LegacyExpressionOperator::Negate,
                operand: Box::new(self.parse_factor()?),
            });
        }
        self.parse_atom()
    }

    fn parse_atom(&mut self) -> Result<LegacyExpression<LegacyScalarAtom>, LegacyScalarParseError> {
        match self.current()?.kind() {
            LegacyScalarTokenKind::Number => {
                let span = self.advance()?.span();
                let atom = if span_contains_ascii(self.code_points, span, b'.') {
                    LegacyScalarAtom::Float(span)
                } else {
                    LegacyScalarAtom::Integer(span)
                };
                Ok(LegacyExpression::Constant(atom))
            }
            LegacyScalarTokenKind::Identifier => {
                let span = self.advance()?.span();
                Ok(LegacyExpression::Reference(span))
            }
            LegacyScalarTokenKind::LeftParenthesis => {
                self.advance()?;
                let expression = self.parse_expression()?;
                // Python 的历史 `_expect()` 不校验词法单元类型，只消费当前位置。
                // Python's historical `_expect()` does not validate the token type and only
                // consumes the current position.
                self.advance()?;
                Ok(expression)
            }
            _ => Ok(LegacyExpression::Constant(LegacyScalarAtom::Zero)),
        }
    }
}

/// 从宿主码点解析 Python 标量表达式。
/// Parse a Python scalar expression from host code points.
pub fn parse_legacy_scalar_code_points(
    code_points: &[LegacyCodePoint],
) -> Result<LegacyExpression<LegacyScalarAtom>, LegacyScalarParseError> {
    let tokens = tokenize_legacy_scalar_code_points(code_points);
    LegacyScalarParser::new(code_points, tokens).parse_expression()
}

/// 从 Rust 字符串解析 Python 标量表达式。
/// Parse a Python scalar expression from a Rust string.
pub fn parse_legacy_scalar_expression(
    text: &str,
) -> Result<LegacyExpression<LegacyScalarAtom>, LegacyScalarParseError> {
    parse_legacy_scalar_code_points(&rust_code_points(text))
}

/// 按 Python S-表达式反序列化器分词。
/// Tokenize according to the Python S-expression deserializer.
pub fn tokenize_legacy_serde_code_points(code_points: &[LegacyCodePoint]) -> Vec<LegacySerdeToken> {
    let mut tokens = Vec::with_capacity(code_points.len());
    let mut position = 0;

    while position < code_points.len() {
        let character = code_points[position];
        let code_point = character.code_point();

        if matches!(code_point, 0x20 | 0x09 | 0x0A | 0x0D) {
            position += 1;
            continue;
        }

        if matches!(code_point, value if ascii_code_point(value, b'(')) {
            tokens.push(LegacySerdeToken::new(
                LegacySerdeTokenKind::LeftParenthesis,
                LegacyTextSpan::new(position, position + 1),
            ));
            position += 1;
            continue;
        }

        if matches!(code_point, value if ascii_code_point(value, b')')) {
            tokens.push(LegacySerdeToken::new(
                LegacySerdeTokenKind::RightParenthesis,
                LegacyTextSpan::new(position, position + 1),
            ));
            position += 1;
            continue;
        }

        if matches!(
            code_point,
            value if ascii_code_point(value, b'\'') || ascii_code_point(value, b'"')
        ) {
            let quote = code_point;
            let start = position;
            position += 1;
            while position < code_points.len() && code_points[position].code_point() != quote {
                position += 1;
            }
            if position < code_points.len() {
                position += 1;
            }
            tokens.push(LegacySerdeToken::new(
                LegacySerdeTokenKind::Atom,
                LegacyTextSpan::new(start, position),
            ));
            continue;
        }

        let start = position;
        if ascii_code_point(code_point, b'-') {
            position += 1;
        }
        while position < code_points.len()
            && (code_points[position].is_alnum()
                || matches!(
                    code_points[position].code_point(),
                    value if ascii_code_point(value, b'.')
                        || ascii_code_point(value, b'_')
                ))
        {
            position += 1;
        }
        if position > start {
            tokens.push(LegacySerdeToken::new(
                LegacySerdeTokenKind::Atom,
                LegacyTextSpan::new(start, position),
            ));
            continue;
        }

        if position + 1 < code_points.len() {
            let pair = LegacyTextSpan::new(position, position + 2);
            if [
                b"&&".as_slice(),
                b"||".as_slice(),
                b"!=".as_slice(),
                b"<=".as_slice(),
                b">=".as_slice(),
            ]
            .into_iter()
            .any(|candidate| span_matches_ascii(code_points, pair, candidate))
            {
                tokens.push(LegacySerdeToken::new(LegacySerdeTokenKind::Atom, pair));
                position += 2;
                continue;
            }
        }

        if matches!(
            code_point,
            value if [
                b'+',
                b'-',
                b'*',
                b'/',
                b'<',
                b'>',
                b'!',
                b'=',
            ]
            .into_iter()
            .any(|operator| ascii_code_point(value, operator))
        ) {
            tokens.push(LegacySerdeToken::new(
                LegacySerdeTokenKind::Atom,
                LegacyTextSpan::new(position, position + 1),
            ));
            position += 1;
            continue;
        }

        position += 1;
    }

    tokens
}

/// 按 Rust Unicode 属性分词，供不依赖 Python 的调用方使用。
/// Tokenize with Rust Unicode properties for Python-independent callers.
pub fn tokenize_legacy_serde_expression(text: &str) -> Vec<LegacySerdeToken> {
    tokenize_legacy_serde_code_points(&rust_code_points(text))
}

struct LegacySerdeParser<'a> {
    code_points: &'a [LegacyCodePoint],
    tokens: Vec<LegacySerdeToken>,
    position: usize,
}

impl<'a> LegacySerdeParser<'a> {
    fn new(code_points: &'a [LegacyCodePoint], tokens: Vec<LegacySerdeToken>) -> Self {
        Self {
            code_points,
            tokens,
            position: 0,
        }
    }

    fn parse(&mut self) -> Result<LegacyExpression<LegacySerdeAtom>, LegacySerdeParseError> {
        let Some(token) = self.tokens.get(self.position).copied() else {
            return Ok(zero_serde_expression());
        };

        if token.kind() == LegacySerdeTokenKind::LeftParenthesis {
            self.position += 1;
            let operator_token = self
                .tokens
                .get(self.position)
                .copied()
                .ok_or(LegacySerdeParseError::MissingOperator)?;
            self.position += 1;

            let mut operands = Vec::new();
            while self.position < self.tokens.len()
                && self.tokens[self.position].kind() != LegacySerdeTokenKind::RightParenthesis
            {
                operands.push(self.parse()?);
            }
            if self.position < self.tokens.len() {
                self.position += 1;
            }

            let Some(operator) = LegacyExpressionOperator::from_serde_symbol(
                self.code_points,
                operator_token.span(),
            ) else {
                return Ok(zero_serde_expression());
            };

            return Ok(match operands.len() {
                0 => zero_serde_expression(),
                1 => LegacyExpression::Unary {
                    operator,
                    operand: Box::new(operands.remove(0)),
                },
                _ => {
                    let mut operands = operands.into_iter();
                    LegacyExpression::Binary {
                        operator,
                        left: Box::new(operands.next().expect("length checked")),
                        right: Box::new(operands.next().expect("length checked")),
                    }
                }
            });
        }

        self.position += 1;
        let span = token.span();
        let first = self.code_points[span.start()].code_point();
        if ascii_code_point(first, b'\'') || ascii_code_point(first, b'"') {
            let inner_end = span.end().saturating_sub(1).min(span.end());
            let inner_start = (span.start() + 1).min(inner_end);
            return Ok(LegacyExpression::Constant(LegacySerdeAtom::Quoted(
                LegacyTextSpan::new(inner_start, inner_end),
            )));
        }

        Ok(LegacyExpression::Constant(LegacySerdeAtom::Bare {
            span,
            prefer_float: span_contains_ascii(self.code_points, span, b'.'),
        }))
    }
}

fn zero_serde_expression() -> LegacyExpression<LegacySerdeAtom> {
    LegacyExpression::Constant(LegacySerdeAtom::Zero)
}

/// 从宿主码点解析已发布的 Python S-表达式格式。
/// Parse the published Python S-expression format from host code points.
pub fn parse_legacy_serde_code_points(
    code_points: &[LegacyCodePoint],
) -> Result<LegacyExpression<LegacySerdeAtom>, LegacySerdeParseError> {
    let tokens = tokenize_legacy_serde_code_points(code_points);
    LegacySerdeParser::new(code_points, tokens).parse()
}

/// 从 Rust 字符串解析已发布的 Python S-表达式格式。
/// Parse the published Python S-expression format from a Rust string.
pub fn parse_legacy_serde_expression(
    text: &str,
) -> Result<LegacyExpression<LegacySerdeAtom>, LegacySerdeParseError> {
    parse_legacy_serde_code_points(&rust_code_points(text))
}

/// 将标量 parser 的运算符映射为宿主运算符。
/// Map a scalar parser operator to a host operator.
pub fn legacy_scalar_binary_operator(
    operator: LegacyExpressionOperator,
) -> Option<HostBinaryOperator> {
    match operator {
        LegacyExpressionOperator::Add => Some(HostBinaryOperator::Add),
        LegacyExpressionOperator::Subtract => Some(HostBinaryOperator::Subtract),
        LegacyExpressionOperator::Multiply => Some(HostBinaryOperator::Multiply),
        LegacyExpressionOperator::Divide => Some(HostBinaryOperator::Divide),
        _ => None,
    }
}

/// 将标量 parser 的一元运算符映射为宿主运算符。
/// Map a scalar parser unary operator to a host operator.
pub fn legacy_scalar_unary_operator(
    operator: LegacyExpressionOperator,
) -> Option<HostUnaryOperator> {
    match operator {
        LegacyExpressionOperator::Negate => Some(HostUnaryOperator::Negate),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span_text(text: &str, span: LegacyTextSpan) -> String {
        text.chars().skip(span.start()).take(span.len()).collect()
    }

    fn integer(start: usize, end: usize) -> LegacyExpression<LegacyScalarAtom> {
        LegacyExpression::Constant(LegacyScalarAtom::Integer(LegacyTextSpan::new(start, end)))
    }

    fn reference(start: usize, end: usize) -> LegacyExpression<LegacyScalarAtom> {
        LegacyExpression::Reference(LegacyTextSpan::new(start, end))
    }

    fn serde_integer(start: usize, end: usize) -> LegacyExpression<LegacySerdeAtom> {
        LegacyExpression::Constant(LegacySerdeAtom::Bare {
            span: LegacyTextSpan::new(start, end),
            prefer_float: false,
        })
    }

    fn serde_reference(start: usize, end: usize) -> LegacyExpression<LegacySerdeAtom> {
        LegacyExpression::Constant(LegacySerdeAtom::Bare {
            span: LegacyTextSpan::new(start, end),
            prefer_float: false,
        })
    }

    #[test]
    fn scalar_lexer_skips_unknown_characters_and_merges_negative_numbers() {
        let text = "@-3.14 x";
        let tokens = tokenize_legacy_scalar_expression(text);
        assert_eq!(
            tokens.iter().map(|token| token.kind()).collect::<Vec<_>>(),
            vec![
                LegacyScalarTokenKind::Number,
                LegacyScalarTokenKind::Identifier,
                LegacyScalarTokenKind::EndOfFile,
            ]
        );
        assert_eq!(span_text(text, tokens[0].span()), "-3.14");
        assert_eq!(span_text(text, tokens[1].span()), "x");
    }

    #[test]
    fn scalar_parser_preserves_precedence_and_zero_fallback() {
        assert_eq!(
            parse_legacy_scalar_expression("2 + 3 * 4").unwrap(),
            LegacyExpression::Binary {
                operator: LegacyExpressionOperator::Add,
                left: Box::new(integer(0, 1)),
                right: Box::new(LegacyExpression::Binary {
                    operator: LegacyExpressionOperator::Multiply,
                    left: Box::new(integer(4, 5)),
                    right: Box::new(integer(8, 9)),
                }),
            }
        );

        assert_eq!(
            parse_legacy_scalar_expression("x +").unwrap(),
            LegacyExpression::Binary {
                operator: LegacyExpressionOperator::Add,
                left: Box::new(reference(0, 1)),
                right: Box::new(LegacyExpression::Constant(LegacyScalarAtom::Zero)),
            }
        );
    }

    #[test]
    fn scalar_parser_ignores_trailing_tokens() {
        assert_eq!(
            parse_legacy_scalar_expression("x ignored").unwrap(),
            reference(0, 1)
        );
    }

    #[test]
    fn scalar_parser_reports_token_indexes_past_end() {
        for text in ["(", "5-(98", "((x"] {
            assert_eq!(
                parse_legacy_scalar_expression(text),
                Err(LegacyScalarParseError::TokenIndexOutOfBounds),
                "{text}"
            );
        }
    }

    #[test]
    fn scalar_lexer_uses_host_classification_and_preserves_surrogate_positions() {
        let code_points = [
            LegacyCodePoint::new(0x00BC, false, false, true),
            LegacyCodePoint::new(0xD800, false, false, false),
            LegacyCodePoint::new(u32::from(b'x'), false, true, true),
            LegacyCodePoint::new(0x0305, false, false, false),
        ];
        let tokens = tokenize_legacy_scalar_code_points(&code_points);
        assert_eq!(
            tokens.iter().map(|token| token.kind()).collect::<Vec<_>>(),
            vec![
                LegacyScalarTokenKind::Identifier,
                LegacyScalarTokenKind::EndOfFile,
            ]
        );
        assert_eq!(tokens[0].span(), LegacyTextSpan::new(2, 3));
    }

    #[test]
    fn serde_parser_preserves_negate_alias_for_binary_minus() {
        assert_eq!(
            parse_legacy_serde_expression("(- x 2)").unwrap(),
            LegacyExpression::Binary {
                operator: LegacyExpressionOperator::Negate,
                left: Box::new(serde_reference(3, 4)),
                right: Box::new(serde_integer(5, 6)),
            }
        );
    }

    #[test]
    fn serde_parser_unknown_operator_falls_back_to_zero() {
        assert_eq!(
            parse_legacy_serde_expression("(?? x 1)").unwrap(),
            LegacyExpression::Constant(LegacySerdeAtom::Zero)
        );
    }

    #[test]
    fn serde_parser_truncates_binary_operands() {
        let expression = parse_legacy_serde_expression("(+ x 1 2)").unwrap();
        let LegacyExpression::Binary {
            operator,
            left,
            right,
        } = expression
        else {
            panic!("expected binary expression");
        };
        assert_eq!(operator, LegacyExpressionOperator::Add);
        assert_eq!(*left, serde_reference(3, 4));
        assert_eq!(*right, serde_integer(5, 6));
    }

    #[test]
    fn serde_parser_reports_a_missing_operator_token() {
        assert_eq!(
            parse_legacy_serde_expression("("),
            Err(LegacySerdeParseError::MissingOperator)
        );
    }

    #[test]
    fn serde_quoted_atom_keeps_python_slice_rule_and_surrogate_position() {
        let code_points = [
            LegacyCodePoint::new(u32::from(b'\''), false, false, false),
            LegacyCodePoint::new(0xD800, false, false, false),
            LegacyCodePoint::new(u32::from(b'\''), false, false, false),
        ];
        assert_eq!(
            parse_legacy_serde_code_points(&code_points).unwrap(),
            LegacyExpression::Constant(LegacySerdeAtom::Quoted(LegacyTextSpan::new(1, 2)))
        );
    }
}
