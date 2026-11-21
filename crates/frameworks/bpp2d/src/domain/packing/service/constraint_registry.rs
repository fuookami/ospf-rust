//! BPP2D 约束注册表 / BPP2D constraint registry
//!
//! 注册表保存约束身份、类型筛选信息和插入顺序；Python 只保留公开对象身份和用户回调。
//! The registry owns constraint identities, built-in applicability metadata and insertion
//! order; Python retains only public object identity handles and user callbacks.

use std::collections::BTreeSet;

/// 可注册约束的业务记录 / Registrable constraint business record
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstraintRecord {
    /// 几何约束 / Geometric constraint
    Geometric {
        /// 约束身份 / Constraint identity
        constraint_key: String,
        /// 适用物品身份；空集合表示全部物品 / Applicable item identities; empty means all
        item_keys: Vec<String>,
    },
    /// 重量约束 / Weight constraint
    Weight {
        /// 约束身份 / Constraint identity
        constraint_key: String,
        /// 适用物品身份；空集合表示全部物品 / Applicable item identities; empty means all
        item_keys: Vec<String>,
    },
    /// 外部定义的约束；适用性由 Python 回调回答 / Externally defined constraint; Python callback answers applicability
    Custom {
        /// 约束身份 / Constraint identity
        constraint_key: String,
    },
}

impl ConstraintRecord {
    /// 约束身份 / Constraint identity
    pub fn constraint_key(&self) -> &str {
        match self {
            Self::Geometric { constraint_key, .. }
            | Self::Weight { constraint_key, .. }
            | Self::Custom { constraint_key } => constraint_key,
        }
    }

    /// 内置约束的适用性；外部约束返回空值 / Built-in applicability; external constraints return none
    pub fn builtin_applies_to(&self, item_key: &str) -> Option<bool> {
        match self {
            Self::Geometric { item_keys, .. } | Self::Weight { item_keys, .. } => {
                Some(item_keys.is_empty() || item_keys.iter().any(|key| key == item_key))
            }
            Self::Custom { .. } => None,
        }
    }

    /// 是否为外部约束 / Whether this is an external constraint
    pub fn is_custom(&self) -> bool {
        matches!(self, Self::Custom { .. })
    }
}

/// 约束注册失败 / Constraint registration failure
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstraintRegistryError {
    /// 约束身份重复 / Duplicate constraint identity
    DuplicateConstraint(String),
    /// 约束不存在 / Constraint not found
    ConstraintNotFound(String),
}

impl ConstraintRegistryError {
    /// 既有稳定错误码 / Existing stable error code
    ///
    /// 历史实现把重复注册也映射为 `constraint_not_found`；该行为在此冻结。
    /// The historical implementation also mapped duplicate registration to
    /// `constraint_not_found`; that observable behavior is frozen here.
    pub fn code(&self) -> &'static str {
        "constraint_not_found"
    }

    /// 双语错误消息 / Bilingual error message
    pub fn message(&self) -> String {
        match self {
            Self::DuplicateConstraint(constraint_key) => format!(
                "约束键已存在: {constraint_key} / Constraint key already exists: {constraint_key}"
            ),
            Self::ConstraintNotFound(constraint_key) => {
                format!("约束未找到: {constraint_key} / Constraint not found: {constraint_key}")
            }
        }
    }
}

/// 约束注册表 / Constraint registry
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConstraintRegistry {
    constraints: Vec<ConstraintRecord>,
}

impl ConstraintRegistry {
    /// 创建空注册表 / Create an empty registry
    pub fn new() -> Self {
        Self::default()
    }

    /// 按插入顺序注册约束 / Register a constraint in insertion order
    pub fn register(
        &mut self,
        constraint: ConstraintRecord,
    ) -> Result<(), ConstraintRegistryError> {
        let constraint_key = constraint.constraint_key().to_owned();
        if self.contains(&constraint_key) {
            return Err(ConstraintRegistryError::DuplicateConstraint(constraint_key));
        }
        self.constraints.push(constraint);
        Ok(())
    }

    /// 按身份注销约束 / Unregister a constraint by identity
    pub fn unregister(&mut self, constraint_key: &str) -> Result<(), ConstraintRegistryError> {
        let Some(index) = self
            .constraints
            .iter()
            .position(|constraint| constraint.constraint_key() == constraint_key)
        else {
            return Err(ConstraintRegistryError::ConstraintNotFound(
                constraint_key.to_owned(),
            ));
        };
        self.constraints.remove(index);
        Ok(())
    }

    /// 按身份查询约束 / Look up a constraint by identity
    pub fn get(&self, constraint_key: &str) -> Option<&ConstraintRecord> {
        self.constraints
            .iter()
            .find(|constraint| constraint.constraint_key() == constraint_key)
    }

    /// 全部约束记录 / All constraint records
    pub fn constraints(&self) -> &[ConstraintRecord] {
        &self.constraints
    }

    /// 插入顺序的约束身份 / Constraint identities in insertion order
    pub fn constraint_keys(&self) -> Vec<String> {
        self.constraints
            .iter()
            .map(|constraint| constraint.constraint_key().to_owned())
            .collect()
    }

    /// 插入顺序的外部约束身份 / External constraint identities in insertion order
    pub fn custom_keys(&self) -> Vec<String> {
        self.constraints
            .iter()
            .filter(|constraint| constraint.is_custom())
            .map(|constraint| constraint.constraint_key().to_owned())
            .collect()
    }

    /// 合并 Rust 内置筛选与 Python 回调结果并保持插入顺序 /
    /// Merge Rust built-in filtering with Python callback results in insertion order
    pub fn applicable_keys(
        &self,
        item_key: &str,
        custom_applicable_keys: &BTreeSet<String>,
    ) -> Vec<String> {
        self.constraints
            .iter()
            .filter(|constraint| {
                constraint
                    .builtin_applies_to(item_key)
                    .unwrap_or_else(|| custom_applicable_keys.contains(constraint.constraint_key()))
            })
            .map(|constraint| constraint.constraint_key().to_owned())
            .collect()
    }

    /// 是否包含约束身份 / Whether a constraint identity is present
    pub fn contains(&self, constraint_key: &str) -> bool {
        self.constraints
            .iter()
            .any(|constraint| constraint.constraint_key() == constraint_key)
    }

    /// 约束数量 / Constraint count
    pub fn len(&self) -> usize {
        self.constraints.len()
    }

    /// 注册表是否为空 / Whether the registry is empty
    pub fn is_empty(&self) -> bool {
        self.constraints.is_empty()
    }

    /// 清空注册表 / Clear the registry
    pub fn clear(&mut self) {
        self.constraints.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometric(constraint_key: &str, item_keys: &[&str]) -> ConstraintRecord {
        ConstraintRecord::Geometric {
            constraint_key: constraint_key.into(),
            item_keys: item_keys.iter().map(|key| (*key).into()).collect(),
        }
    }

    fn custom(constraint_key: &str) -> ConstraintRecord {
        ConstraintRecord::Custom {
            constraint_key: constraint_key.into(),
        }
    }

    #[test]
    fn registry_preserves_insertion_order_and_merges_applicability() {
        let mut registry = ConstraintRegistry::new();
        registry.register(geometric("geo", &["r1"])).unwrap();
        registry
            .register(ConstraintRecord::Weight {
                constraint_key: "weight".into(),
                item_keys: vec![],
            })
            .unwrap();
        registry.register(custom("custom")).unwrap();

        assert_eq!(registry.constraint_keys(), ["geo", "weight", "custom"]);
        assert_eq!(registry.custom_keys(), ["custom"]);
        assert_eq!(
            registry.applicable_keys("r1", &BTreeSet::from(["custom".into()])),
            ["geo", "weight", "custom"]
        );
        assert_eq!(registry.applicable_keys("r2", &BTreeSet::new()), ["weight"]);
    }

    #[test]
    fn registry_preserves_historical_duplicate_error_code_and_messages() {
        let mut registry = ConstraintRegistry::new();
        registry.register(geometric("same", &[])).unwrap();
        let duplicate = registry.register(custom("same")).unwrap_err();
        assert_eq!(duplicate.code(), "constraint_not_found");
        assert_eq!(
            duplicate.message(),
            "约束键已存在: same / Constraint key already exists: same"
        );

        let missing = registry.unregister("missing").unwrap_err();
        assert_eq!(missing.code(), "constraint_not_found");
        assert_eq!(
            missing.message(),
            "约束未找到: missing / Constraint not found: missing"
        );
    }

    #[test]
    fn registry_unregister_re_register_and_clear_follow_insertion_order() {
        let mut registry = ConstraintRegistry::new();
        registry.register(geometric("geo", &[])).unwrap();
        registry.register(custom("custom")).unwrap();
        assert_eq!(registry.len(), 2);
        assert!(registry.contains("geo"));

        registry.unregister("geo").unwrap();
        registry.register(geometric("geo", &[])).unwrap();
        assert_eq!(registry.constraint_keys(), ["custom", "geo"]);

        registry.clear();
        assert!(registry.is_empty());
        assert!(registry.get("custom").is_none());
    }
}
