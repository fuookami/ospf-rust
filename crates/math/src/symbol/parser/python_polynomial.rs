//! Python 多项式解析兼容宿主 / Python polynomial parser compatibility host
//!
//! Python 公开的 `PolynomialLexer` 与 `PolynomialParser` 具有一组已经发布的历史
//! 语义：未知字符截断、隐式乘法、宽松括号消费以及空多项式回退。本模块把这些
//! 词法和语法决策保留在 Rust，宿主只提供 Python 的字符分类与最终 DTO 构造。
//! The public Python lexer and parser have published historical behavior: unknown
//! characters truncate input, multiplication may be implicit, closing parentheses are
//! consumed permissively, and missing operands become empty polynomials. This module
//! keeps those decisions in Rust; the host only supplies Python character classes and
//! constructs the final DTOs.

use std::fmt;

use num_bigint::BigUint;
use num_traits::{One, Zero};

/// 由 Python 宿主分类的单字符。
/// A source code point classified by the Python host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PolynomialCodePoint {
    code_point: u32,
    decimal_value: Option<u32>,
    is_alpha: bool,
    is_alnum: bool,
    is_space: bool,
}

impl PolynomialCodePoint {
    /// 创建宿主码点。
    ///
    /// Create a host code point.
    ///
    /// Args:
    ///     code_point: Unicode 码点 / Unicode code point.
    ///     decimal_value: Python `unicodedata.decimal` 值 / Python decimal value.
    ///     is_alpha: Python `str.isalpha()` 结果 / Python alpha classification.
    ///     is_alnum: Python `str.isalnum()` 结果 / Python alphanumeric classification.
    ///     is_space: Python `str.isspace()` 结果 / Python whitespace classification.
    pub const fn new(
        code_point: u32,
        decimal_value: Option<u32>,
        is_alpha: bool,
        is_alnum: bool,
        is_space: bool,
    ) -> Self {
        Self {
            code_point,
            decimal_value,
            is_alpha,
            is_alnum,
            is_space,
        }
    }

    /// 返回 Unicode 码点。
    ///
    /// Return the Unicode code point.
    pub const fn code_point(self) -> u32 {
        self.code_point
    }

    /// 返回 Python 十进制数字值。
    ///
    /// Return the Python decimal digit value.
    pub const fn decimal_value(self) -> Option<u32> {
        self.decimal_value
    }

    /// 判断 Python `str.isalpha()`。
    ///
    /// Return Python `str.isalpha()`.
    pub const fn is_alpha(self) -> bool {
        self.is_alpha
    }

    /// 判断 Python `str.isalnum()`。
    ///
    /// Return Python `str.isalnum()`.
    pub const fn is_alnum(self) -> bool {
        self.is_alnum
    }

    /// 判断 Python `str.isspace()`。
    ///
    /// Return Python `str.isspace()`.
    pub const fn is_space(self) -> bool {
        self.is_space
    }

    fn is_ascii(self, expected: u8) -> bool {
        self.code_point == u32::from(expected)
    }
}

/// 原文本中的半开码点区间。
/// Half-open code-point span in the source text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PolynomialTextSpan {
    start: usize,
    end: usize,
}

impl PolynomialTextSpan {
    /// 创建码点区间。
    ///
    /// Create a code-point span.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// 返回包含式起始位置。
    ///
    /// Return the inclusive start.
    pub const fn start(self) -> usize {
        self.start
    }

    /// 返回排除式结束位置。
    ///
    /// Return the exclusive end.
    pub const fn end(self) -> usize {
        self.end
    }
}

/// Python 公开 `TokenKind` 对应的词法单元类型。
/// Token kind corresponding to the public Python `TokenKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PolynomialTokenKind {
    Number,
    Variable,
    Plus,
    Minus,
    Star,
    Caret,
    LeftParenthesis,
    RightParenthesis,
    EndOfFile,
}

impl PolynomialTokenKind {
    /// 返回 Python 枚举值。
    ///
    /// Return the Python enum value.
    pub const fn python_value(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Variable => "variable",
            Self::Plus => "+",
            Self::Minus => "-",
            Self::Star => "*",
            Self::Caret => "^",
            Self::LeftParenthesis => "(",
            Self::RightParenthesis => ")",
            Self::EndOfFile => "eof",
        }
    }
}

/// 原文本词法单元。
/// Source token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolynomialToken {
    kind: PolynomialTokenKind,
    span: PolynomialTextSpan,
}

impl PolynomialToken {
    const fn new(kind: PolynomialTokenKind, span: PolynomialTextSpan) -> Self {
        Self { kind, span }
    }

    /// 返回词法单元类型。
    ///
    /// Return the token kind.
    pub const fn kind(self) -> PolynomialTokenKind {
        self.kind
    }

    /// 返回原文本区间。
    ///
    /// Return the source span.
    pub const fn span(self) -> PolynomialTextSpan {
        self.span
    }
}

/// 一个有序标准单项式。
/// An ordered canonical monomial.
#[derive(Clone, Debug, PartialEq)]
pub struct PolynomialTerm {
    coefficient: f64,
    powers: Vec<(String, BigUint)>,
}

impl PolynomialTerm {
    /// 创建标准单项式。
    ///
    /// Create a canonical monomial.
    pub fn new(coefficient: f64, powers: Vec<(String, BigUint)>) -> Self {
        Self {
            coefficient,
            powers,
        }
    }

    /// 返回系数。
    ///
    /// Return the coefficient.
    pub const fn coefficient(&self) -> f64 {
        self.coefficient
    }

    /// 返回按首次插入顺序排列的符号幂次。
    ///
    /// Return symbol powers in first-insertion order.
    pub fn powers(&self) -> &[(String, BigUint)] {
        &self.powers
    }
}

/// 兼容解析失败。
/// Compatibility parsing failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolynomialParseError {
    /// 历史解析器在越过 EOF 后继续读取当前词法单元。
    /// The historical parser read the current token after advancing beyond EOF.
    IndexOutOfRange,
    /// `int(token.text)` 失败，并携带原始词法单元文本。
    /// `int(token.text)` failed and carries the original token text.
    InvalidInteger(String),
}

impl fmt::Display for PolynomialParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IndexOutOfRange => formatter.write_str("list index out of range"),
            Self::InvalidInteger(text) => {
                write!(
                    formatter,
                    "invalid literal for int() with base 10: '{text}'"
                )
            }
        }
    }
}

impl std::error::Error for PolynomialParseError {}

fn is_variable_start(character: PolynomialCodePoint) -> bool {
    character.is_ascii(b'_')
        || (character.code_point <= u32::from(u8::MAX)
            && (u8::try_from(character.code_point).is_ok_and(|value| value.is_ascii_alphabetic())))
}

fn is_variable_continue(character: PolynomialCodePoint) -> bool {
    character.is_alnum() || character.is_ascii(b'_')
}

/// 按 Python `PolynomialLexer` 的公开语义分词。
///
/// Tokenize with the published semantics of Python `PolynomialLexer`.
///
/// Args:
///     code_points: 由 Python 分类后的源字符 / Python-classified source characters.
///
/// Returns:
///     词法单元列表，始终以 EOF 结束 / Tokens, always ending in EOF.
pub fn tokenize_python_polynomial_code_points(
    code_points: &[PolynomialCodePoint],
) -> Vec<PolynomialToken> {
    let mut tokens = Vec::with_capacity(code_points.len() + 1);
    let mut position = 0;

    while position < code_points.len() {
        let character = code_points[position];

        if character.is_space() {
            position += 1;
            continue;
        }

        let decimal_start = character.decimal_value().is_some()
            || (character.is_ascii(b'.')
                && position + 1 < code_points.len()
                && code_points[position + 1].decimal_value().is_some());
        if decimal_start {
            let start = position;
            if character.is_ascii(b'.') {
                position += 1;
            } else {
                while position < code_points.len()
                    && code_points[position].decimal_value().is_some()
                {
                    position += 1;
                }
                if position < code_points.len() && code_points[position].is_ascii(b'.') {
                    position += 1;
                }
            }
            while position < code_points.len() && code_points[position].decimal_value().is_some() {
                position += 1;
            }
            tokens.push(PolynomialToken::new(
                PolynomialTokenKind::Number,
                PolynomialTextSpan::new(start, position),
            ));
            continue;
        }

        if is_variable_start(character) {
            let start = position;
            position += 1;
            while position < code_points.len() && is_variable_continue(code_points[position]) {
                position += 1;
            }
            tokens.push(PolynomialToken::new(
                PolynomialTokenKind::Variable,
                PolynomialTextSpan::new(start, position),
            ));
            continue;
        }

        let kind = match character.code_point() {
            value if value == u32::from(b'+') => Some(PolynomialTokenKind::Plus),
            value if value == u32::from(b'-') => Some(PolynomialTokenKind::Minus),
            value if value == u32::from(b'*') => Some(PolynomialTokenKind::Star),
            value if value == u32::from(b'^') => Some(PolynomialTokenKind::Caret),
            value if value == u32::from(b'(') => Some(PolynomialTokenKind::LeftParenthesis),
            value if value == u32::from(b')') => Some(PolynomialTokenKind::RightParenthesis),
            _ => None,
        };
        let Some(kind) = kind else {
            // 历史 Lexer 在首个未知字符处停止，并忽略剩余输入。
            // The historical lexer stops at the first unknown character and ignores the rest.
            break;
        };
        tokens.push(PolynomialToken::new(
            kind,
            PolynomialTextSpan::new(position, position + 1),
        ));
        position += 1;
    }

    tokens.push(PolynomialToken::new(
        PolynomialTokenKind::EndOfFile,
        PolynomialTextSpan::new(position, position),
    ));
    tokens
}

fn span_text(code_points: &[PolynomialCodePoint], span: PolynomialTextSpan) -> String {
    code_points[span.start()..span.end()]
        .iter()
        .filter_map(|character| char::from_u32(character.code_point()))
        .collect()
}

fn normalized_number_text(code_points: &[PolynomialCodePoint], span: PolynomialTextSpan) -> String {
    code_points[span.start()..span.end()]
        .iter()
        .map(|character| {
            character.decimal_value().map_or('.', |value| {
                char::from(b'0' + u8::try_from(value).unwrap_or(0))
            })
        })
        .collect()
}

fn parse_integer(
    code_points: &[PolynomialCodePoint],
    span: PolynomialTextSpan,
) -> Result<BigUint, PolynomialParseError> {
    let raw_text = span_text(code_points, span);
    let mut value = BigUint::zero();
    for character in &code_points[span.start()..span.end()] {
        let Some(digit) = character.decimal_value() else {
            return Err(PolynomialParseError::InvalidInteger(raw_text));
        };
        value = value * BigUint::from(10u8) + BigUint::from(digit);
    }
    Ok(value)
}

fn merge_powers(
    mut left: Vec<(String, BigUint)>,
    right: &[(String, BigUint)],
) -> Vec<(String, BigUint)> {
    for (symbol, power) in right {
        if let Some((_, current)) = left.iter_mut().find(|(name, _)| name == symbol) {
            *current += power;
        } else {
            left.push((symbol.clone(), power.clone()));
        }
    }
    left
}

fn add_terms(mut left: Vec<PolynomialTerm>, right: Vec<PolynomialTerm>) -> Vec<PolynomialTerm> {
    left.extend(right);
    left
}

fn subtract_terms(
    mut left: Vec<PolynomialTerm>,
    right: Vec<PolynomialTerm>,
) -> Vec<PolynomialTerm> {
    left.extend(
        right
            .into_iter()
            .map(|term| PolynomialTerm::new(-term.coefficient(), term.powers().to_vec())),
    );
    left
}

fn multiply_terms(left: &[PolynomialTerm], right: &[PolynomialTerm]) -> Vec<PolynomialTerm> {
    let mut result = Vec::with_capacity(left.len().saturating_mul(right.len()));
    for left_term in left {
        for right_term in right {
            result.push(PolynomialTerm::new(
                left_term.coefficient() * right_term.coefficient(),
                merge_powers(left_term.powers().to_vec(), right_term.powers()),
            ));
        }
    }
    result
}

fn power_terms(base: Vec<PolynomialTerm>, exponent: BigUint) -> Vec<PolynomialTerm> {
    if exponent.is_zero() {
        return vec![PolynomialTerm::new(1.0, Vec::new())];
    }
    if exponent.is_one() {
        return base;
    }

    let mut result = base.clone();
    let mut applied = BigUint::one();
    while applied < exponent {
        result = multiply_terms(&result, &base);
        applied += BigUint::one();
    }
    result
}

struct PolynomialParser<'a> {
    code_points: &'a [PolynomialCodePoint],
    tokens: Vec<PolynomialToken>,
    position: usize,
}

impl<'a> PolynomialParser<'a> {
    fn new(code_points: &'a [PolynomialCodePoint]) -> Self {
        Self {
            code_points,
            tokens: tokenize_python_polynomial_code_points(code_points),
            position: 0,
        }
    }

    fn current(&self) -> Result<PolynomialToken, PolynomialParseError> {
        self.tokens
            .get(self.position)
            .copied()
            .ok_or(PolynomialParseError::IndexOutOfRange)
    }

    fn advance(&mut self) -> Result<PolynomialToken, PolynomialParseError> {
        let token = self.current()?;
        self.position += 1;
        Ok(token)
    }

    fn expect(
        &mut self,
        _kind: PolynomialTokenKind,
    ) -> Result<PolynomialToken, PolynomialParseError> {
        // Python 的 `_ParserState.expect` 不校验类型，只消费当前词法单元。
        // Python `_ParserState.expect` does not validate the kind; it only consumes it.
        self.advance()
    }

    fn parse(mut self) -> Result<Vec<PolynomialTerm>, PolynomialParseError> {
        self.parse_expression()
    }

    fn parse_expression(&mut self) -> Result<Vec<PolynomialTerm>, PolynomialParseError> {
        let mut left = self.parse_term()?;
        loop {
            match self.current()?.kind() {
                PolynomialTokenKind::Plus => {
                    self.advance()?;
                    left = add_terms(left, self.parse_term()?);
                }
                PolynomialTokenKind::Minus => {
                    self.advance()?;
                    left = subtract_terms(left, self.parse_term()?);
                }
                _ => return Ok(left),
            }
        }
    }

    fn parse_term(&mut self) -> Result<Vec<PolynomialTerm>, PolynomialParseError> {
        let mut left = self.parse_factor()?;
        while self.current()?.kind() == PolynomialTokenKind::Star {
            self.advance()?;
            left = multiply_terms(&left, &self.parse_factor()?);
        }

        loop {
            match self.current()?.kind() {
                PolynomialTokenKind::Number
                | PolynomialTokenKind::Variable
                | PolynomialTokenKind::LeftParenthesis => {
                    left = multiply_terms(&left, &self.parse_factor()?);
                }
                _ => return Ok(left),
            }
        }
    }

    fn parse_factor(&mut self) -> Result<Vec<PolynomialTerm>, PolynomialParseError> {
        let mut base = self.parse_atom()?;
        if self.current()?.kind() == PolynomialTokenKind::Caret {
            self.advance()?;
            let exponent_token = self.expect(PolynomialTokenKind::Number)?;
            let exponent = parse_integer(self.code_points, exponent_token.span())?;
            base = power_terms(base, exponent);
        }
        Ok(base)
    }

    fn parse_atom(&mut self) -> Result<Vec<PolynomialTerm>, PolynomialParseError> {
        let token = self.current()?;
        match token.kind() {
            PolynomialTokenKind::LeftParenthesis => {
                self.advance()?;
                let result = self.parse_expression()?;
                self.expect(PolynomialTokenKind::RightParenthesis)?;
                Ok(result)
            }
            PolynomialTokenKind::Number => {
                self.advance()?;
                let coefficient = normalized_number_text(self.code_points, token.span())
                    .parse::<f64>()
                    .unwrap_or(0.0);
                Ok(vec![PolynomialTerm::new(coefficient, Vec::new())])
            }
            PolynomialTokenKind::Variable => {
                self.advance()?;
                Ok(vec![PolynomialTerm::new(
                    1.0,
                    vec![(span_text(self.code_points, token.span()), BigUint::one())],
                )])
            }
            _ => Ok(Vec::new()),
        }
    }
}

/// 按 Python `PolynomialParser` 的公开语义解析。
///
/// Parse with the published semantics of Python `PolynomialParser`.
///
/// Args:
///     code_points: 由 Python 分类后的源字符 / Python-classified source characters.
///
/// Returns:
///     有序标准单项式快照 / Ordered canonical-monomial snapshot.
pub fn parse_python_polynomial_code_points(
    code_points: &[PolynomialCodePoint],
) -> Result<Vec<PolynomialTerm>, PolynomialParseError> {
    PolynomialParser::new(code_points).parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code_points(text: &str) -> Vec<PolynomialCodePoint> {
        text.chars()
            .map(|character| {
                PolynomialCodePoint::new(
                    character as u32,
                    character.to_digit(10),
                    character.is_alphabetic(),
                    character.is_alphanumeric(),
                    character.is_whitespace(),
                )
            })
            .collect()
    }

    fn terms(text: &str) -> Vec<(f64, Vec<(String, u64)>)> {
        parse_python_polynomial_code_points(&code_points(text))
            .unwrap()
            .into_iter()
            .map(|term| {
                (
                    term.coefficient(),
                    term.powers()
                        .iter()
                        .map(|(symbol, power)| {
                            (
                                symbol.clone(),
                                power.to_u64_digits().first().copied().unwrap_or_default(),
                            )
                        })
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn lexer_stops_at_unknown_characters_and_keeps_eof() {
        let tokens = tokenize_python_polynomial_code_points(&code_points("x $ y"));
        assert_eq!(
            tokens.iter().map(|token| token.kind()).collect::<Vec<_>>(),
            vec![
                PolynomialTokenKind::Variable,
                PolynomialTokenKind::EndOfFile,
            ]
        );
    }

    #[test]
    fn parser_preserves_implicit_multiplication_and_term_order() {
        assert_eq!(
            terms("(x+1)(x-1)"),
            vec![
                (1.0, vec![("x".to_owned(), 2)]),
                (-1.0, vec![("x".to_owned(), 1)]),
                (1.0, vec![("x".to_owned(), 1)]),
                (-1.0, Vec::new()),
            ]
        );
    }

    #[test]
    fn parser_preserves_empty_fallback_and_zero_power() {
        assert!(terms("").is_empty());
        assert_eq!(terms("x^0"), vec![(1.0, Vec::new())]);
        assert_eq!(terms("x +").len(), 1);
    }

    #[test]
    fn parser_preserves_historical_errors() {
        assert_eq!(
            parse_python_polynomial_code_points(&code_points("(x+1")),
            Err(PolynomialParseError::IndexOutOfRange)
        );
        assert_eq!(
            parse_python_polynomial_code_points(&code_points("x^2.5")),
            Err(PolynomialParseError::InvalidInteger("2.5".to_owned()))
        );
        assert_eq!(
            parse_python_polynomial_code_points(&code_points("x^-1")),
            Err(PolynomialParseError::InvalidInteger("-".to_owned()))
        );
    }

    #[test]
    fn power_merging_uses_python_unbounded_integer_semantics() {
        let beyond_i64: BigUint = BigUint::from(1u8) << 63;
        let merged = merge_powers(
            vec![("x".to_owned(), beyond_i64.clone())],
            &[("x".to_owned(), beyond_i64.clone())],
        );

        assert_eq!(merged, vec![("x".to_owned(), BigUint::from(1u8) << 64)]);
    }
}
