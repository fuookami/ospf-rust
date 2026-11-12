//! CSP2D 产品注册表 / CSP2D product registry
//!
//! 注册表保存形状、需求及其插入顺序。Python 公开对象只作为身份句柄，
//! 不承担重复判定、索引或需求过滤。
//! The registry owns shapes, demands, and insertion order. Public Python objects
//! are identity handles only and do not own duplicate checks, indexes, or filtering.

use num_bigint::BigInt;
use num_bigint::Sign;

/// 产品形状记录 / Product shape record
#[derive(Debug, Clone, PartialEq)]
pub struct ProductShapeRecord2 {
    /// 形状身份 / Shape identity
    pub shape_key: String,
    /// 形状名称 / Shape name
    pub name: String,
    /// 宽度 / Width
    pub width: f64,
    /// 高度 / Height
    pub height: f64,
    /// 是否允许旋转 / Whether rotation is allowed
    pub rotatable: bool,
}

impl ProductShapeRecord2 {
    /// 形状面积 / Shape area
    pub fn area(&self) -> f64 {
        self.width * self.height
    }

    /// 形状周长 / Shape perimeter
    pub fn perimeter(&self) -> f64 {
        2.0 * (self.width + self.height)
    }

    /// 最小边长，保留 Python `min(width, height)` 的 NaN 与并列语义 /
    /// Minimum dimension, preserving Python `min(width, height)` NaN and tie semantics
    pub fn min_dimension(&self) -> f64 {
        if self.height < self.width {
            self.height
        } else {
            self.width
        }
    }

    /// 最大边长，保留 Python `max(width, height)` 的 NaN 与并列语义 /
    /// Maximum dimension, preserving Python `max(width, height)` NaN and tie semantics
    pub fn max_dimension(&self) -> f64 {
        if self.height > self.width {
            self.height
        } else {
            self.width
        }
    }

    /// 全部可行方向 / All feasible orientations
    pub fn rotations(&self) -> Vec<Self> {
        if !self.rotatable || self.width == self.height {
            return vec![self.clone()];
        }
        let mut rotated = self.clone();
        rotated.width = self.height;
        rotated.height = self.width;
        vec![self.clone(), rotated]
    }

    /// 是否能放入容器 / Whether the shape fits a container
    pub fn fits_in(&self, width: f64, height: f64) -> bool {
        if width <= 0.0 || height <= 0.0 {
            return false;
        }
        self.rotations()
            .into_iter()
            .any(|shape| shape.width <= width && shape.height <= height)
    }
}

/// 产品需求记录 / Product demand record
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductDemandRecord2 {
    /// 需求身份 / Demand identity
    pub demand_key: String,
    /// 关联形状身份 / Associated shape identity
    pub shape_key: String,
    /// 需求数量 / Demand quantity
    pub quantity: BigInt,
    /// 需求优先级 / Demand priority
    pub priority: BigInt,
}

impl ProductDemandRecord2 {
    /// 是否已被指定数量满足 / Whether a fulfilled quantity satisfies the demand
    pub fn is_satisfied_by(&self, fulfilled: &BigInt) -> bool {
        fulfilled >= &self.quantity
    }

    /// 剩余需求数量，最小为零 / Remaining demand, lower-bounded by zero
    pub fn remaining(&self, fulfilled: &BigInt) -> BigInt {
        let remaining = &self.quantity - fulfilled;
        if remaining.sign() == Sign::Minus {
            BigInt::from(0)
        } else {
            remaining
        }
    }

    /// 创建指定数量的新需求，保持其他字段不变 /
    /// Create a demand with a new quantity while preserving other fields
    pub fn with_quantity(&self, quantity: BigInt) -> Self {
        Self {
            demand_key: self.demand_key.clone(),
            shape_key: self.shape_key.clone(),
            quantity,
            priority: self.priority.clone(),
        }
    }
}

/// 产品注册失败 / Product registration failure
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProductRegistryError2 {
    /// 形状身份重复 / Duplicate shape identity
    DuplicateShape(String),
    /// 需求身份重复 / Duplicate demand identity
    DuplicateDemand(String),
}

impl ProductRegistryError2 {
    /// 稳定错误码 / Stable error code
    pub fn code(&self) -> &'static str {
        match self {
            Self::DuplicateShape(_) | Self::DuplicateDemand(_) => "ALREADY_EXIST",
        }
    }

    /// 双语错误消息 / Bilingual error message
    pub fn message(&self) -> String {
        match self {
            Self::DuplicateShape(shape_key) => {
                format!("形状已存在: {shape_key} / Shape already exists: {shape_key}")
            }
            Self::DuplicateDemand(demand_key) => {
                format!("需求已存在: {demand_key} / Demand already exists: {demand_key}")
            }
        }
    }
}

/// 产品注册表 / Product registry
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProductRegistry2 {
    shapes: Vec<ProductShapeRecord2>,
    demands: Vec<ProductDemandRecord2>,
}

impl ProductRegistry2 {
    /// 创建空注册表 / Create an empty registry
    pub fn new() -> Self {
        Self::default()
    }

    /// 按插入顺序注册形状 / Register a shape in insertion order
    pub fn register_shape(
        &mut self,
        shape: ProductShapeRecord2,
    ) -> Result<(), ProductRegistryError2> {
        if self.contains_shape(&shape.shape_key) {
            return Err(ProductRegistryError2::DuplicateShape(shape.shape_key));
        }
        self.shapes.push(shape);
        Ok(())
    }

    /// 按插入顺序注册需求 / Register a demand in insertion order
    pub fn register_demand(
        &mut self,
        demand: ProductDemandRecord2,
    ) -> Result<(), ProductRegistryError2> {
        if self.contains_demand(&demand.demand_key) {
            return Err(ProductRegistryError2::DuplicateDemand(demand.demand_key));
        }
        self.demands.push(demand);
        Ok(())
    }

    /// 按身份查询形状 / Look up a shape by identity
    pub fn get_shape(&self, shape_key: &str) -> Option<&ProductShapeRecord2> {
        self.shapes
            .iter()
            .find(|shape| shape.shape_key == shape_key)
    }

    /// 按身份查询需求 / Look up a demand by identity
    pub fn get_demand(&self, demand_key: &str) -> Option<&ProductDemandRecord2> {
        self.demands
            .iter()
            .find(|demand| demand.demand_key == demand_key)
    }

    /// 全部形状 / All shapes
    pub fn shapes(&self) -> &[ProductShapeRecord2] {
        &self.shapes
    }

    /// 全部需求 / All demands
    pub fn demands(&self) -> &[ProductDemandRecord2] {
        &self.demands
    }

    /// 插入顺序的形状身份 / Shape identities in insertion order
    pub fn shape_keys(&self) -> Vec<String> {
        self.shapes
            .iter()
            .map(|shape| shape.shape_key.clone())
            .collect()
    }

    /// 插入顺序的需求身份 / Demand identities in insertion order
    pub fn demand_keys(&self) -> Vec<String> {
        self.demands
            .iter()
            .map(|demand| demand.demand_key.clone())
            .collect()
    }

    /// 指定形状的需求身份，保持插入顺序 / Demand identities for a shape in insertion order
    pub fn demand_keys_for_shape(&self, shape_key: &str) -> Vec<String> {
        self.demands
            .iter()
            .filter(|demand| demand.shape_key == shape_key)
            .map(|demand| demand.demand_key.clone())
            .collect()
    }

    /// 是否包含形状身份 / Whether a shape identity is present
    pub fn contains_shape(&self, shape_key: &str) -> bool {
        self.shapes.iter().any(|shape| shape.shape_key == shape_key)
    }

    /// 是否包含需求身份 / Whether a demand identity is present
    pub fn contains_demand(&self, demand_key: &str) -> bool {
        self.demands
            .iter()
            .any(|demand| demand.demand_key == demand_key)
    }

    /// 形状数量 / Shape count
    pub fn shape_count(&self) -> usize {
        self.shapes.len()
    }

    /// 需求数量 / Demand count
    pub fn demand_count(&self) -> usize {
        self.demands.len()
    }

    /// 形状和需求总数 / Total shape and demand count
    pub fn len(&self) -> usize {
        self.shape_count() + self.demand_count()
    }

    /// 注册表是否为空 / Whether the registry is empty
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.demands.is_empty()
    }

    /// 清空注册表 / Clear the registry
    pub fn clear(&mut self) {
        self.shapes.clear();
        self.demands.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(shape_key: &str) -> ProductShapeRecord2 {
        ProductShapeRecord2 {
            shape_key: shape_key.into(),
            name: format!("shape-{shape_key}"),
            width: 10.0,
            height: 5.0,
            rotatable: true,
        }
    }

    fn demand(demand_key: &str, shape_key: &str) -> ProductDemandRecord2 {
        ProductDemandRecord2 {
            demand_key: demand_key.into(),
            shape_key: shape_key.into(),
            quantity: BigInt::from(3),
            priority: BigInt::from(1),
        }
    }

    #[test]
    fn registry_preserves_insertion_and_filter_order() {
        let mut registry = ProductRegistry2::new();
        registry.register_shape(shape("s1")).unwrap();
        registry.register_shape(shape("s2")).unwrap();
        registry.register_demand(demand("d2", "s1")).unwrap();
        registry.register_demand(demand("d1", "s2")).unwrap();
        registry.register_demand(demand("d3", "s1")).unwrap();

        assert_eq!(registry.shape_keys(), ["s1", "s2"]);
        assert_eq!(registry.demand_keys(), ["d2", "d1", "d3"]);
        assert_eq!(registry.demand_keys_for_shape("s1"), ["d2", "d3"]);
        assert_eq!(
            registry.demand_keys_for_shape("missing"),
            Vec::<String>::new()
        );
        assert_eq!(registry.len(), 5);
    }

    #[test]
    fn duplicate_registration_is_rejected_without_mutation() {
        let mut registry = ProductRegistry2::new();
        registry.register_shape(shape("s1")).unwrap();
        registry.register_demand(demand("d1", "s1")).unwrap();
        let before = registry.clone();

        let shape_error = registry.register_shape(shape("s1")).unwrap_err();
        assert_eq!(shape_error.code(), "ALREADY_EXIST");
        assert_eq!(
            shape_error.message(),
            "形状已存在: s1 / Shape already exists: s1"
        );
        let demand_error = registry.register_demand(demand("d1", "s2")).unwrap_err();
        assert_eq!(demand_error.code(), "ALREADY_EXIST");
        assert_eq!(
            demand_error.message(),
            "需求已存在: d1 / Demand already exists: d1"
        );
        assert_eq!(registry, before);
    }

    #[test]
    fn registry_keeps_arbitrary_integer_values_and_clears() {
        let mut registry = ProductRegistry2::new();
        let quantity = BigInt::parse_bytes(b"123456789012345678901234567890", 10).unwrap();
        let priority = BigInt::from(-7);
        registry
            .register_demand(ProductDemandRecord2 {
                demand_key: "d1".into(),
                shape_key: "s1".into(),
                quantity: quantity.clone(),
                priority: priority.clone(),
            })
            .unwrap();

        let stored = registry.get_demand("d1").unwrap();
        assert_eq!(stored.quantity, quantity);
        assert_eq!(stored.priority, priority);
        assert!(registry.contains_demand("d1"));
        assert!(!registry.contains_shape("s1"));

        registry.clear();
        assert!(registry.is_empty());
        assert!(registry.get_demand("d1").is_none());
    }

    #[test]
    fn shape_metrics_and_rotations_match_python_boundaries() {
        let shape = ProductShapeRecord2 {
            shape_key: "s1".into(),
            name: "shape".into(),
            width: 30.0,
            height: 20.0,
            rotatable: true,
        };
        assert_eq!(shape.area(), 600.0);
        assert_eq!(shape.perimeter(), 100.0);
        assert_eq!(shape.min_dimension(), 20.0);
        assert_eq!(shape.max_dimension(), 30.0);
        let rotations = shape.rotations();
        assert_eq!(rotations.len(), 2);
        assert_eq!((rotations[1].width, rotations[1].height), (20.0, 30.0));
        assert!(shape.fits_in(25.0, 100.0));
        assert!(!shape.fits_in(15.0, 100.0));
        assert!(!shape.fits_in(0.0, 100.0));

        assert_eq!(
            ProductShapeRecord2 {
                rotatable: false,
                ..shape.clone()
            }
            .rotations()
            .len(),
            1
        );
        assert_eq!(
            ProductShapeRecord2 {
                height: 30.0,
                ..shape.clone()
            }
            .rotations()
            .len(),
            1
        );
    }

    #[test]
    fn shape_extrema_preserve_python_first_argument_on_nan_and_ties() {
        let nan_first = ProductShapeRecord2 {
            shape_key: "s1".into(),
            name: "shape".into(),
            width: f64::NAN,
            height: 2.0,
            rotatable: true,
        };
        assert!(nan_first.min_dimension().is_nan());
        assert!(nan_first.max_dimension().is_nan());

        let tie = ProductShapeRecord2 {
            width: 2.0,
            height: 2.0,
            ..nan_first
        };
        assert_eq!(tie.min_dimension(), 2.0);
        assert_eq!(tie.max_dimension(), 2.0);
    }

    #[test]
    fn demand_arithmetic_preserves_arbitrary_signed_integers() {
        let demand = ProductDemandRecord2 {
            demand_key: "d1".into(),
            shape_key: "s1".into(),
            quantity: BigInt::from(10),
            priority: BigInt::from(-2),
        };
        assert!(demand.is_satisfied_by(&BigInt::from(10)));
        assert!(!demand.is_satisfied_by(&BigInt::from(9)));
        assert_eq!(demand.remaining(&BigInt::from(3)), BigInt::from(7));
        assert_eq!(demand.remaining(&BigInt::from(15)), BigInt::from(0));
        let changed =
            demand.with_quantity(BigInt::parse_bytes(b"-12345678901234567890", 10).unwrap());
        assert_eq!(changed.priority, demand.priority);
        assert_eq!(changed.shape_key, demand.shape_key);
        assert_eq!(changed.demand_key, demand.demand_key);
        assert_eq!(
            changed.quantity,
            BigInt::parse_bytes(b"-12345678901234567890", 10).unwrap()
        );
    }
}
