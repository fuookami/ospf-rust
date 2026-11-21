//! Python 数值字面量解析兼容宿主 / Python numeric-literal compatibility host
//!
//! The shipped Python `NumberParser` uses two anchored regular expressions and
//! Python numeric constructors. Host code classifies Unicode code points; this
//! module owns whitespace trimming, grammar selection, sign/exponent handling and
//! normalization for the final Python `float` or `int` conversion.

/// 由 Python 宿主分类的单个数值源码码点。
/// A numeric source code point classified by the Python host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NumberCodePoint {
    code_point: u32,
    decimal_value: Option<u32>,
    is_space: bool,
}

impl NumberCodePoint {
    /// 创建宿主码点。
    /// Create a host code point.
    pub const fn new(code_point: u32, decimal_value: Option<u32>, is_space: bool) -> Self {
        Self {
            code_point,
            decimal_value,
            is_space,
        }
    }

    /// 返回 Unicode 码点。
    /// Return the Unicode code point.
    pub const fn code_point(self) -> u32 {
        self.code_point
    }

    /// 返回 Python 十进制数字值。
    /// Return the Python decimal value.
    pub const fn decimal_value(self) -> Option<u32> {
        self.decimal_value
    }

    /// 判断 Python `str.isspace()`。
    /// Return Python `str.isspace()`.
    pub const fn is_space(self) -> bool {
        self.is_space
    }

    fn is_ascii(self, expected: u8) -> bool {
        self.code_point == u32::from(expected)
    }
}

fn trimmed_bounds(code_points: &[NumberCodePoint]) -> Option<(usize, usize)> {
    let start = code_points
        .iter()
        .position(|character| !character.is_space())?;
    let end = code_points
        .iter()
        .rposition(|character| !character.is_space())?
        + 1;
    Some((start, end))
}

fn consume_decimal_digits(
    code_points: &[NumberCodePoint],
    position: &mut usize,
    end: usize,
) -> usize {
    let start = *position;
    while *position < end && code_points[*position].decimal_value().is_some() {
        *position += 1;
    }
    *position - start
}

fn normalized_text(code_points: &[NumberCodePoint], start: usize, end: usize) -> String {
    code_points[start..end]
        .iter()
        .map(|character| {
            character.decimal_value().map_or_else(
                || char::from_u32(character.code_point()).unwrap_or(char::REPLACEMENT_CHARACTER),
                |value| char::from(b'0' + u8::try_from(value).unwrap_or(0)),
            )
        })
        .collect()
}

/// 按 Python `_FLOAT_PATTERN.fullmatch()` 解析并规范化文本。
///
/// Match with the published Python `_FLOAT_PATTERN.fullmatch()` grammar and
/// normalize accepted Unicode decimal digits to ASCII.
pub fn parse_python_float_code_points(code_points: &[NumberCodePoint]) -> Option<String> {
    let (start, end) = trimmed_bounds(code_points)?;
    let mut position = start;

    if position < end
        && (code_points[position].is_ascii(b'+') || code_points[position].is_ascii(b'-'))
    {
        position += 1;
    }

    let integer_digits = consume_decimal_digits(code_points, &mut position, end);
    let has_mantissa = if integer_digits > 0 {
        if position < end && code_points[position].is_ascii(b'.') {
            position += 1;
            consume_decimal_digits(code_points, &mut position, end);
        }
        true
    } else if position < end
        && code_points[position].is_ascii(b'.')
        && position + 1 < end
        && code_points[position + 1].decimal_value().is_some()
    {
        position += 1;
        consume_decimal_digits(code_points, &mut position, end);
        true
    } else {
        false
    };
    if !has_mantissa {
        return None;
    }

    if position < end
        && (code_points[position].is_ascii(b'e') || code_points[position].is_ascii(b'E'))
    {
        position += 1;
        if position < end
            && (code_points[position].is_ascii(b'+') || code_points[position].is_ascii(b'-'))
        {
            position += 1;
        }
        if consume_decimal_digits(code_points, &mut position, end) == 0 {
            return None;
        }
    }

    (position == end).then(|| normalized_text(code_points, start, end))
}

/// 按 Python `_INT_PATTERN.fullmatch()` 解析并规范化文本。
///
/// Match with the published Python `_INT_PATTERN.fullmatch()` grammar and
/// normalize accepted Unicode decimal digits to ASCII.
pub fn parse_python_integer_code_points(code_points: &[NumberCodePoint]) -> Option<String> {
    let (start, end) = trimmed_bounds(code_points)?;
    let mut position = start;

    if position < end
        && (code_points[position].is_ascii(b'+') || code_points[position].is_ascii(b'-'))
    {
        position += 1;
    }
    if consume_decimal_digits(code_points, &mut position, end) == 0 || position != end {
        return None;
    }

    Some(normalized_text(code_points, start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code_points(text: &str) -> Vec<NumberCodePoint> {
        text.chars()
            .map(|character| {
                let decimal_value = character.to_digit(10).or_else(|| {
                    ('٠'..='٩')
                        .contains(&character)
                        .then(|| u32::from(character) - u32::from('٠'))
                });
                NumberCodePoint::new(character as u32, decimal_value, character.is_whitespace())
            })
            .collect()
    }

    #[test]
    fn float_grammar_preserves_unicode_digits_and_trimming() {
        assert_eq!(
            parse_python_float_code_points(&code_points(" ٣.٥e+٢ ")),
            Some("3.5e+2".to_owned())
        );
        assert_eq!(
            parse_python_float_code_points(&code_points("12.")),
            Some("12.".to_owned())
        );
        assert_eq!(
            parse_python_float_code_points(&code_points(".5E-3")),
            Some(".5E-3".to_owned())
        );
    }

    #[test]
    fn integer_grammar_is_strictly_anchored() {
        assert_eq!(
            parse_python_integer_code_points(&code_points(" +٣ ")),
            Some("+3".to_owned())
        );
        assert_eq!(parse_python_integer_code_points(&code_points("3.0")), None);
        assert_eq!(parse_python_integer_code_points(&code_points("1/2")), None);
        assert_eq!(parse_python_integer_code_points(&code_points("")), None);
    }

    #[test]
    fn float_grammar_rejects_incomplete_exponents_and_other_literals() {
        for text in ["", " ", ".", "+", "1e", "1e+", "1..2", "NaN", "inf", "1/2"] {
            assert_eq!(
                parse_python_float_code_points(&code_points(text)),
                None,
                "{text}"
            );
        }
    }
}
