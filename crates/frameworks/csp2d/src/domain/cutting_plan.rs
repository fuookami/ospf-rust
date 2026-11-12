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

impl CuttingItemRecord2 {
    /// 创建切割项快照 / Create a cutting-item snapshot
    pub fn new(shape_key: String, x: f64, y: f64, rotated: bool) -> Self {
        Self {
            shape_key,
            x,
            y,
            rotated,
        }
    }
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

/// 切割方案指标快照 / Cutting-plan metrics snapshot
///
/// 指标入口无需复制完整切割项列表；它们只保存计算所必需的方案字段。
/// Metric operations need not copy the complete item list; they retain only
/// the plan fields required by the existing calculations.
#[derive(Debug, Clone, PartialEq)]
pub struct CuttingPlanMetrics2 {
    /// 材料身份 / Material identity
    pub material_key: String,
    /// 切割项数量 / Cutting-item count
    pub item_count: usize,
    /// 浪费率 / Waste ratio
    pub waste_ratio: f64,
}

impl CuttingPlanRecord2 {
    /// 创建切割方案快照 / Create a cutting-plan snapshot
    pub fn new(
        plan_key: String,
        material_key: String,
        items: Vec<CuttingItemRecord2>,
        waste_ratio: f64,
    ) -> Self {
        Self {
            plan_key,
            material_key,
            items,
            waste_ratio,
        }
    }

    /// 提取低复制成本指标 / Extract low-copy-cost metrics
    pub fn metrics(&self) -> CuttingPlanMetrics2 {
        CuttingPlanMetrics2::new(
            self.material_key.clone(),
            self.items.len(),
            self.waste_ratio,
        )
    }

    /// 切割项数量 / Cutting-item count
    pub fn item_count(&self) -> usize {
        self.metrics().item_count()
    }

    /// 切割项总面积占位值 / Total-item-area placeholder value
    pub fn total_item_area(&self) -> f64 {
        self.metrics().total_item_area()
    }

    /// 已使用面积占比 / Used-area ratio
    pub fn used_area(&self) -> f64 {
        self.metrics().used_area()
    }

    /// 是否对指定材料有效 / Whether the plan is valid for a material
    pub fn is_valid_for(&self, material_key: &str) -> bool {
        self.metrics().is_valid_for(material_key)
    }

    /// 返回追加切割项后的新方案 / Return a new plan with one appended item
    pub fn add_item(&self, item: CuttingItemRecord2) -> Self {
        let mut result = self.clone();
        result.items.push(item);
        result
    }

    /// 计算浪费面积 / Calculate waste area
    pub fn waste_area(&self, material_area: f64) -> f64 {
        self.metrics().waste_area(material_area)
    }
}

impl CuttingPlanMetrics2 {
    /// 创建指标快照 / Create a metrics snapshot
    pub fn new(material_key: String, item_count: usize, waste_ratio: f64) -> Self {
        Self {
            material_key,
            item_count,
            waste_ratio,
        }
    }

    /// 切割项数量 / Cutting-item count
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// 保留公共 API 的历史占位语义：返回项数转换的浮点值 /
    /// Preserve the public placeholder semantics by returning the item count.
    pub fn total_item_area(&self) -> f64 {
        self.item_count as f64
    }

    /// 已使用面积占比 / Used-area ratio
    pub fn used_area(&self) -> f64 {
        1.0 - self.waste_ratio
    }

    /// 是否对指定材料有效 / Whether the plan is valid for a material
    pub fn is_valid_for(&self, material_key: &str) -> bool {
        if self.waste_ratio < 0.0 || self.waste_ratio > 1.0 {
            return false;
        }
        if self.material_key != material_key {
            return false;
        }
        if self.item_count == 0 {
            return self.waste_ratio == 1.0;
        }
        0.0 <= self.waste_ratio && self.waste_ratio <= 1.0
    }

    /// 计算浪费面积 / Calculate waste area
    pub fn waste_area(&self, material_area: f64) -> f64 {
        material_area * self.waste_ratio
    }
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

    #[test]
    fn plan_metrics_preserve_placeholder_and_validity_boundaries() {
        let empty = CuttingPlanRecord2::new("empty".into(), "sheet-1".into(), Vec::new(), 1.0);
        assert_eq!(empty.item_count(), 0);
        assert_eq!(empty.total_item_area(), 0.0);
        assert_eq!(empty.used_area(), 0.0);
        assert!(empty.is_valid_for("sheet-1"));
        assert!(!empty.is_valid_for("sheet-2"));

        let populated = CuttingPlanRecord2::new(
            "populated".into(),
            "sheet-1".into(),
            vec![
                item("shape-1", 0.0, 0.0, false),
                item("shape-2", 10.0, 0.0, true),
            ],
            -0.0,
        );
        assert_eq!(populated.item_count(), 2);
        assert_eq!(populated.total_item_area(), 2.0);
        assert_eq!(populated.used_area(), 1.0);
        assert!(populated.is_valid_for("sheet-1"));
        assert!(!populated.is_valid_for("sheet-2"));

        for waste_ratio in [-0.1, 1.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let invalid = CuttingPlanRecord2::new(
                "invalid".into(),
                "sheet-1".into(),
                vec![item("shape-1", 0.0, 0.0, false)],
                waste_ratio,
            );
            assert!(!invalid.is_valid_for("sheet-1"), "{waste_ratio}");
        }

        let invalid_empty = CuttingPlanRecord2::new(
            "empty-invalid".into(),
            "sheet-1".into(),
            Vec::new(),
            f64::NAN,
        );
        assert!(!invalid_empty.is_valid_for("sheet-1"));
    }

    #[test]
    fn add_item_returns_a_new_ordered_snapshot_and_waste_area_keeps_ieee_math() {
        let original = plan("plan-1", "sheet-1");
        let added_item = item("shape-added", 12.5, -4.0, true);
        let extended = original.add_item(added_item.clone());

        assert_eq!(original.items.len(), 1);
        assert_eq!(extended.items.len(), 2);
        assert_eq!(extended.items[0], original.items[0]);
        assert_eq!(extended.items[1], added_item);
        assert_eq!(extended.plan_key, original.plan_key);
        assert_eq!(extended.material_key, original.material_key);
        assert_eq!(extended.waste_ratio, original.waste_ratio);

        assert_eq!(extended.waste_area(100.0), 25.0);
        let nan_area = extended.waste_area(f64::NAN);
        assert!(nan_area.is_nan());
        assert_eq!(extended.waste_area(f64::INFINITY), f64::INFINITY);
    }
}
