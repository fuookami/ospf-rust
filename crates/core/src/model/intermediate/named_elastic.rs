//! 命名约束弹性项 / Named-constraint elastic terms.

/// 在既有约束行中添加弹性项的决策。
/// Decision for adding an elastic term to an existing constraint row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedElasticUpdate {
    constraint_name: String,
    coefficient_name: String,
}

impl NamedElasticUpdate {
    /// 约束名称 / Constraint name.
    pub fn constraint_name(&self) -> &str {
        &self.constraint_name
    }

    /// 弹性项名称 / Elastic-term name.
    pub fn coefficient_name(&self) -> &str {
        &self.coefficient_name
    }
}

/// 根据约束是否存在生成命名弹性项更新。
/// Build a named elastic-term update according to constraint presence.
pub fn plan_named_elastic(
    constraint_present: bool,
    constraint_name: &str,
) -> Option<NamedElasticUpdate> {
    constraint_present.then(|| NamedElasticUpdate {
        constraint_name: constraint_name.to_owned(),
        coefficient_name: format!("elastic_{constraint_name}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_constraint_has_no_update() {
        assert_eq!(plan_named_elastic(false, "capacity"), None);
    }

    #[test]
    fn existing_constraint_uses_python_compatible_name() {
        let update = plan_named_elastic(true, "capacity").unwrap();
        assert_eq!(update.constraint_name(), "capacity");
        assert_eq!(update.coefficient_name(), "elastic_capacity");
    }

    #[test]
    fn empty_constraint_name_keeps_exact_prefix_contract() {
        let update = plan_named_elastic(true, "").unwrap();
        assert_eq!(update.constraint_name(), "");
        assert_eq!(update.coefficient_name(), "elastic_");
    }
}
