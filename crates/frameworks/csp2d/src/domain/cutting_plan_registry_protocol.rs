//! 按宿主对象协议管理切割方案 / Manage cutting plans through host object protocols.

/// 注册表领域错误 / Registry domain error.
#[derive(Debug, PartialEq, Eq)]
pub struct RegistryFailure<T> {
    /// 公开失败构造器 / Public failure constructor.
    pub failed_factory: T,
    /// 公开错误构造器 / Public error constructor.
    pub error_factory: T,
    /// 错误码 / Error code.
    pub code: T,
    /// 错误消息 / Error message.
    pub message: String,
}

/// 宿主调用与注册表查找结果 / Host call and registry lookup result.
pub type RegistryLookup<T, E> = Result<Result<T, RegistryFailure<T>>, E>;

/// 注册表所需的宿主字典及对象协议 / Host dictionary and object protocols for a registry.
pub trait CuttingPlanRegistryProtocol {
    /// 保留宿主身份的对象 / Identity-preserving host object.
    type Object: Clone;
    /// 宿主操作错误 / Host operation error.
    type Error;

    /// 获取属性 / Read an attribute.
    fn attr(&self, object: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 查询键 / Check a key.
    fn contains(&self, key: &Self::Object) -> Result<bool, Self::Error>;
    /// 读取键 / Read a key.
    fn get(&self, key: &Self::Object) -> Result<Option<Self::Object>, Self::Error>;
    /// 判断宿主空值 / Check the host's None value.
    fn is_none(&self, value: &Self::Object) -> bool;
    /// 写入键 / Set a key.
    fn set(&self, key: &Self::Object, value: &Self::Object) -> Result<(), Self::Error>;
    /// 删除键 / Delete a key.
    fn delete(&self, key: &Self::Object) -> Result<(), Self::Error>;
    /// 创建实时值迭代器 / Create a live values iterator.
    fn values_iterator(&self) -> Result<Self::Object, Self::Error>;
    /// 读取下一个值 / Read the next value.
    fn next(&self, iterator: &Self::Object) -> Result<Option<Self::Object>, Self::Error>;
    /// 按宿主规则比较与判定真值 / Compare and evaluate truth using host rules.
    fn equal(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主格式协议格式化 / Format with the host format protocol.
    fn format(&self, value: &Self::Object) -> Result<String, Self::Error>;
    /// 注册项数量 / Number of registered entries.
    fn len(&self) -> Result<usize, Self::Error>;
    /// 是否为空 / Whether the registry is empty.
    fn is_empty(&self) -> Result<bool, Self::Error> {
        self.len().map(|size| size == 0)
    }
    /// 清空注册项 / Clear registered entries.
    fn clear(&self) -> Result<(), Self::Error>;
}

/// 支持调用宿主全局名称的注册表协议 / Registry protocol with host global lookup.
pub trait RegistryNamespaceProtocol: CuttingPlanRegistryProtocol {
    /// 读取全局名称 / Resolve a global name.
    fn global(&self, namespace: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 调用宿主对象 / Call a host object.
    fn call(
        &self,
        callable: &Self::Object,
        args: &[Self::Object],
    ) -> Result<Self::Object, Self::Error>;
    /// 获取权威字典 / Obtain the authoritative dictionary.
    fn dictionary(&self) -> Self::Object;
    /// 创建整数零 / Create integer zero.
    fn zero(&self) -> Result<Self::Object, Self::Error>;
    /// 保留比较返回对象 / Preserve the comparison result object.
    fn equal_object(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

/// 支持读取公开错误码的注册表协议 / Registry protocol with public error-code lookup.
pub trait RegistryErrorProtocol: CuttingPlanRegistryProtocol {
    /// 读取公开错误构造器 / Resolve a public error constructor.
    fn error_factory(
        &self,
        namespace: &Self::Object,
        name: &str,
    ) -> Result<Self::Object, Self::Error>;
    /// 读取宿主公开错误码 / Resolve the host's public error code.
    fn error_code(&self, namespace: &Self::Object, name: &str)
    -> Result<Self::Object, Self::Error>;
}

/// 通过宿主的长度协议取得数量 / Obtain the size through the host length protocol.
pub fn size<B: RegistryNamespaceProtocol>(
    host: &B,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let len = host.global(namespace, "len")?;
    host.call(&len, &[host.dictionary()])
}

/// 按宿主比较协议判断是否为空 / Check emptiness through host comparison protocols.
pub fn is_empty<B: RegistryNamespaceProtocol>(
    host: &B,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let length = size(host, namespace)?;
    host.equal_object(&length, &host.zero()?)
}

/// 注册原对象并保留重复检查及属性读取顺序 / Register an object preserving lookup order.
pub fn register<B: RegistryErrorProtocol>(
    host: &B,
    plan: &B::Object,
    namespace: &B::Object,
) -> Result<Option<RegistryFailure<B::Object>>, B::Error> {
    let key = host.attr(plan, "plan_key")?;
    let duplicate = host.contains(&key)?;
    drop(key);
    if duplicate {
        let failed_factory = host.error_factory(namespace, "Failed")?;
        let error_factory = host.error_factory(namespace, "Err")?;
        let code = host.error_code(namespace, "ALREADY_EXIST")?;
        let key = host.attr(plan, "plan_key")?;
        let first = host.format(&key)?;
        drop(key);
        let key = host.attr(plan, "plan_key")?;
        let second = host.format(&key)?;
        return Ok(Some(RegistryFailure {
            failed_factory,
            error_factory,
            code,
            message: format!("方案已存在: {first} / Plan already exists: {second}"),
        }));
    }
    let key = host.attr(plan, "plan_key")?;
    host.set(&key, plan)?;
    Ok(None)
}

fn missing<B: RegistryErrorProtocol>(
    host: &B,
    key: &B::Object,
    namespace: &B::Object,
) -> Result<RegistryFailure<B::Object>, B::Error> {
    let failed_factory = host.error_factory(namespace, "Failed")?;
    let error_factory = host.error_factory(namespace, "Err")?;
    let code = host.error_code(namespace, "NOT_FOUND")?;
    let first = host.format(key)?;
    let second = host.format(key)?;
    Ok(RegistryFailure {
        failed_factory,
        error_factory,
        code,
        message: format!("方案未找到: {first} / Plan not found: {second}"),
    })
}

/// 注销方案 / Unregister a plan.
pub fn unregister<B: RegistryErrorProtocol>(
    host: &B,
    key: &B::Object,
    namespace: &B::Object,
) -> Result<Option<RegistryFailure<B::Object>>, B::Error> {
    if !host.contains(key)? {
        return missing(host, key, namespace).map(Some);
    }
    host.delete(key)?;
    Ok(None)
}

/// 查找方案或给出缺失错误 / Look up a plan or return a missing error.
pub fn lookup<B: RegistryErrorProtocol>(
    host: &B,
    key: &B::Object,
    namespace: &B::Object,
) -> RegistryLookup<B::Object, B::Error> {
    match host.get(key)? {
        Some(plan) if !host.is_none(&plan) => Ok(Ok(plan)),
        _ => Ok(Err(missing(host, key, namespace)?)),
    }
}

/// 按注册顺序读取方案 / Read plans in registration order.
pub fn items<B: CuttingPlanRegistryProtocol>(host: &B) -> Result<Vec<B::Object>, B::Error> {
    let iterator = host.values_iterator()?;
    let mut result = Vec::new();
    while let Some(plan) = host.next(&iterator)? {
        result.push(plan);
    }
    Ok(result)
}

/// 按原对象当前材料过滤，并保持实时字典迭代语义 / Filter live plan objects in registry order.
pub fn plans_for_material<B: CuttingPlanRegistryProtocol>(
    host: &B,
    material_key: &B::Object,
) -> Result<Vec<B::Object>, B::Error> {
    let iterator = host.values_iterator()?;
    let mut result = Vec::new();
    while let Some(plan) = next_matching(host, &iterator, material_key)? {
        result.push(plan);
    }
    Ok(result)
}

/// 从实时迭代器查找下一个匹配项 / Find the next match in a live iterator.
pub fn next_matching<B: CuttingPlanRegistryProtocol>(
    host: &B,
    iterator: &B::Object,
    material_key: &B::Object,
) -> Result<Option<B::Object>, B::Error> {
    while let Some(plan) = host.next(iterator)? {
        let material = host.attr(&plan, "material_key")?;
        if host.equal(&material, material_key)? {
            return Ok(Some(plan));
        }
    }
    Ok(None)
}
