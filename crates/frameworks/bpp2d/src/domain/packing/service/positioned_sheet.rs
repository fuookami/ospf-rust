//! 已定位单板的领域装箱入口。 / Domain entry point for a positioned sheet.

use crate::domain::item::model::{
    ActualItem, ItemId, Layer, Sheet, SheetLayer, SheetType, SheetTypeId,
};
use crate::domain::packing::{Packer, PackingAggregation, PackingResult};
use ospf_rust_base::error::{Error, Ret};
use ospf_rust_framework_geometry2d::{
    PackingShape2, Placement2, QuantityPoint2, Sheet2Shape, circle_shape2, rectangle_shape2,
};
use ospf_rust_quantities::quantity::Quantity;
use ospf_rust_quantities::unit::derived::Meter;
use std::collections::BTreeMap;

/// 已定位板材的裸浮点输入。 / Bare-float input for a positioned sheet.
pub struct PositionedSheetRequestFlt64 {
    /// 板材标识。 / Sheet identity.
    pub sheet_key: String,
    /// 板材宽度（米）。 / Sheet width in metres.
    pub sheet_width: f64,
    /// 板材高度（米）。 / Sheet height in metres.
    pub sheet_height: f64,
    /// 物品目录。 / Item catalogue.
    pub items: Vec<PositionedItemFlt64>,
    /// 输入顺序的放置。 / Placements in input order.
    pub placements: Vec<PositionedPlacementFlt64>,
    /// 可选刀缝（米）。 / Optional kerf in metres.
    pub kerf: Option<f64>,
}

/// 已定位板材使用的目录项。 / Catalogue item for a positioned sheet.
pub struct PositionedItemFlt64 {
    /// 物品标识。 / Item identity.
    pub item_key: String,
    /// 物品类型：rectangle 或 circle。 / Item kind: rectangle or circle.
    pub kind: String,
    /// 宽度或圆形直径（米）。 / Width or circle diameter in metres.
    pub width: f64,
    /// 矩形高度或圆形直径（米）。 / Rectangle height or circle diameter in metres.
    pub height: f64,
    /// 物品重量。 / Item weight.
    pub weight: f64,
    /// 是否允许旋转。 / Whether rotation is allowed.
    pub allow_rotate: bool,
}

/// 已定位物品的裸浮点输入。 / Bare-float input for a positioned item.
pub struct PositionedPlacementFlt64 {
    /// 物品标识。 / Item identity.
    pub item_key: String,
    /// 左下角横坐标（米）。 / Lower-left x coordinate in metres.
    pub x: f64,
    /// 左下角纵坐标（米）。 / Lower-left y coordinate in metres.
    pub y: f64,
    /// 放置宽度（米）。 / Placed width in metres.
    pub width: f64,
    /// 放置高度（米）。 / Placed height in metres.
    pub height: f64,
    /// 是否旋转。 / Whether rotated.
    pub rotated: bool,
}

/// 单个装箱放置快照。 / Snapshot of a packed placement.
pub struct PositionedPlacementSnapshotFlt64 {
    /// 放置值。 / Placement values.
    pub placement: PositionedPlacementFlt64,
    /// 是否为圆形。 / Whether the item is circular.
    pub circle: bool,
    /// 从零开始的装载顺序。 / Zero-based loading order.
    pub loading_order: u64,
}

/// 单个余料快照。 / Snapshot of a remnant.
pub struct PositionedRemnantSnapshotFlt64 {
    /// 左下角横坐标（米）。 / Lower-left x coordinate in metres.
    pub x: f64,
    /// 左下角纵坐标（米）。 / Lower-left y coordinate in metres.
    pub y: f64,
    /// 宽度（米）。 / Width in metres.
    pub width: f64,
    /// 高度（米）。 / Height in metres.
    pub height: f64,
    /// 面积（平方米）。 / Area in square metres.
    pub area: f64,
}

/// 已定位单板的独立结果。 / Detached result for a positioned sheet.
pub struct PositionedSheetSnapshotFlt64 {
    /// 装载率。 / Loading rate.
    pub loading_rate: f64,
    /// 实际占用面积（平方米）。 / Actual occupied area in square metres.
    pub occupied_area: f64,
    /// 保守余料面积（平方米）。 / Conservative remnant area in square metres.
    pub remnant_area: f64,
    /// 输入顺序的装箱放置。 / Packed placements in input order.
    pub placements: Vec<PositionedPlacementSnapshotFlt64>,
    /// 有序余料。 / Ordered remnants.
    pub remnants: Vec<PositionedRemnantSnapshotFlt64>,
}

/// 已定位板材的输入、形状或领域失败。 / Input, shape, or domain packing failure.
#[derive(Debug)]
pub enum PositionedSheetError {
    /// 目录、板材或放置输入无效。 / Invalid catalogue, sheet, or placement input.
    Input(String),
    /// 形状构造失败。 / Shape construction failed.
    Shape(String),
    /// 领域装箱失败。 / Domain packing failed.
    Packing(Box<dyn Error>),
}

fn meters(value: f64) -> Quantity<f64, Meter> {
    Quantity::new_ct(value)
}

fn rectangle(width: f64, height: f64) -> Ret<PackingShape2<f64, Meter>> {
    rectangle_shape2(meters(width), meters(height)).map(PackingShape2::Rectangle)
}

fn circle(radius: f64) -> Ret<PackingShape2<f64, Meter>> {
    circle_shape2(meters(radius)).map(PackingShape2::Circle)
}

fn snapshot(result: PackingResult<f64, Meter>) -> PositionedSheetSnapshotFlt64 {
    let sheet = result
        .sheets
        .first()
        .expect("one input sheet always yields one packed sheet");
    let placements = sheet
        .items
        .iter()
        .map(|item| {
            let shape = &item.placement.shape;
            PositionedPlacementSnapshotFlt64 {
                placement: PositionedPlacementFlt64 {
                    item_key: item.item_id.clone().unwrap_or_default(),
                    x: item.placement.x().value,
                    y: item.placement.y().value,
                    width: shape.bounding_width().value,
                    height: shape.bounding_height().value,
                    rotated: item.placement.rotated,
                },
                circle: shape.is_circle(),
                loading_order: item.loading_order,
            }
        })
        .collect();
    let occupied_area = result.occupied_area();
    let remnant_area = result.remnant_area();
    let remnants = result
        .remnants
        .into_iter()
        .map(|remnant| PositionedRemnantSnapshotFlt64 {
            x: remnant.rectangle.x.value,
            y: remnant.rectangle.y.value,
            width: remnant.rectangle.width().value,
            height: remnant.rectangle.height().value,
            area: remnant.area.value,
        })
        .collect();
    PositionedSheetSnapshotFlt64 {
        loading_rate: sheet.loading_rate,
        occupied_area,
        remnant_area,
        placements,
        remnants,
    }
}

/// 校验并汇总一张已定位板材。 / Validate and summarise one positioned sheet.
///
/// 坐标和尺寸以米为单位；放置顺序和既有校验优先级保持不变。
/// Coordinates and dimensions use metres; placement order and validation precedence are preserved.
pub fn pack_positioned_sheet_flt64(
    request: PositionedSheetRequestFlt64,
) -> Result<PositionedSheetSnapshotFlt64, PositionedSheetError> {
    let PositionedSheetRequestFlt64 {
        sheet_key,
        sheet_width,
        sheet_height,
        items,
        placements,
        kerf,
    } = request;
    if sheet_key.is_empty() {
        return Err(PositionedSheetError::Input(
            "板材标识不能为空 / Sheet identity must not be empty".into(),
        ));
    }
    let mut catalogue = BTreeMap::new();
    for item in items {
        if item.item_key.is_empty() || item.kind.is_empty() {
            return Err(PositionedSheetError::Input(
                "物品标识和类型不能为空 / Item identity and kind must not be empty".into(),
            ));
        }
        if item.kind != "rectangle" && item.kind != "circle" {
            return Err(PositionedSheetError::Input(format!(
                "未知物品类型 / Unknown item kind: {}",
                item.kind
            )));
        }
        let id = item.item_key.clone();
        if catalogue.insert(id.clone(), item).is_some() {
            return Err(PositionedSheetError::Input(format!(
                "重复物品标识 / Duplicate item identity: {id}"
            )));
        }
    }
    if !sheet_width.is_finite() || !sheet_height.is_finite() {
        return Err(PositionedSheetError::Input(
            "板材宽高必须为有限值 / Sheet dimensions must be finite".into(),
        ));
    }
    if sheet_width <= 0.0 || sheet_height <= 0.0 {
        return Err(PositionedSheetError::Input(
            "板材宽高必须大于零 / Sheet dimensions must be greater than zero".into(),
        ));
    }
    if kerf.is_some_and(|value| !value.is_finite() || value < 0.0) {
        return Err(PositionedSheetError::Input(
            "刀缝必须为非负有限值 / Kerf must be a finite non-negative value".into(),
        ));
    }
    let sheet_type = SheetType::new(
        meters(sheet_width),
        meters(sheet_height),
        meters(f64::INFINITY),
        SheetTypeId::new(sheet_key),
    );
    let sheet_shape = Sheet2Shape::new(meters(sheet_width), meters(sheet_height));
    let mut units = Vec::with_capacity(placements.len());
    for placement in placements {
        let item = catalogue.get(&placement.item_key).ok_or_else(|| {
            PositionedSheetError::Input(format!("未知物品 / Unknown item: {}", placement.item_key))
        })?;
        let shape = match item.kind.as_str() {
            "rectangle" => {
                let expected_width = if placement.rotated {
                    item.height
                } else {
                    item.width
                };
                let expected_height = if placement.rotated {
                    item.width
                } else {
                    item.height
                };
                if placement.width.to_bits() != expected_width.to_bits()
                    || placement.height.to_bits() != expected_height.to_bits()
                {
                    return Err(PositionedSheetError::Input(format!(
                        "放置尺寸与物品目录不一致 / Placement dimensions do not match item catalogue: {}",
                        placement.item_key
                    )));
                }
                rectangle(placement.width, placement.height)
                    .map_err(|error| PositionedSheetError::Shape(error.to_string()))?
            }
            "circle" => {
                if placement.rotated
                    || placement.width.to_bits() != item.width.to_bits()
                    || placement.height.to_bits() != item.width.to_bits()
                {
                    return Err(PositionedSheetError::Input(format!(
                        "圆形放置尺寸或旋转标记无效 / Invalid circle placement dimensions or rotation: {}",
                        placement.item_key
                    )));
                }
                circle(placement.width / 2.0)
                    .map_err(|error| PositionedSheetError::Shape(error.to_string()))?
            }
            _ => unreachable!("kind was validated while building the catalogue"),
        };
        units.push(
            Placement2::new(
                shape,
                QuantityPoint2 {
                    x: meters(placement.x),
                    y: meters(placement.y),
                },
            )
            .with_rotated(placement.rotated)
            .with_item_id(placement.item_key),
        );
    }
    let layer = Layer::new(
        0,
        "positioned",
        Some(sheet_type.clone()),
        sheet_shape.clone(),
    )
    .with_units(units);
    let sheet_layers = vec![SheetLayer::new(
        sheet_type.clone(),
        sheet_shape,
        vec![layer],
    )];
    let sheet = Sheet::new(sheet_type).with_layers(sheet_layers);
    let packer = Packer::new().with_items(
        &catalogue
            .values()
            .filter_map(|item| {
                let shape = match item.kind.as_str() {
                    "rectangle" => rectangle(item.width, item.height).ok()?,
                    "circle" => circle(item.width / 2.0).ok()?,
                    _ => return None,
                };
                Some(ActualItem::new(
                    ItemId::new(item.item_key.clone()),
                    item.item_key.clone(),
                    shape,
                    item.allow_rotate,
                    meters(item.weight),
                ))
            })
            .collect::<Vec<_>>(),
    );
    let kerf = kerf.map(meters);
    packer
        .invoke(
            &[sheet],
            &PackingAggregation::new("bpp2d-positioned"),
            kerf.as_ref(),
        )
        .map_err(PositionedSheetError::Packing)
        .map(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bpp2dValidationError, Bpp2dValidationKind};

    fn request() -> PositionedSheetRequestFlt64 {
        PositionedSheetRequestFlt64 {
            sheet_key: "S".into(),
            sheet_width: 10.0,
            sheet_height: 10.0,
            items: Vec::new(),
            placements: Vec::new(),
            kerf: None,
        }
    }

    fn item(kind: &str, width: f64, height: f64, allow_rotate: bool) -> PositionedItemFlt64 {
        PositionedItemFlt64 {
            item_key: "i".into(),
            kind: kind.into(),
            width,
            height,
            weight: 1.0,
            allow_rotate,
        }
    }

    fn placement(x: f64, width: f64, height: f64, rotated: bool) -> PositionedPlacementFlt64 {
        PositionedPlacementFlt64 {
            item_key: "i".into(),
            x,
            y: 0.0,
            width,
            height,
            rotated,
        }
    }

    #[test]
    fn duplicate_identity_precedes_sheet_and_kerf_validation() {
        let mut input = request();
        input.sheet_width = -1.0;
        input.kerf = Some(-1.0);
        input.items = vec![
            item("rectangle", 2.0, 3.0, false),
            item("rectangle", 2.0, 3.0, false),
        ];
        match pack_positioned_sheet_flt64(input) {
            Err(PositionedSheetError::Input(message)) => {
                assert_eq!(message, "重复物品标识 / Duplicate item identity: i");
            }
            _ => panic!("duplicate item must fail first"),
        }
    }

    #[test]
    fn empty_sheet_preserves_zero_sign_and_remnant() {
        let output = pack_positioned_sheet_flt64(request()).expect("empty sheet must succeed");
        assert_eq!(output.loading_rate.to_bits(), (-0.0_f64).to_bits());
        assert_eq!(output.occupied_area.to_bits(), (-0.0_f64).to_bits());
        assert_eq!(output.remnant_area, 100.0);
        assert!(output.placements.is_empty());
        assert_eq!(output.remnants.len(), 1);
        assert_eq!(output.remnants[0].area, 100.0);
    }

    #[test]
    fn circle_area_and_placement_order_are_reported_by_domain() {
        let mut input = request();
        input.items.push(item("circle", 2.0, 2.0, false));
        input.placements = vec![
            placement(3.0, 2.0, 2.0, false),
            placement(0.0, 2.0, 2.0, false),
        ];
        let output = pack_positioned_sheet_flt64(input).expect("placements must succeed");
        assert!((output.occupied_area - 2.0 * std::f64::consts::PI).abs() < 1e-12);
        assert!(output.placements.iter().all(|value| value.circle));
        assert_eq!(output.placements[0].placement.x, 3.0);
        assert_eq!(output.placements[0].loading_order, 1);
        assert_eq!(output.placements[1].loading_order, 0);
    }

    #[test]
    fn disallowed_rotation_preserves_domain_error_type() {
        let mut input = request();
        input.items.push(item("rectangle", 2.0, 3.0, false));
        input.placements.push(placement(0.0, 3.0, 2.0, true));
        match pack_positioned_sheet_flt64(input) {
            Err(PositionedSheetError::Packing(error)) => {
                let typed = error
                    .as_any()
                    .and_then(|e| e.downcast_ref::<Bpp2dValidationError>());
                assert_eq!(
                    typed.map(|e| e.kind),
                    Some(Bpp2dValidationKind::RotationNotAllowed)
                );
            }
            _ => panic!("rotation must return a domain failure"),
        }
    }
}
