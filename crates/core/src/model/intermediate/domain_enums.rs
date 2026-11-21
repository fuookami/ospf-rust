//! 中间模型稳定枚举值 / Stable intermediate-model enumeration values.

const BATCH_DISPATCH_POLICY: &[(&str, i64)] = &[("ALL", 0), ("CHUNKED", 1), ("STREAMING", 2)];
const INTERMEDIATE_MODEL_DUMPING_STATUS: &[(&str, i64)] = &[
    ("SUCCESS", 0),
    ("FAILED", 1),
    ("PARTIAL", 2),
    ("CANCELLED", 3),
];
const MECHANISM_MODEL_DUMPING_STATUS: &[(&str, i64)] =
    &[("SUCCESS", 0), ("FAILED", 1), ("SKIPPED", 2)];
const MEMORY_CLEANUP_POLICY: &[(&str, i64)] = &[("NONE", 0), ("AFTER_DUMP", 1), ("AGGRESSIVE", 2)];

/// 返回稳定的枚举成员表 / Return the stable member table.
pub fn enum_members(kind: &str) -> Option<&'static [(&'static str, i64)]> {
    match kind {
        "batch_dispatch_policy" => Some(BATCH_DISPATCH_POLICY),
        "intermediate_model_dumping_status" => Some(INTERMEDIATE_MODEL_DUMPING_STATUS),
        "mechanism_model_dumping_status" => Some(MECHANISM_MODEL_DUMPING_STATUS),
        "memory_cleanup_policy" => Some(MEMORY_CLEANUP_POLICY),
        _ => None,
    }
}

/// 查询稳定枚举值 / Look up a stable enumeration value.
pub fn enum_member_value(kind: &str, member: &str) -> Option<i64> {
    enum_members(kind)?
        .iter()
        .find_map(|(name, value)| (*name == member).then_some(*value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_dispatch_policy_values_are_stable() {
        assert_eq!(
            enum_members("batch_dispatch_policy"),
            Some(&[("ALL", 0), ("CHUNKED", 1), ("STREAMING", 2)][..])
        );
    }

    #[test]
    fn dumping_and_cleanup_values_are_stable() {
        assert_eq!(
            enum_members("intermediate_model_dumping_status"),
            Some(
                &[
                    ("SUCCESS", 0),
                    ("FAILED", 1),
                    ("PARTIAL", 2),
                    ("CANCELLED", 3)
                ][..]
            )
        );
        assert_eq!(
            enum_members("mechanism_model_dumping_status"),
            Some(&[("SUCCESS", 0), ("FAILED", 1), ("SKIPPED", 2)][..])
        );
        assert_eq!(
            enum_members("memory_cleanup_policy"),
            Some(&[("NONE", 0), ("AFTER_DUMP", 1), ("AGGRESSIVE", 2)][..])
        );
    }

    #[test]
    fn member_lookup_preserves_unknown_as_none() {
        assert_eq!(
            enum_member_value("batch_dispatch_policy", "STREAMING"),
            Some(2)
        );
        assert_eq!(enum_member_value("batch_dispatch_policy", "UNKNOWN"), None);
        assert_eq!(enum_member_value("unknown", "ALL"), None);
    }
}
