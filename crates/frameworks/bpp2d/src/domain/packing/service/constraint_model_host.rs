//! 按宿主数值协议计算二维装箱约束。 /
//! Evaluate two-dimensional packing constraints using host numeric protocols.

use super::ConstraintCheckHost;

/// 使用宿主容器协议判断适用性。 / Test applicability using host container protocols.
pub fn applies_to_with_host<H: ConstraintCheckHost>(
    host: &H,
    constraint: &H::Object,
    item_key: &H::Object,
) -> Result<H::Object, H::Error> {
    let item_keys = host.attr(constraint, "item_keys")?;
    if !host.truth(&item_keys)? {
        return Ok(host.boolean(true));
    }
    let item_keys = host.attr(constraint, "item_keys")?;
    Ok(host.boolean(host.contains(&item_keys, item_key)?))
}

/// 通过宿主比较与加法协议检查放置。 / Check placement using host comparison and addition.
pub fn placement_with_host<H: ConstraintCheckHost>(
    host: &H,
    constraint: &H::Object,
    x: &H::Object,
    y: &H::Object,
    width: &H::Object,
    height: &H::Object,
) -> Result<H::Object, H::Error> {
    if host.less(x, &host.attr(constraint, "min_x")?)? {
        return Ok(host.boolean(false));
    }
    if host.less(y, &host.attr(constraint, "min_y")?)? {
        return Ok(host.boolean(false));
    }
    let right = host.add(x, width)?;
    if host.greater(&right, &host.attr(constraint, "max_x")?)? {
        return Ok(host.boolean(false));
    }
    let top = host.add(y, height)?;
    Ok(host.boolean(!host.greater(&top, &host.attr(constraint, "max_y")?)?))
}

/// 计算允许的宽度或高度。 / Calculate an allowed width or height.
pub fn allowed_dimension_with_host<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    constraint: &H::Object,
    maximum: &str,
    minimum: &str,
) -> Result<H::Object, H::Error> {
    let maximum_value = host.attr(constraint, maximum)?;
    let float = host.name(namespace, "float")?;
    let infinity = host.call(&float, &[host.text("inf")], &[])?;
    if host.equal(&maximum_value, &infinity)? {
        let float = host.name(namespace, "float")?;
        return host.call(&float, &[host.text("inf")], &[]);
    }
    let maximum_value = host.attr(constraint, maximum)?;
    let minimum_value = host.attr(constraint, minimum)?;
    host.subtract(&maximum_value, &minimum_value)
}

/// 检查重量并保留宿主比较返回值。 / Check weight, retaining the host comparison result.
pub fn weight_with_host<H: ConstraintCheckHost>(
    host: &H,
    constraint: &H::Object,
    current: &H::Object,
    additional: &H::Object,
) -> Result<H::Object, H::Error> {
    let total = host.add(current, additional)?;
    host.less_equal(&total, &host.attr(constraint, "max_weight")?)
}

/// 通过宿主减法和最大值协议计算剩余容量。 /
/// Calculate remaining capacity using host subtraction and maximum protocols.
pub fn remaining_capacity_with_host<H: ConstraintCheckHost>(
    host: &H,
    namespace: &H::Object,
    constraint: &H::Object,
    current: &H::Object,
) -> Result<H::Object, H::Error> {
    let maximum = host.name(namespace, "max")?;
    let capacity = host.attr(constraint, "max_weight")?;
    let remaining = host.subtract(&capacity, current)?;
    host.call(&maximum, &[host.float(0.0), remaining], &[])
}
