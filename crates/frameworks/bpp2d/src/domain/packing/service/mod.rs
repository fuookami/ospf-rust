//! 装箱服务 / Packing services
//!
//! 几何守卫、余料分析、装载顺序、装箱器与渲染适配。
//! Geometry guard, remnant analysis, loading order, packer and render adaptation.

pub mod constraint_check;
pub mod constraint_check_host;
pub mod constraint_model_host;
pub mod constraint_object_registry;
pub mod constraint_registry;
pub mod constraint_registry_host;
pub mod free_space_analyzer;
pub mod geometry_guard;
pub mod packer;
pub mod placement_geometry;
pub mod positioned_sheet;
pub mod positioned_sheet_host;
pub mod renderer_adapter;

pub use constraint_check::{
    Constraint, ConstraintCheckResult, ConstraintChecker, GeometricConstraint, SolutionValidation,
    WeightConstraint,
};
pub use constraint_check_host::{
    ConstraintCheckHost, check_all_with_host, check_geometric_with_host, check_weight_with_host,
    check_with_host, validate_with_host,
};
pub use constraint_model_host::{
    allowed_dimension_with_host, applies_to_with_host, placement_with_host,
    remaining_capacity_with_host, weight_with_host,
};
pub use constraint_object_registry::{
    ConstraintObjectHost, ConstraintObjectRegistry, get_object_or_error_with_host,
    is_empty_with_host, register_object_with_host, size_with_host, unregister_object_with_host,
};
pub use constraint_registry::{ConstraintRecord, ConstraintRegistry, ConstraintRegistryError};
pub use constraint_registry_host::{
    ConstraintQueryHost, applicable_constraints_with_host, next_applicable_with_host,
};
pub use free_space_analyzer::{FreeSpaceAnalyzer, Remnant2};
pub use geometry_guard::{
    PackingGeometryGuard, PackingRotationRule, is_rotation_invariant, mixed_shape_diagnostic,
    placement_shape_diagnostic,
};
pub use packer::{LoadingOrderCalculator, Packer};
pub use placement_geometry::{
    GeometricPacker, GeometricPlacement, PlacementGeometryError, placements_overlap,
};
pub use positioned_sheet::{
    PositionedItemFlt64, PositionedPlacementFlt64, PositionedPlacementSnapshotFlt64,
    PositionedRemnantSnapshotFlt64, PositionedSheetError, PositionedSheetRequestFlt64,
    PositionedSheetSnapshotFlt64, pack_positioned_sheet_flt64,
};
pub use positioned_sheet_host::{
    PositionedItemGroups, PositionedSheetHost, classify_positioned_items_with_host,
    positioned_items_input_with_host,
};
pub use renderer_adapter::PackingRendererAdapter;
