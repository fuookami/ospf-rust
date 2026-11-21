//! 保留宿主对象协议的需求计算 / Demand calculations preserving host object protocols.

/// 需求计算所需的宿主对象协议 / Host object protocol required by demand calculations.
pub trait DemandProtocol {
    /// 保留身份的宿主对象 / Identity-preserving host object.
    type Object;
    /// 宿主错误 / Host error.
    type Error;

    /// 读取属性 / Read an attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 读取全局名称 / Resolve a global name.
    fn global(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用宿主对象 / Call a host object.
    fn call(
        &self,
        callable: &Self::Object,
        args: &[Self::Object],
        kwargs: &[(&str, Self::Object)],
    ) -> Result<Self::Object, Self::Error>;
    /// 构造整数零 / Construct integer zero.
    fn zero(&self) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议执行减法 / Subtract using host protocols.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 保留比较返回对象 / Preserve the comparison result object.
    fn greater_equal(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 按原比较协议检查需求是否满足 / Check demand satisfaction via the original comparison protocol.
pub fn is_satisfied_by<B: DemandProtocol>(
    backend: &B,
    demand: &B::Object,
    fulfilled: &B::Object,
) -> Result<B::Object, B::Error> {
    let quantity = backend.attr(demand, "quantity")?;
    backend.greater_equal(fulfilled, &quantity)
}

/// 按原数值协议计算剩余需求 / Calculate remaining demand via the original numeric protocol.
pub fn remaining<B: DemandProtocol>(
    backend: &B,
    demand: &B::Object,
    fulfilled: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let maximum = backend.global(namespace, "max")?;
    let zero = backend.zero()?;
    let quantity = backend.attr(demand, "quantity")?;
    let difference = backend.subtract(&quantity, fulfilled)?;
    drop(quantity);
    backend.call(&maximum, &[zero, difference], &[])
}

/// 按原构造器与字段身份创建需求 / Construct demand using the original constructor and field identities.
pub fn with_quantity<B: DemandProtocol>(
    backend: &B,
    demand: &B::Object,
    quantity: B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let constructor = backend.global(namespace, "Demand")?;
    let demand_key = backend.attr(demand, "demand_key")?;
    let shape_key = backend.attr(demand, "shape_key")?;
    let priority = backend.attr(demand, "priority")?;
    backend.call(
        &constructor,
        &[],
        &[
            ("demand_key", demand_key),
            ("shape_key", shape_key),
            ("quantity", quantity),
            ("priority", priority),
        ],
    )
}
