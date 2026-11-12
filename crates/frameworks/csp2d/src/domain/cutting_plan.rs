//! CSP2D 切割方案注册表兼容合同 / CSP2D cutting-plan registry compatibility contract
//!
//! 本模块保存 Python 公共 `CuttingPlan` 的完整快照、方案顺序和按材料过滤结果。
//! Public Python objects remain identity handles; this registry owns the duplicate,
//! lookup, ordering, filtering, and removal decisions for the existing facade.

/// 切割项兼容快照 / Cutting-item compatibility snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct CuttingItemRecord2 {
    /// 形状身份 / Shape identity
    pub shape_key: String,
    /// 放置 X 坐标 / Placement X coordinate
    pub x: f64,
    /// 放置 Y 坐标 / Placement Y coordinate
    pub y: f64,
    /// 是否旋转 / Whether rotated
    pub rotated: bool,
}

/// 切割方案兼容快照 / Cutting-plan compatibility snapshot
#[derive(Debug, Clone, PartialEq)]
pub struct CuttingPlanRecord2 {
    /// 方案身份 / Plan identity
    pub plan_key: String,
    /// 材料身份 / Material identity
    pub material_key: String,
    /// 切割项，保持输入顺序 / Cutting items in input order
    pub items: Vec<CuttingItemRecord2>,
    /// 浪费率 / Waste ratio
    pub waste_ratio: f64,
}

/// 切割方案注册失败 / Cutting-plan registry failure
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CuttingPlanRegistryError2 {
    /// 方案身份重复 / Duplicate plan identity
    Duplicate(String),
    /// 方案身份不存在 / Missing plan identity
    NotFound(String),
}

impl CuttingPlanRegistryError2 {
    /// 稳定错误码 / Stable error code
    pub fn code(&self) -> &'static str {
        match self {
            Self::Duplicate(_) => "ALREADY_EXIST",
            Self::NotFound(_) => "NOT_FOUND",
        }
    }

    /// 双语错误消息 / Bilingual error message
    pub fn message(&self) -> String {
        match self {
            Self::Duplicate(plan_key) => {
                format!("方案已存在: {plan_key} / Plan already exists: {plan_key}")
            }
            Self::NotFound(plan_key) => {
                format!("方案未找到: {plan_key} / Plan not found: {plan_key}")
            }
        }
    }
}

/// 切割方案注册表 / Cutting-plan registry
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CuttingPlanRegistry2 {
    plans: Vec<CuttingPlanRecord2>,
}

impl CuttingPlanRegistry2 {
    /// 创建空注册表 / Create an empty registry
    pub fn new() -> Self {
        Self::default()
    }

    /// 按插入顺序注册方案 / Register a plan in insertion order
    pub fn register(&mut self, plan: CuttingPlanRecord2) -> Result<(), CuttingPlanRegistryError2> {
        if self.contains(&plan.plan_key) {
            return Err(CuttingPlanRegistryError2::Duplicate(plan.plan_key));
        }
        self.plans.push(plan);
        Ok(())
    }

    /// 按身份注销方案 / Unregister a plan by identity
    pub fn unregister(&mut self, plan_key: &str) -> Result<(), CuttingPlanRegistryError2> {
        let Some(index) = self.plans.iter().position(|plan| plan.plan_key == plan_key) else {
            return Err(CuttingPlanRegistryError2::NotFound(plan_key.to_owned()));
        };
        self.plans.remove(index);
        Ok(())
    }

    /// 按身份查询方案 / Look up a plan by identity
    pub fn get(&self, plan_key: &str) -> Option<&CuttingPlanRecord2> {
        self.plans.iter().find(|plan| plan.plan_key == plan_key)
    }

    /// 全部方案 / All plans
    pub fn plans(&self) -> &[CuttingPlanRecord2] {
        &self.plans
    }

    /// 插入顺序的方案身份 / Plan identities in insertion order
    pub fn plan_keys(&self) -> Vec<String> {
        self.plans
            .iter()
            .map(|plan| plan.plan_key.clone())
            .collect()
    }

    /// 指定材料的方案身份，保持插入顺序 / Plan identities for a material in insertion order
    pub fn plan_keys_for_material(&self, material_key: &str) -> Vec<String> {
        self.plans
            .iter()
            .filter(|plan| plan.material_key == material_key)
            .map(|plan| plan.plan_key.clone())
            .collect()
    }

    /// 是否包含方案身份 / Whether a plan identity is present
    pub fn contains(&self, plan_key: &str) -> bool {
        self.plans.iter().any(|plan| plan.plan_key == plan_key)
    }

    /// 方案数量 / Plan count
    pub fn len(&self) -> usize {
        self.plans.len()
    }

    /// 注册表是否为空 / Whether the registry is empty
    pub fn is_empty(&self) -> bool {
        self.plans.is_empty()
    }

    /// 清空注册表 / Clear the registry
    pub fn clear(&mut self) {
        self.plans.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(shape_key: &str, x: f64, y: f64, rotated: bool) -> CuttingItemRecord2 {
        CuttingItemRecord2 {
            shape_key: shape_key.into(),
            x,
            y,
            rotated,
        }
    }

    fn plan(plan_key: &str, material_key: &str) -> CuttingPlanRecord2 {
        CuttingPlanRecord2 {
            plan_key: plan_key.into(),
            material_key: material_key.into(),
            items: vec![item("shape-1", 1.0, 2.0, false)],
            waste_ratio: 0.25,
        }
    }

    #[test]
    fn registry_preserves_insertion_and_material_filter_order() {
        let mut registry = CuttingPlanRegistry2::new();
        registry.register(plan("plan-2", "sheet-1")).unwrap();
        registry.register(plan("plan-1", "sheet-2")).unwrap();
        registry.register(plan("plan-3", "sheet-1")).unwrap();

        assert_eq!(registry.plan_keys(), ["plan-2", "plan-1", "plan-3"]);
        assert_eq!(
            registry.plan_keys_for_material("sheet-1"),
            ["plan-2", "plan-3"]
        );
        assert_eq!(
            registry.plan_keys_for_material("missing"),
            Vec::<String>::new()
        );
        assert_eq!(registry.len(), 3);
        assert!(!registry.is_empty());
    }

    #[test]
    fn duplicate_registration_is_rejected_without_mutation() {
        let mut registry = CuttingPlanRegistry2::new();
        let original = plan("plan-1", "sheet-1");
        registry.register(original.clone()).unwrap();
        let before = registry.clone();

        let error = registry
            .register(CuttingPlanRecord2 {
                material_key: "sheet-2".into(),
                waste_ratio: 0.75,
                ..plan("plan-1", "sheet-2")
            })
            .unwrap_err();
        assert_eq!(error.code(), "ALREADY_EXIST");
        assert_eq!(
            error.message(),
            "方案已存在: plan-1 / Plan already exists: plan-1"
        );
        assert_eq!(registry, before);
        assert_eq!(registry.get("plan-1"), Some(&original));
    }

    #[test]
    fn unregister_preserves_order_and_missing_failure_does_not_mutate() {
        let mut registry = CuttingPlanRegistry2::new();
        registry.register(plan("plan-1", "sheet-1")).unwrap();
        registry.register(plan("plan-2", "sheet-1")).unwrap();
        registry.register(plan("plan-3", "sheet-1")).unwrap();

        registry.unregister("plan-2").unwrap();
        assert_eq!(registry.plan_keys(), ["plan-1", "plan-3"]);

        let before = registry.clone();
        let error = registry.unregister("missing").unwrap_err();
        assert_eq!(error.code(), "NOT_FOUND");
        assert_eq!(
            error.message(),
            "方案未找到: missing / Plan not found: missing"
        );
        assert_eq!(registry, before);
    }

    #[test]
    fn registry_retains_full_plan_snapshot_and_can_be_reused_after_clear() {
        let mut registry = CuttingPlanRegistry2::new();
        let original = CuttingPlanRecord2 {
            plan_key: String::new(),
            material_key: "sheet-1".into(),
            items: vec![
                item("shape-2", 30.0, -0.0, true),
                item("shape-1", -4.5, 8.25, false),
            ],
            waste_ratio: -0.5,
        };
        registry.register(original.clone()).unwrap();

        let stored = registry.get("").unwrap();
        assert_eq!(stored.material_key, "sheet-1");
        assert_eq!(stored.items, original.items);
        assert_eq!(stored.waste_ratio, -0.5);
        assert!(registry.contains(""));

        registry.clear();
        assert!(registry.is_empty());
        assert!(!registry.contains(""));

        registry.register(plan("", "sheet-2")).unwrap();
        assert_eq!(registry.get("").unwrap().material_key, "sheet-2");
    }
}
