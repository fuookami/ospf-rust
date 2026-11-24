//! 已定位板材的宿主对象输入协议。 / Host object inputs for positioned sheets.

use crate::domain::packing::service::ConstraintCheckHost;

/// 物品目录使用的宿主元组和数值协议。 / Host tuple and numeric protocols for item catalogues.
pub trait PositionedSheetHost: ConstraintCheckHost {
    /// 构造元组。 / Construct a tuple.
    fn tuple(&self, values: &[Self::Object]) -> Result<Self::Object, Self::Error>;
    /// 按宿主数值协议相乘。 / Multiply using the host numeric protocol.
    fn multiply(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 已分类的宿主物品或尚待映射的失败。 / Grouped host items or an error awaiting mapping.
pub enum PositionedItemGroups<O> {
    /// 有序矩形和圆形。 / Ordered rectangles and circles.
    Supported(O, O),
    /// 不支持的物品、迭代器及此前的分组。 / Unsupported item, iterator, and preceding groups.
    Unsupported {
        /// 不支持的物品。 / Unsupported item.
        item: O,
        /// 当前迭代器。 / Current iterator.
        iterator: O,
        /// 已分组矩形。 / Grouped rectangles.
        rectangles: O,
        /// 已分组圆形。 / Grouped circles.
        circles: O,
    },
}

/// 按宿主的动态类型判断对目录分组。 / Group catalogue items using dynamic host type checks.
///
/// 未知类型立即返回并保留迭代器与物品，供宿主完成错误映射。
/// An unknown type returns immediately, retaining the iterator and item through host error mapping.
pub fn classify_positioned_items_with_host<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    items: &H::Object,
) -> Result<PositionedItemGroups<H::Object>, H::Error> {
    let rectangles = host.list();
    let circles = host.list();
    let iterator = host.iter(items)?;
    while let Some(item) = host.next(&iterator)? {
        let result = {
            let predicate = host.name(namespace, "isinstance")?;
            let rectangle = host.name(namespace, "Rectangle")?;
            host.call(&predicate, &[item.clone(), rectangle], &[])?
        };
        let matches_rectangle = host.truth(&result)?;
        drop(result);
        if matches_rectangle {
            host.append(&rectangles, &item)?;
            continue;
        }
        let result = {
            let predicate = host.name(namespace, "isinstance")?;
            let circle = host.name(namespace, "Circle")?;
            host.call(&predicate, &[item.clone(), circle], &[])?
        };
        let matches_circle = host.truth(&result)?;
        drop(result);
        if matches_circle {
            host.append(&circles, &item)?;
        } else {
            return Ok(PositionedItemGroups::Unsupported {
                item,
                iterator,
                rectangles,
                circles,
            });
        }
    }
    Ok(PositionedItemGroups::Supported(rectangles, circles))
}

/// 依次构造矩形和圆形目录。 / Build rectangle and circle catalogue entries in order.
///
/// 圆形半径读取并相乘两次，保留宿主回调的次序与结果对象。
/// Circle radius is read and multiplied twice, preserving host callback order and result objects.
pub fn positioned_items_input_with_host<H: PositionedSheetHost>(
    host: &H,
    rectangles: &H::Object,
    circles: &H::Object,
    rectangle_kind: &H::Object,
    circle_kind: &H::Object,
    diameter_factor: &H::Object,
) -> Result<H::Object, H::Error> {
    let values = host.list();
    let iterator = host.iter(rectangles)?;
    let mut current_item = None;
    while let Some(next_item) = host.next(&iterator)? {
        let item = current_item.insert(next_item);
        let item_key = host.attr(item, "item_key")?;
        let width = host.attr(item, "width")?;
        let height = host.attr(item, "height")?;
        let weight = host.attr(item, "weight")?;
        let can_rotate = host.truth(&host.attr(item, "can_rotate")?)?;
        let row = host.tuple(&[
            item_key,
            rectangle_kind.clone(),
            width,
            height,
            weight,
            host.boolean(can_rotate),
        ])?;
        host.append(&values, &row)?;
    }
    drop(iterator);
    let iterator = host.iter(circles)?;
    while let Some(next_item) = host.next(&iterator)? {
        let item = current_item.insert(next_item);
        let row = host.tuple(&[
            host.attr(item, "item_key")?,
            circle_kind.clone(),
            host.multiply(&host.attr(item, "radius")?, diameter_factor)?,
            host.multiply(&host.attr(item, "radius")?, diameter_factor)?,
            host.attr(item, "weight")?,
            host.boolean(false),
        ])?;
        host.append(&values, &row)?;
    }
    drop(iterator);
    drop(current_item);
    Ok(values)
}
