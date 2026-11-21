//! 中间模型文本格式规则 / Intermediate-model text-format rules.

/// 系数文本格式模式 / Coefficient text-format mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoefficientFormat {
    /// 使用整数十进制文本 / Use integer decimal text.
    Integer,
    /// 使用六位有效数字 / Use six significant digits.
    SixSignificantDigits,
}

/// 根据 Python 合同的整数相等判断选择系数格式。
/// Select the coefficient format from the Python-contract integer-equality decision.
pub fn coefficient_format(value_equals_integer: bool) -> CoefficientFormat {
    if value_equals_integer {
        CoefficientFormat::Integer
    } else {
        CoefficientFormat::SixSignificantDigits
    }
}

/// 将 `==` 映射为 LP/MPS 等号，其余符号保持不变。
/// Map `==` to the LP/MPS equality token and preserve every other sign.
pub fn format_constraint_sign(sign: &str) -> &str {
    match sign {
        "==" => "=",
        _ => sign,
    }
}

/// 构建现有 Python 合同的 LP 文本。
/// Build LP text for the existing Python contract.
pub fn build_lp(
    name: &str,
    constraints: impl IntoIterator<Item = (String, Vec<(String, String)>)>,
) -> String {
    let mut lines = vec![
        format!("\\* {name} *\\"),
        String::new(),
        "Subject To".to_string(),
    ];
    for (constraint_name, terms) in constraints {
        let coefficients = terms
            .into_iter()
            .map(|(coefficient, variable)| format!("{coefficient} {variable}"))
            .collect::<Vec<_>>()
            .join(" + ");
        lines.push(format!("  {constraint_name}: {coefficients}"));
    }
    lines.push("End".to_string());
    lines.join("\n")
}

/// 构建现有 Python 合同的 QP 文本。
/// Build QP text for the existing Python contract.
pub fn build_qp(
    name: &str,
    linear_constraints: impl IntoIterator<Item = (String, Vec<(String, String)>)>,
) -> String {
    build_lp(name, linear_constraints)
}

/// 构建现有 Python 合同的 MPS 文本。
/// Build MPS text for the existing Python contract.
pub fn build_mps(name: &str) -> String {
    format!("NAME          {name}\nROWS\nCOLUMNS\nRHS\nENDATA")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coefficient_format_uses_integer_only_on_equality() {
        assert_eq!(coefficient_format(true), CoefficientFormat::Integer);
        assert_eq!(
            coefficient_format(false),
            CoefficientFormat::SixSignificantDigits
        );
    }

    #[test]
    fn sign_format_matches_python_contract() {
        assert_eq!(format_constraint_sign("<="), "<=");
        assert_eq!(format_constraint_sign(">="), ">=");
        assert_eq!(format_constraint_sign("=="), "=");
        assert_eq!(format_constraint_sign("!="), "!=");
        assert_eq!(format_constraint_sign(""), "");
    }

    #[test]
    fn lp_preserves_constraint_and_term_order() {
        let text = build_lp(
            "model",
            [
                (
                    "capacity".to_string(),
                    vec![
                        ("2".to_string(), "x".to_string()),
                        ("-1".to_string(), "y".to_string()),
                    ],
                ),
                ("empty".to_string(), Vec::new()),
            ],
        );
        assert_eq!(
            text,
            "\\* model *\\\n\nSubject To\n  capacity: 2 x + -1 y\n  empty: \nEnd"
        );
    }

    #[test]
    fn qp_uses_linear_constraint_layout() {
        assert_eq!(
            build_qp(
                "qp",
                [(
                    "balance".to_string(),
                    vec![("1".to_string(), "x".to_string())],
                )],
            ),
            "\\* qp *\\\n\nSubject To\n  balance: 1 x\nEnd"
        );
    }

    #[test]
    fn mps_keeps_python_spacing_and_sections() {
        assert_eq!(
            build_mps("mps"),
            "NAME          mps\nROWS\nCOLUMNS\nRHS\nENDATA"
        );
    }
}
