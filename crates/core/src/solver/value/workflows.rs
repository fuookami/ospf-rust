//! 求解值工作流 / Solve-value workflows.
//!
//! 上游控制变量顺序、缺失值分支和问题枚举；宿主仅提供键查找、非有限值谓词
//! 与对象协议。消息文本也由上游统一生成。
//! Upstream owns variable order, missing-value branches, and issue enumeration; the
//! host supplies only key lookup, non-finite predicates, and object protocols. Message
//! text is also generated here.

/// 求解值问题类别 / Solve-value issue kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveValueIssueKind {
    /// NaN / NaN.
    Nan,
    /// 正负无穷 / Positive or negative infinity.
    Inf,
}

/// 单个求解值问题 / One solve-value issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolveValueIssue<K> {
    /// 变量键 / Variable key.
    pub key: K,
    /// 按检测顺序排列的问题类别 / Issue kinds in detection order.
    pub kinds: Vec<SolveValueIssueKind>,
}

/// 求解值验证快照 / Solve-value validation snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolveValueValidationReport<K> {
    /// 问题列表 / Issue list.
    pub issues: Vec<SolveValueIssue<K>>,
}

impl<K> SolveValueValidationReport<K> {
    /// 是否没有发现问题 / Whether no issue was found.
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }
}

/// 按声明顺序构建求解值 / Build solve values in declared order.
///
/// `lookup` 返回缺失标记，`default` 只在缺失时调用；这保留了 Python `dict.get`
/// 的缺省分支顺序而不会在 Rust 中执行宿主哈希或相等协议。
/// `lookup` returns a presence marker and `default` runs only for missing values;
/// this preserves the Python `dict.get` fallback order without moving host hash or
/// equality protocols into Rust.
pub fn build_solve_values<K, V, E, I, L, D>(
    variable_names: I,
    mut lookup: L,
    mut default: D,
) -> Result<Vec<(K, V)>, E>
where
    I: IntoIterator<Item = K>,
    L: FnMut(&K) -> Result<Option<V>, E>,
    D: FnMut() -> Result<V, E>,
{
    variable_names
        .into_iter()
        .map(|name| {
            let value = match lookup(&name)? {
                Some(value) => value,
                None => default()?,
            };
            Ok((name, value))
        })
        .collect()
}

/// 按输入顺序验证 NaN/Inf 并记录问题 / Validate NaN/Inf in input order and record issues.
///
/// 每个值先检查 NaN，再检查 Inf；即使已记录 NaN 也会继续检查 Inf，这与原
/// Python 控制流及自定义数值对象的协议观测顺序一致。
/// Each value checks NaN first and Inf second. Inf is still checked after recording
/// NaN, matching the legacy Python control flow and protocol observation order.
pub fn validate_solve_values<K, V, E, I, N, F>(
    values: I,
    allow_nan: bool,
    allow_inf: bool,
    mut is_nan: N,
    mut is_inf: F,
) -> Result<SolveValueValidationReport<K>, E>
where
    I: IntoIterator<Item = (K, V)>,
    N: FnMut(&V) -> Result<bool, E>,
    F: FnMut(&V) -> Result<bool, E>,
{
    let mut issues = Vec::new();
    for (key, value) in values {
        let mut kinds = Vec::new();
        if !allow_nan && is_nan(&value)? {
            kinds.push(SolveValueIssueKind::Nan);
        }
        if !allow_inf && is_inf(&value)? {
            kinds.push(SolveValueIssueKind::Inf);
        }
        if !kinds.is_empty() {
            issues.push(SolveValueIssue { key, kinds });
        }
    }
    Ok(SolveValueValidationReport { issues })
}

/// 生成既有求解值问题消息 / Generate the legacy solve-value issue message.
pub fn solve_value_issue_message(name: &str, kind: SolveValueIssueKind) -> String {
    let label = match kind {
        SolveValueIssueKind::Nan => "NaN",
        SolveValueIssueKind::Inf => "Inf",
    };
    format!("Variable '{name}' is {label}.")
}

#[cfg(test)]
mod tests {
    use super::{
        SolveValueIssueKind, build_solve_values, solve_value_issue_message, validate_solve_values,
    };
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[test]
    fn build_uses_declared_order_and_only_calls_default_when_missing() {
        let source = HashMap::from([("x".to_owned(), 5.0)]);
        let mut defaults = 0;
        let values = build_solve_values(
            ["y".to_owned(), "x".to_owned()],
            |name| Ok::<_, ()>(source.get(name).copied()),
            || {
                defaults += 1;
                Ok::<_, ()>(-1.0)
            },
        )
        .expect("build values");
        assert_eq!(values, vec![("y".to_owned(), -1.0), ("x".to_owned(), 5.0)]);
        assert_eq!(defaults, 1);
    }

    #[test]
    fn validation_preserves_issue_order_and_protocol_calls() {
        let calls = RefCell::new(Vec::new());
        let report = validate_solve_values(
            [("x".to_owned(), f64::NAN), ("y".to_owned(), f64::INFINITY)],
            false,
            false,
            |_value| {
                calls.borrow_mut().push("nan");
                Ok::<_, ()>(true)
            },
            |_value| {
                calls.borrow_mut().push("inf");
                Ok::<_, ()>(false)
            },
        )
        .expect("validate values");
        assert_eq!(calls.into_inner(), vec!["nan", "inf", "nan", "inf"]);
        assert!(!report.is_valid());
        assert_eq!(
            report
                .issues
                .into_iter()
                .map(|issue| (issue.key, issue.kinds))
                .collect::<Vec<_>>(),
            vec![
                ("x".to_owned(), vec![SolveValueIssueKind::Nan]),
                ("y".to_owned(), vec![SolveValueIssueKind::Nan])
            ]
        );
    }

    #[test]
    fn issue_messages_match_the_public_python_text() {
        assert_eq!(
            solve_value_issue_message("capacity", SolveValueIssueKind::Nan),
            "Variable 'capacity' is NaN."
        );
        assert_eq!(
            solve_value_issue_message("flow", SolveValueIssueKind::Inf),
            "Variable 'flow' is Inf."
        );
    }
}
