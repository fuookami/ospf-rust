//! 以宿主映射为唯一存储的约束对象注册表。 /
//! Constraint-object registry backed by one authoritative host mapping.

use super::ConstraintCheckHost;

/// 注册表需要的宿主映射、对象身份及异常协议。 /
/// Host mapping, object identity and error protocols required by the registry.
pub trait ConstraintObjectHost: ConstraintCheckHost {
    /// 可跨调用持有的宿主映射句柄。 / Host mapping handle retained across calls.
    type Stored: Clone;

    /// 持有对象或映射句柄。 / Retain an object or mapping handle.
    fn retain(&self, value: &Self::Object) -> Self::Stored;
    /// 恢复当前调用中的句柄。 / Bind a retained handle to the current call.
    fn bind(&self, value: &Self::Stored) -> Self::Object;
    /// 按宿主哈希与相等协议查询映射。 / Query the mapping with host hash and equality.
    fn index_get(
        &self,
        index: &Self::Stored,
        key: &Self::Object,
    ) -> Result<Option<Self::Object>, Self::Error>;
    /// 按宿主映射赋值协议写入。 / Insert using host mapping assignment semantics.
    fn index_set(
        &self,
        index: &Self::Stored,
        key: &Self::Object,
        value: &Self::Object,
    ) -> Result<(), Self::Error>;
    /// 按宿主映射删除协议取出值。 / Pop using host mapping deletion semantics.
    fn index_pop(
        &self,
        index: &Self::Stored,
        key: &Self::Object,
    ) -> Result<Option<Self::Object>, Self::Error>;
    /// 清空宿主映射。 / Clear the host mapping.
    fn index_clear(&self, index: &Self::Stored) -> Result<(), Self::Error>;
    /// 映射条目数量。 / Number of mapping entries.
    fn index_len(&self, index: &Self::Stored) -> Result<usize, Self::Error>;
    /// 映射是否为空。 / Whether the mapping is empty.
    fn index_is_empty(&self, index: &Self::Stored) -> Result<bool, Self::Error>;
    /// 创建空值。 / Create the host null value.
    fn none(&self) -> Self::Object;
    /// 判断是否为空值。 / Test whether an object is the host null value.
    fn is_none(&self, value: &Self::Object) -> bool;
    /// 创建整数零。 / Create integer zero.
    fn zero(&self) -> Self::Object;
    /// 比较相等并保留原始返回对象。 / Compare equality without coercing its result.
    fn equal_value(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 创建键不存在异常。 / Construct a missing-key exception.
    fn key_error(&self, key: &Self::Object) -> Self::Error;
}

/// 直接使用宿主映射的约束对象注册表。 /
/// Constraint-object registry that uses the host mapping directly.
pub struct ConstraintObjectRegistry<S> {
    index: S,
}

impl<S: Clone> ConstraintObjectRegistry<S> {
    /// 使用宿主映射创建注册表。 / Create a registry over a host mapping.
    pub fn new(index: S) -> Self {
        Self { index }
    }

    /// 返回唯一映射句柄。 / Return the sole mapping handle.
    pub fn index(&self) -> S {
        self.index.clone()
    }

    /// 注册表大小。 / Registry size.
    pub fn len<H>(&self, host: &H) -> Result<usize, H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        host.index_len(&self.index)
    }

    /// 注册表是否为空。 / Whether the registry is empty.
    pub fn is_empty<H>(&self, host: &H) -> Result<bool, H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        host.index_is_empty(&self.index)
    }

    /// 按宿主键协议查询对象。 / Look up an object using the host key protocol.
    pub fn get<H>(&self, host: &H, key: &H::Object) -> Result<Option<H::Object>, H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        host.index_get(&self.index, key)
    }

    /// 按宿主键协议判断是否存在。 / Test membership using the host key protocol.
    pub fn contains<H>(&self, host: &H, key: &H::Object) -> Result<bool, H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        Ok(host.index_get(&self.index, key)?.is_some())
    }

    /// 插入或替换对象，保留宿主映射的再次哈希及重入行为。 /
    /// Insert or replace an object while preserving host assignment, hashing and reentry.
    pub fn set<H>(&self, host: &H, key: &H::Object, value: &H::Object) -> Result<(), H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        host.index_set(&self.index, key, value)
    }

    /// 使用宿主第二次键查找删除对象。 / Remove an object using the host's second key lookup.
    pub fn remove<H>(&self, host: &H, key: &H::Object) -> Result<(), H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        if host.index_pop(&self.index, key)?.is_none() {
            return Err(host.key_error(key));
        }
        Ok(())
    }

    /// 清空唯一宿主映射。 / Clear the sole host mapping.
    pub fn clear<H>(&self, host: &H) -> Result<(), H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        host.index_clear(&self.index)
    }
}

fn failure<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    key: &H::Object,
    duplicate: bool,
) -> Result<H::Object, H::Error> {
    let failed = host.name(namespace, "Failed")?;
    let err = host.name(namespace, "Err")?;
    let errors = host.name(namespace, "Bpp2dErrors")?;
    let not_found = host.attr(&errors, "CONSTRAINT_NOT_FOUND")?;
    let code = host.attr(&not_found, "value")?;
    let message = if duplicate {
        host.join(&[
            host.text("约束键已存在: "),
            host.format(key, "")?,
            host.text(" / Constraint key already exists: "),
            host.format(key, "")?,
        ])?
    } else {
        host.join(&[
            host.text("约束未找到: "),
            host.format(key, "")?,
            host.text(" / Constraint not found: "),
            host.format(key, "")?,
        ])?
    };
    let error = host.call(&err, &[], &[("_code", &code), ("_message", &message)])?;
    host.call(&failed, &[error], &[])
}

/// 按宿主字典语义注册约束。 / Register a constraint with host dictionary semantics.
pub fn register_object_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    registry: &ConstraintObjectRegistry<H::Stored>,
    constraint: &H::Object,
) -> Result<H::Object, H::Error> {
    let key = host.attr(constraint, "constraint_key")?;
    if registry.contains(host, &key)? {
        return failure(host, namespace, &key, true);
    }
    registry.set(host, &key, constraint)?;
    let ok = host.name(namespace, "Ok")?;
    host.call(&ok, &[host.none()], &[])
}

/// 按宿主字典语义注销约束。 / Unregister a constraint with host dictionary semantics.
pub fn unregister_object_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    registry: &ConstraintObjectRegistry<H::Stored>,
    key: &H::Object,
) -> Result<H::Object, H::Error> {
    if !registry.contains(host, key)? {
        return failure(host, namespace, key, false);
    }
    registry.remove(host, key)?;
    let ok = host.name(namespace, "Ok")?;
    host.call(&ok, &[host.none()], &[])
}

/// 查询约束并映射既有结果类型。 / Query a constraint and map the existing result type.
pub fn get_object_or_error_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    registry: &ConstraintObjectRegistry<H::Stored>,
    key: &H::Object,
) -> Result<H::Object, H::Error> {
    let value = registry.get(host, key)?.unwrap_or_else(|| host.none());
    if host.is_none(&value) {
        return failure(host, namespace, key, false);
    }
    let ok = host.name(namespace, "Ok")?;
    host.call(&ok, &[value], &[])
}

/// 通过调用模块的长度函数查询数量。 / Query size through the calling module's length function.
pub fn size_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    registry: &H::Object,
) -> Result<H::Object, H::Error> {
    let len = host.name(namespace, "len")?;
    host.call(&len, &[registry.clone()], &[])
}

/// 按宿主比较协议判断是否为空。 / Test emptiness using the host comparison protocol.
pub fn is_empty_with_host<H: ConstraintObjectHost>(
    host: &H,
    namespace: &H::Object,
    registry: &H::Object,
) -> Result<H::Object, H::Error> {
    let length = size_with_host(host, namespace, registry)?;
    host.equal_value(&length, &host.zero())
}
