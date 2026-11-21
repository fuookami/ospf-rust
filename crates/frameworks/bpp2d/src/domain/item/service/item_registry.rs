//! BPP2D 物品注册表 / BPP2D item registry
//!
//! 注册表保存物品的业务状态与插入顺序；Python 只保留公共对象身份句柄。
//! The registry owns item business state and insertion order; Python keeps only public object
//! identity handles.

/// 已注册物品 / Registered item
#[derive(Debug, Clone, PartialEq)]
pub enum ItemRecord {
    /// 矩形物品 / Rectangle item
    Rectangle {
        /// 物品身份 / Item identity
        item_key: String,
        /// 宽度 / Width
        width: f64,
        /// 高度 / Height
        height: f64,
        /// 重量 / Weight
        weight: f64,
        /// 是否允许旋转 / Whether rotation is allowed
        can_rotate: bool,
    },
    /// 圆形物品 / Circle item
    Circle {
        /// 物品身份 / Item identity
        item_key: String,
        /// 半径 / Radius
        radius: f64,
        /// 重量 / Weight
        weight: f64,
    },
}

impl ItemRecord {
    /// 物品身份 / Item identity
    pub fn item_key(&self) -> &str {
        match self {
            Self::Rectangle { item_key, .. } | Self::Circle { item_key, .. } => item_key,
        }
    }

    /// 物品重量 / Item weight
    pub fn weight(&self) -> f64 {
        match self {
            Self::Rectangle { weight, .. } | Self::Circle { weight, .. } => *weight,
        }
    }

    /// 是否矩形 / Whether this is a rectangle
    pub fn is_rectangle(&self) -> bool {
        matches!(self, Self::Rectangle { .. })
    }
}

/// 注册失败 / Registration failure
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemRegistryError {
    /// 物品身份重复 / Duplicate item identity
    DuplicateItem(String),
    /// 物品不存在 / Item not found
    ItemNotFound(String),
}

impl ItemRegistryError {
    /// 稳定错误码 / Stable error code
    pub fn code(&self) -> &'static str {
        match self {
            Self::DuplicateItem(_) => "duplicate_item",
            Self::ItemNotFound(_) => "item_not_found",
        }
    }

    /// 双语错误消息 / Bilingual error message
    pub fn message(&self) -> String {
        match self {
            Self::DuplicateItem(item_key) => {
                format!("物品键已存在: {item_key} / Item key already exists: {item_key}")
            }
            Self::ItemNotFound(item_key) => {
                format!("物品未找到: {item_key} / Item not found: {item_key}")
            }
        }
    }
}

/// 物品注册表 / Item registry
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemRegistry {
    items: Vec<ItemRecord>,
}

impl ItemRegistry {
    /// 创建空注册表 / Create an empty registry
    pub fn new() -> Self {
        Self::default()
    }

    /// 按插入顺序注册物品 / Register an item in insertion order
    pub fn register(&mut self, item: ItemRecord) -> Result<(), ItemRegistryError> {
        let item_key = item.item_key().to_owned();
        if self.contains(&item_key) {
            return Err(ItemRegistryError::DuplicateItem(item_key));
        }
        self.items.push(item);
        Ok(())
    }

    /// 按身份注销物品 / Unregister an item by identity
    pub fn unregister(&mut self, item_key: &str) -> Result<(), ItemRegistryError> {
        let Some(index) = self
            .items
            .iter()
            .position(|item| item.item_key() == item_key)
        else {
            return Err(ItemRegistryError::ItemNotFound(item_key.to_owned()));
        };
        self.items.remove(index);
        Ok(())
    }

    /// 按身份查询物品 / Look up an item by identity
    pub fn get(&self, item_key: &str) -> Option<&ItemRecord> {
        self.items.iter().find(|item| item.item_key() == item_key)
    }

    /// 全部物品 / All items
    pub fn items(&self) -> &[ItemRecord] {
        &self.items
    }

    /// 插入顺序的物品身份 / Item identities in insertion order
    pub fn item_keys(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|item| item.item_key().to_owned())
            .collect()
    }

    /// 插入顺序的矩形身份 / Rectangle identities in insertion order
    pub fn rectangle_keys(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|item| item.is_rectangle())
            .map(|item| item.item_key().to_owned())
            .collect()
    }

    /// 插入顺序的圆形身份 / Circle identities in insertion order
    pub fn circle_keys(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|item| !item.is_rectangle())
            .map(|item| item.item_key().to_owned())
            .collect()
    }

    /// 是否包含物品身份 / Whether an item identity is present
    pub fn contains(&self, item_key: &str) -> bool {
        self.items.iter().any(|item| item.item_key() == item_key)
    }

    /// 物品数量 / Item count
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// 注册表是否为空 / Whether the registry is empty
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 按插入顺序累加重量 / Sum weights in insertion order
    pub fn total_weight(&self) -> f64 {
        self.items
            .iter()
            .fold(0.0, |total, item| total + item.weight())
    }

    /// 清空注册表 / Clear the registry
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(item_key: &str, weight: f64) -> ItemRecord {
        ItemRecord::Rectangle {
            item_key: item_key.into(),
            width: 10.0,
            height: 5.0,
            weight,
            can_rotate: true,
        }
    }

    fn circle(item_key: &str, weight: f64) -> ItemRecord {
        ItemRecord::Circle {
            item_key: item_key.into(),
            radius: 3.0,
            weight,
        }
    }

    #[test]
    fn registry_preserves_insertion_order_and_filter_order() {
        let mut registry = ItemRegistry::new();
        registry.register(rectangle("r1", 1.0)).unwrap();
        registry.register(circle("c1", 2.0)).unwrap();
        registry.register(rectangle("r2", 3.0)).unwrap();

        assert_eq!(registry.item_keys(), ["r1", "c1", "r2"]);
        assert_eq!(registry.rectangle_keys(), ["r1", "r2"]);
        assert_eq!(registry.circle_keys(), ["c1"]);
        registry.unregister("r1").unwrap();
        registry.register(rectangle("r1", 4.0)).unwrap();
        assert_eq!(registry.item_keys(), ["c1", "r2", "r1"]);
    }

    #[test]
    fn registry_preserves_duplicate_and_missing_errors() {
        let mut registry = ItemRegistry::new();
        registry.register(rectangle("r1", 1.0)).unwrap();
        let duplicate = registry.register(rectangle("r1", 2.0)).unwrap_err();
        assert_eq!(duplicate.code(), "duplicate_item");
        assert_eq!(
            duplicate.message(),
            "物品键已存在: r1 / Item key already exists: r1"
        );

        let missing = registry.unregister("missing").unwrap_err();
        assert_eq!(missing.code(), "item_not_found");
        assert_eq!(
            missing.message(),
            "物品未找到: missing / Item not found: missing"
        );
    }

    #[test]
    fn registry_sums_in_order_and_clears() {
        let mut registry = ItemRegistry::new();
        registry.register(rectangle("r1", 1.5)).unwrap();
        registry.register(circle("c1", 2.0)).unwrap();
        assert_eq!(registry.total_weight(), 3.5);
        assert_eq!(registry.len(), 2);
        assert!(!registry.is_empty());
        assert!(registry.contains("c1"));
        assert!(registry.get("missing").is_none());

        registry.clear();
        assert!(registry.is_empty());
        assert_eq!(registry.total_weight(), 0.0);
    }
}
