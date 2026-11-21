//! 保留宿主协议的二维物品注册表。 / BPP2D item registry preserving host protocols.

use ospf_rust_framework::python_sum::{PythonSum, PythonSumBackend};

use crate::domain::packing::{ConstraintObjectHost, ConstraintObjectRegistry};

/// 物品查询、类型筛选和求和所需的宿主协议。 /
/// Host protocols needed for item lookup, type filtering and summation.
pub trait ItemObjectHost:
    ConstraintObjectHost + PythonSumBackend<Self::Object, Self::Error>
{
    /// 判断是否为原始内建求和函数。 / Check whether a callable is the original built-in sum.
    fn builtin_sum(&self, value: &Self::Object) -> bool;
    /// 当前宿主是否使用新版求和规则。 / Whether the host uses the newer summation rules.
    fn modern_sum(&self) -> bool;
    /// 构造惰性的重量生成器。 / Construct a lazy weight generator.
    fn weight_values(
        &self,
        namespace: &Self::Object,
        iterator: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 构造惰性的类型筛选生成器。 / Construct a lazy type-filter generator.
    fn filtered_values(
        &self,
        namespace: &Self::Object,
        iterator: &Self::Object,
        kind: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

fn item_failure<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    value: &H::Object,
    duplicate: bool,
) -> Result<H::Object, H::Error> {
    let failed = host.name(namespace, "Failed")?;
    let err = host.name(namespace, "Err")?;
    let errors = host.name(namespace, "Bpp2dErrors")?;
    let code = host.attr(
        &host.attr(
            &errors,
            if duplicate {
                "DUPLICATE_ITEM"
            } else {
                "ITEM_NOT_FOUND"
            },
        )?,
        "value",
    )?;
    let first = if duplicate {
        host.attr(value, "item_key")?
    } else {
        value.clone()
    };
    let first = host.format(&first, "")?;
    let second = if duplicate {
        host.attr(value, "item_key")?
    } else {
        value.clone()
    };
    let second = host.format(&second, "")?;
    let message = if duplicate {
        host.join(&[
            host.text("物品键已存在: "),
            first,
            host.text(" / Item key already exists: "),
            second,
        ])?
    } else {
        host.join(&[
            host.text("物品未找到: "),
            first,
            host.text(" / Item not found: "),
            second,
        ])?
    };
    let error = host.call(&err, &[], &[("_code", &code), ("_message", &message)])?;
    host.call(&failed, &[error], &[])
}

/// 按宿主键和结果协议注册原始物品。 / Register the original item with host key and result protocols.
pub fn register_item_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    registry: &ConstraintObjectRegistry<H::Stored>,
    item: &H::Object,
) -> Result<H::Object, H::Error> {
    if registry.contains(host, &host.attr(item, "item_key")?)? {
        return item_failure(host, namespace, item, true);
    }
    registry.set(host, &host.attr(item, "item_key")?, item)?;
    host.call(&host.name(namespace, "Ok")?, &[host.none()], &[])
}

/// 按宿主键和结果协议注销物品。 / Unregister an item with host key and result protocols.
pub fn unregister_item_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    registry: &ConstraintObjectRegistry<H::Stored>,
    key: &H::Object,
) -> Result<H::Object, H::Error> {
    if !registry.contains(host, key)? {
        return item_failure(host, namespace, key, false);
    }
    registry.remove(host, key)?;
    host.call(&host.name(namespace, "Ok")?, &[host.none()], &[])
}

/// 查询原始物品或构造既有错误。 / Look up the original item or construct the existing error.
pub fn get_item_or_error_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    registry: &ConstraintObjectRegistry<H::Stored>,
    key: &H::Object,
) -> Result<H::Object, H::Error> {
    let item = registry.get(host, key)?.unwrap_or_else(|| host.none());
    if host.is_none(&item) {
        return item_failure(host, namespace, key, false);
    }
    host.call(&host.name(namespace, "Ok")?, &[item], &[])
}

/// 按宿主的动态类型协议查询下一项。 / Find the next item using the host's dynamic type protocol.
pub fn next_item_of_type_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    iterator: &H::Object,
    kind: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    while let Some(item) = host.next(iterator)? {
        let isinstance = host.name(namespace, "isinstance")?;
        let matches = host.call(&isinstance, &[item.clone(), kind.clone()], &[])?;
        if host.truth(&matches)? {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

/// 通过宿主元组协议按类型筛选物品。 / Filter items by type through the host tuple protocol.
pub fn items_of_type_with_host<H: ItemObjectHost>(
    host: &H,
    namespace: &H::Object,
    objects: &H::Object,
    kind: &H::Object,
) -> Result<H::Object, H::Error> {
    let tuple = host.name(namespace, "tuple")?;
    let values = host.call(&host.attr(objects, "values")?, &[], &[])?;
    let iterator = host.iter(&values)?;
    let filtered = host.filtered_values(namespace, &iterator, kind)?;
    host.call(&tuple, &[filtered], &[])
}

/// 按当前物品和宿主求和协议计算重量。 / Sum current item weights using host summation semantics.
pub fn total_item_weight_with_host<H: ItemObjectHost>(
    host: &H,
    namespace: &H::Object,
    objects: &H::Object,
) -> Result<H::Object, H::Error> {
    let sum = host.name(namespace, "sum")?;
    let values = host.call(&host.attr(objects, "values")?, &[], &[])?;
    let iterator = host.iter(&values)?;
    let weights = host.weight_values(namespace, &iterator)?;
    if !host.builtin_sum(&sum) {
        return host.call(&sum, &[weights], &[]);
    }
    let iterator = host.iter(&weights)?;
    let mut state = PythonSum::new();
    while let Some(value) = host.next(&iterator)? {
        state = state.add(host, &value, host.modern_sum())?;
    }
    state.finish(host)
}
