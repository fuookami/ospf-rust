//! 产品和材料注册表的宿主对象协议 / Host-object protocols for product and material registries.

use crate::domain::cutting_plan_registry_protocol::{
    self, CuttingPlanRegistryProtocol, RegistryErrorProtocol, RegistryFailure, RegistryLookup,
    RegistryNamespaceProtocol,
};

/// 独立注册表中的对象种类 / Object kind in an independent registry.
#[derive(Clone, Copy)]
pub enum RegistryKind {
    /// 形状 / Shape.
    Shape,
    /// 需求 / Demand.
    Demand,
    /// 板材 / Sheet.
    Sheet,
    /// 卷材 / Strip.
    Strip,
}

impl RegistryKind {
    fn key_attribute(self) -> &'static str {
        match self {
            Self::Shape => "shape_key",
            Self::Demand => "demand_key",
            Self::Sheet | Self::Strip => "name",
        }
    }

    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Shape => ("形状", "Shape"),
            Self::Demand => ("需求", "Demand"),
            Self::Sheet => ("板材", "Sheet"),
            Self::Strip => ("卷材", "Strip"),
        }
    }
}

/// 扩展宿主的加法与真值协议 / Extend the host with addition and truth protocols.
pub trait RegistryPairProtocol: RegistryNamespaceProtocol {
    /// 按宿主协议相加 / Add using host protocols.
    fn add(&self, left: &Self::Object, right: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 按宿主协议判断真值 / Evaluate truth using host protocols.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
}

/// 注册原对象，保留键读取与错误构造顺序 / Register an object preserving host evaluation order.
pub fn register<B: RegistryErrorProtocol>(
    host: &B,
    kind: RegistryKind,
    value: &B::Object,
    namespace: &B::Object,
) -> Result<Option<RegistryFailure<B::Object>>, B::Error> {
    let key = host.attr(value, kind.key_attribute())?;
    let duplicate = host.contains(&key)?;
    drop(key);
    if duplicate {
        let failed_factory = host.error_factory(namespace, "Failed")?;
        let error_factory = host.error_factory(namespace, "Err")?;
        let code = host.error_code(namespace, "ALREADY_EXIST")?;
        let key = host.attr(value, kind.key_attribute())?;
        let first = host.format(&key)?;
        drop(key);
        let key = host.attr(value, kind.key_attribute())?;
        let second = host.format(&key)?;
        let (chinese, english) = kind.names();
        return Ok(Some(RegistryFailure {
            failed_factory,
            error_factory,
            code,
            message: format!("{chinese}已存在: {first} / {english} already exists: {second}"),
        }));
    }
    let key = host.attr(value, kind.key_attribute())?;
    host.set(&key, value)?;
    Ok(None)
}

/// 查找原对象或构造缺失错误 / Look up an object or construct a missing error.
pub fn lookup<B: RegistryErrorProtocol>(
    host: &B,
    kind: RegistryKind,
    key: &B::Object,
    namespace: &B::Object,
) -> RegistryLookup<B::Object, B::Error> {
    match host.get(key)? {
        Some(value) if !host.is_none(&value) => return Ok(Ok(value)),
        _ => {}
    }
    let failed_factory = host.error_factory(namespace, "Failed")?;
    let error_factory = host.error_factory(namespace, "Err")?;
    let code = host.error_code(namespace, "NOT_FOUND")?;
    let first = host.format(key)?;
    let second = host.format(key)?;
    let (chinese, english) = kind.names();
    Ok(Err(RegistryFailure {
        failed_factory,
        error_factory,
        code,
        message: format!("{chinese}未找到: {first} / {english} not found: {second}"),
    }))
}

/// 读取实时需求并按当前形状过滤 / Filter live demands by their current shape.
pub fn next_demand_for_shape<B: CuttingPlanRegistryProtocol>(
    host: &B,
    iterator: &B::Object,
    shape_key: &B::Object,
) -> Result<Option<B::Object>, B::Error> {
    while let Some(demand) = host.next(iterator)? {
        let current_key = host.attr(&demand, "shape_key")?;
        if host.equal(&current_key, shape_key)? {
            return Ok(Some(demand));
        }
    }
    Ok(None)
}

/// 按宿主的长度和加法协议合计 / Combine lengths using host protocols.
pub fn combined_size<B: RegistryPairProtocol>(
    first: &B,
    second: &B,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let left = cutting_plan_registry_protocol::size(first, namespace)?;
    let right = cutting_plan_registry_protocol::size(second, namespace)?;
    first.add(&left, &right)
}

/// 保留短路与比较结果 / Preserve short-circuiting and comparison results.
pub fn both_empty<B: RegistryPairProtocol>(
    first: &B,
    second: &B,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let left = cutting_plan_registry_protocol::is_empty(first, namespace)?;
    if !first.truth(&left)? {
        return Ok(left);
    }
    drop(left);
    cutting_plan_registry_protocol::is_empty(second, namespace)
}
