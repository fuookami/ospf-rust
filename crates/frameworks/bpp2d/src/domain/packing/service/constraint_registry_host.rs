//! 通过宿主回调惰性筛选约束。 / Lazily filter constraints through host callbacks.

use super::ConstraintCheckHost;

/// 约束查询所需的宿主生成器协议。 / Host generator protocol needed for constraint queries.
pub trait ConstraintQueryHost: ConstraintCheckHost {
    /// 构造惰性约束筛选器。 / Construct a lazy constraint filter.
    fn constraint_filter(
        &self,
        iterator: &Self::Object,
        item_key: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 查询下一条适用约束。 / Find the next applicable constraint.
pub fn next_applicable_with_host<H: ConstraintCheckHost>(
    host: &H,
    iterator: &H::Object,
    item_key: &H::Object,
) -> Result<Option<H::Object>, H::Error> {
    while let Some(constraint) = host.next(iterator)? {
        let applies = host.attr(&constraint, "applies_to")?;
        let applicable = host.call(&applies, &[item_key.clone()], &[])?;
        if host.truth(&applicable)? {
            return Ok(Some(constraint));
        }
    }
    Ok(None)
}

/// 按插入顺序使用宿主回调查询约束。 / Query constraints in insertion order using host callbacks.
pub fn applicable_constraints_with_host<H: ConstraintQueryHost>(
    host: &H,
    namespace: &H::Object,
    objects: &H::Object,
    item_key: &H::Object,
) -> Result<H::Object, H::Error> {
    let tuple = host.name(namespace, "tuple")?;
    let values = host.attr(objects, "values")?;
    let values = host.call(&values, &[], &[])?;
    let iterator = host.iter(&values)?;
    let filtered = host.constraint_filter(&iterator, item_key)?;
    host.call(&tuple, &[filtered], &[])
}
