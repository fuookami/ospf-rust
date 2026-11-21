//! 二维装箱约束检查 / Two-dimensional packing constraint checking
//!
//! 为现有裸 `f64` 门面提供业务约束快照和批量检查。几何、重量、全量检查及方案
//! 判定均由本模块执行；调用方只负责转换输入与映射结果。
//! Provides business-constraint snapshots and batch checks for the existing bare-`f64`
//! facade. Geometry, weight, complete checks and solution decisions are executed here;
//! callers only convert inputs and map results.

use std::collections::BTreeMap;

use super::GeometricPlacement;

/// 几何约束 / Geometric constraint
#[derive(Debug, Clone, PartialEq)]
pub struct GeometricConstraint {
    /// 约束身份 / Constraint identity
    pub constraint_key: String,
    /// 适用物品身份；空集合表示全部物品 / Applicable item identities; empty means all
    pub item_keys: Vec<String>,
    /// 最小 x 坐标 / Minimum x coordinate
    pub min_x: f64,
    /// 最大 x 坐标 / Maximum x coordinate
    pub max_x: f64,
    /// 最小 y 坐标 / Minimum y coordinate
    pub min_y: f64,
    /// 最大 y 坐标 / Maximum y coordinate
    pub max_y: f64,
    /// 是否禁止重叠 / Whether overlap is forbidden
    ///
    /// 既有检查器尚未使用该字段；保留它是为了冻结公开模型形状。
    /// The existing checker does not consume this field yet; it is retained to freeze the
    /// public model shape.
    pub no_overlap: bool,
}

impl GeometricConstraint {
    /// 约束是否适用于物品 / Whether the constraint applies to an item
    pub fn applies_to(&self, item_key: &str) -> bool {
        self.item_keys.is_empty() || self.item_keys.iter().any(|key| key == item_key)
    }

    /// 检查放置是否满足几何范围 / Check whether a placement satisfies the geometric bounds
    pub fn check_placement(&self, x: f64, y: f64, width: f64, height: f64) -> bool {
        if x < self.min_x {
            return false;
        }
        if y < self.min_y {
            return false;
        }
        if x + width > self.max_x {
            return false;
        }
        !(y + height > self.max_y)
    }

    /// 允许宽度 / Allowed width
    pub fn allowed_width(&self) -> f64 {
        if self.max_x == f64::INFINITY {
            f64::INFINITY
        } else {
            self.max_x - self.min_x
        }
    }

    /// 允许高度 / Allowed height
    pub fn allowed_height(&self) -> f64 {
        if self.max_y == f64::INFINITY {
            f64::INFINITY
        } else {
            self.max_y - self.min_y
        }
    }
}

/// 重量约束 / Weight constraint
#[derive(Debug, Clone, PartialEq)]
pub struct WeightConstraint {
    /// 约束身份 / Constraint identity
    pub constraint_key: String,
    /// 适用物品身份；空集合表示全部物品 / Applicable item identities; empty means all
    pub item_keys: Vec<String>,
    /// 最大允许重量 / Maximum allowed weight
    pub max_weight: f64,
}

impl WeightConstraint {
    /// 约束是否适用于物品 / Whether the constraint applies to an item
    pub fn applies_to(&self, item_key: &str) -> bool {
        self.item_keys.is_empty() || self.item_keys.iter().any(|key| key == item_key)
    }

    /// 当前重量加新增重量是否满足限制 / Whether current plus additional weight satisfies the limit
    pub fn check_weight(&self, current_weight: f64, additional_weight: f64) -> bool {
        current_weight + additional_weight <= self.max_weight
    }

    /// 剩余重量容量 / Remaining weight capacity
    pub fn remaining_capacity(&self, current_weight: f64) -> f64 {
        (self.max_weight - current_weight).max(0.0)
    }
}

/// 可检查的约束 / Checkable constraint
#[derive(Debug, Clone, PartialEq)]
pub enum Constraint {
    /// 几何约束 / Geometric constraint
    Geometric(GeometricConstraint),
    /// 重量约束 / Weight constraint
    Weight(WeightConstraint),
    /// 既有未知类型，检查结果视为满足 / Existing unknown type, observed as satisfied
    Unknown,
}

/// 约束检查结果 / Constraint-check result
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintCheckResult {
    /// 是否满足 / Whether satisfied
    pub satisfied: bool,
    /// 结果消息 / Result message
    pub message: String,
}

impl ConstraintCheckResult {
    /// 满足约束的空消息结果 / Empty-message satisfied result
    pub fn satisfied() -> Self {
        Self {
            satisfied: true,
            message: String::new(),
        }
    }

    /// 不满足约束的结果 / Unsatisfied result
    pub fn unsatisfied(message: impl Into<String>) -> Self {
        Self {
            satisfied: false,
            message: message.into(),
        }
    }
}

/// 完整方案验证结果 / Complete-solution validation result
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionValidation {
    /// 是否全部满足 / Whether every constraint is satisfied
    pub valid: bool,
    /// 首个不满足项映射后的消息 / Message mapped from the first unsatisfied item
    pub message: String,
}

/// 裸 `f64` 约束检查器 / Bare-`f64` constraint checker
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConstraintChecker;

impl ConstraintChecker {
    /// 创建检查器 / Create a checker
    pub fn new() -> Self {
        Self
    }

    /// 检查单个约束 / Check one constraint
    pub fn check(
        &self,
        constraint: &Constraint,
        placed: &[GeometricPlacement],
        item_weights: &BTreeMap<String, f64>,
    ) -> ConstraintCheckResult {
        match constraint {
            Constraint::Geometric(constraint) => self.check_geometric(constraint, placed),
            Constraint::Weight(constraint) => self.check_weight(constraint, placed, item_weights),
            Constraint::Unknown => ConstraintCheckResult::satisfied(),
        }
    }

    /// 按输入顺序检查全部约束 / Check every constraint in input order
    pub fn check_all(
        &self,
        constraints: &[Constraint],
        placed: &[GeometricPlacement],
        item_weights: &BTreeMap<String, f64>,
    ) -> Vec<ConstraintCheckResult> {
        constraints
            .iter()
            .map(|constraint| self.check(constraint, placed, item_weights))
            .collect()
    }

    /// 验证完整方案并返回首个不满足项 / Validate a complete solution and return its first failure
    pub fn validate_solution(
        &self,
        constraints: &[Constraint],
        placed: &[GeometricPlacement],
        item_weights: &BTreeMap<String, f64>,
    ) -> SolutionValidation {
        for result in self.check_all(constraints, placed, item_weights) {
            if !result.satisfied {
                return SolutionValidation {
                    valid: false,
                    message: format!(
                        "方案验证失败: {} / Solution validation failed: {}",
                        result.message, result.message
                    ),
                };
            }
        }
        SolutionValidation {
            valid: true,
            message: String::new(),
        }
    }

    fn check_geometric(
        &self,
        constraint: &GeometricConstraint,
        placed: &[GeometricPlacement],
    ) -> ConstraintCheckResult {
        for item in placed {
            if !constraint.applies_to(&item.item_key) {
                continue;
            }
            if !constraint.check_placement(item.x, item.y, item.placed_width, item.placed_height) {
                return ConstraintCheckResult::unsatisfied(format!(
                    "物品 {} 放置 ({:?},{:?}) 违反几何约束 {} / Item {} at ({:?},{:?}) violates geometric constraint {}",
                    item.item_key,
                    item.x,
                    item.y,
                    constraint.constraint_key,
                    item.item_key,
                    item.x,
                    item.y,
                    constraint.constraint_key
                ));
            }
        }
        ConstraintCheckResult::satisfied()
    }

    fn check_weight(
        &self,
        constraint: &WeightConstraint,
        placed: &[GeometricPlacement],
        item_weights: &BTreeMap<String, f64>,
    ) -> ConstraintCheckResult {
        let mut total_weight = 0.0;
        for item in placed {
            if !constraint.applies_to(&item.item_key) {
                continue;
            }
            total_weight += item_weights.get(&item.item_key).copied().unwrap_or(0.0);
        }
        if !constraint.check_weight(total_weight, 0.0) {
            return ConstraintCheckResult::unsatisfied(format!(
                "总重量 {} 超出限制 {} / Total weight {} exceeds limit {}",
                format_weight(total_weight),
                format_weight(constraint.max_weight),
                format_weight(total_weight),
                format_weight(constraint.max_weight)
            ));
        }
        ConstraintCheckResult::satisfied()
    }
}

fn format_weight(value: f64) -> String {
    if value.is_nan() {
        "nan".into()
    } else {
        format!("{value:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placement(item_key: &str, x: f64, y: f64, width: f64, height: f64) -> GeometricPlacement {
        GeometricPlacement {
            item_key: item_key.into(),
            x,
            y,
            placed_width: width,
            placed_height: height,
            rotated: false,
        }
    }

    fn geometric() -> Constraint {
        Constraint::Geometric(GeometricConstraint {
            constraint_key: "geo".into(),
            item_keys: vec![],
            min_x: 0.0,
            max_x: 50.0,
            min_y: 0.0,
            max_y: 50.0,
            no_overlap: true,
        })
    }

    #[test]
    fn geometric_checks_use_existing_order_bounds_and_ignored_overlap_flag() {
        let checker = ConstraintChecker::new();
        let placed = vec![
            placement("first", 0.0, 0.0, 20.0, 20.0),
            placement("second", 10.0, 10.0, 20.0, 20.0),
        ];
        assert!(
            checker
                .check(&geometric(), &placed, &BTreeMap::new())
                .satisfied
        );

        let outside = vec![placement("outside", 40.0, 0.0, 20.0, 10.0)];
        let result = checker.check(&geometric(), &outside, &BTreeMap::new());
        assert!(!result.satisfied);
        assert!(result.message.contains("(40.0,0.0)"));
        assert!(result.message.contains("geo"));
    }

    #[test]
    fn weight_defaults_to_zero_and_formats_two_decimal_places() {
        let checker = ConstraintChecker::new();
        let placed = vec![
            placement("first", 0.0, 0.0, 1.0, 1.0),
            placement("second", 2.0, 0.0, 1.0, 1.0),
        ];
        let constraint = Constraint::Weight(WeightConstraint {
            constraint_key: "weight".into(),
            item_keys: vec![],
            max_weight: 5.0,
        });
        assert!(
            checker
                .check(&constraint, &placed, &BTreeMap::new())
                .satisfied
        );

        let weights = BTreeMap::from([("first".into(), 3.0), ("second".into(), 4.0)]);
        let result = checker.check(&constraint, &placed, &weights);
        assert!(!result.satisfied);
        assert!(result.message.contains("7.00"));
        assert!(result.message.contains("5.00"));
    }

    #[test]
    fn check_all_preserves_order_and_validation_returns_first_failure() {
        let checker = ConstraintChecker::new();
        let placed = vec![placement("item", 0.0, 0.0, 60.0, 10.0)];
        let constraints = vec![
            geometric(),
            Constraint::Unknown,
            Constraint::Weight(WeightConstraint {
                constraint_key: "weight".into(),
                item_keys: vec![],
                max_weight: 10.0,
            }),
        ];
        let results = checker.check_all(&constraints, &placed, &BTreeMap::new());
        assert_eq!(results.len(), 3);
        assert!(!results[0].satisfied);
        assert!(results[1].satisfied);
        assert!(results[2].satisfied);

        let validation = checker.validate_solution(&constraints, &placed, &BTreeMap::new());
        assert!(!validation.valid);
        assert!(validation.message.starts_with("方案验证失败:"));
        assert!(validation.message.contains("Solution validation failed:"));
        assert!(validation.message.contains("geo"));
    }

    #[test]
    fn non_finite_values_preserve_ieee_comparisons_and_python_nan_text() {
        let checker = ConstraintChecker::new();
        let placed = vec![placement("item", f64::NAN, 0.0, 10.0, 10.0)];
        assert!(
            checker
                .check(&geometric(), &placed, &BTreeMap::new())
                .satisfied
        );

        let weights = BTreeMap::from([("item".into(), f64::NAN)]);
        let constraint = Constraint::Weight(WeightConstraint {
            constraint_key: "weight".into(),
            item_keys: vec![],
            max_weight: f64::INFINITY,
        });
        let result = checker.check(&constraint, &placed, &weights);
        assert!(!result.satisfied);
        assert!(result.message.contains("nan"));
    }

    #[test]
    fn model_methods_preserve_bounds_weights_and_python_capacity_semantics() {
        let geometric = GeometricConstraint {
            constraint_key: "geo".into(),
            item_keys: vec!["first".into()],
            min_x: 2.0,
            max_x: 10.0,
            min_y: 3.0,
            max_y: 18.0,
            no_overlap: true,
        };
        assert!(geometric.applies_to("first"));
        assert!(!geometric.applies_to("second"));
        assert!(geometric.check_placement(2.0, 3.0, 8.0, 15.0));
        assert!(!geometric.check_placement(1.0, 3.0, 1.0, 1.0));
        assert!(!geometric.check_placement(2.0, 18.0, 1.0, 1.0));
        assert_eq!(geometric.allowed_width(), 8.0);
        assert_eq!(geometric.allowed_height(), 15.0);

        let unbounded = GeometricConstraint {
            min_x: 2.0,
            min_y: 3.0,
            max_x: f64::INFINITY,
            max_y: f64::INFINITY,
            ..geometric
        };
        assert_eq!(unbounded.allowed_width(), f64::INFINITY);
        assert_eq!(unbounded.allowed_height(), f64::INFINITY);

        let weight = WeightConstraint {
            constraint_key: "weight".into(),
            item_keys: vec![],
            max_weight: 10.0,
        };
        assert!(weight.applies_to("any"));
        assert!(weight.check_weight(4.0, 6.0));
        assert!(!weight.check_weight(4.0, 7.0));
        assert_eq!(weight.remaining_capacity(3.0), 7.0);
        assert_eq!(weight.remaining_capacity(11.0), 0.0);
        assert_eq!(weight.remaining_capacity(f64::NAN), 0.0);
    }
}
