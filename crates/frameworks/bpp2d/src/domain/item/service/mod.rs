//! 二维物品服务 / 2D item services

pub mod item_geometry;
pub mod item_object_registry;
pub mod item_registry;

pub use item_geometry::{CircleGeometry, PlacementResultGeometry, RectangleGeometry};
pub use item_object_registry::{
    ItemObjectHost, get_item_or_error_with_host, items_of_type_with_host,
    next_item_of_type_with_host, register_item_with_host, total_item_weight_with_host,
    unregister_item_with_host,
};
pub use item_registry::{ItemRecord, ItemRegistry, ItemRegistryError};
