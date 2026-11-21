//! 以 Rust 状态保存约束对象并保留宿主键协议。 /
//! Store constraint objects in Rust state while preserving host key protocols.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use super::ConstraintCheckHost;

/// 注册表需要的宿主对象身份、键索引及异常协议。 /
/// Host object identity, key-index and exception protocols required by the registry.
pub trait ConstraintObjectHost: ConstraintCheckHost {
    /// 可跨调用持有的宿主对象句柄。 / Host object handle retained across calls.
    type Stored: Clone;

    /// 持有对象句柄。 / Retain an object handle.
    fn retain(&self, value: &Self::Object) -> Self::Stored;
    /// 恢复当前调用中的对象句柄。 / Bind a retained handle to the current call.
    fn bind(&self, value: &Self::Stored) -> Self::Object;
    /// 创建唯一索引标记。 / Create a unique index token.
    fn token(&self) -> Self::Object;
    /// 返回标记存活期间稳定且唯一的身份，不调用宿主回调。 /
    /// Return the identity unique and stable for the token's lifetime without host callbacks.
    fn token_identity(&self, token: &Self::Object) -> usize;
    /// 判断两个对象是否具有相同身份。 / Test whether two objects have the same identity.
    fn identical(&self, stored: &Self::Stored, value: &Self::Object) -> bool;
    /// 按宿主哈希与相等协议查询索引。 / Query the index with host hash and equality.
    fn index_get(
        &self,
        index: &Self::Stored,
        key: &Self::Object,
    ) -> Result<Option<Self::Object>, Self::Error>;
    /// 按宿主字典设置协议插入标记或取得现有标记。 /
    /// Insert a token or retrieve the existing token using host dictionary semantics.
    fn index_set_default(
        &self,
        index: &Self::Stored,
        key: &Self::Object,
        token: &Self::Object,
    ) -> Result<(bool, Self::Object), Self::Error>;
    /// 按宿主字典删除协议取出标记。 / Pop a token using host dictionary deletion semantics.
    fn index_pop(
        &self,
        index: &Self::Stored,
        key: &Self::Object,
    ) -> Result<Option<Self::Object>, Self::Error>;
    /// 清空宿主键索引。 / Clear the host key index.
    fn index_clear(&self, index: &Self::Stored);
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
    /// 创建索引不变量异常。 / Construct an index-invariant exception.
    fn index_error(&self) -> Self::Error;
}

struct Entry<S> {
    identity: usize,
    key: S,
    value: S,
    token: S,
}

struct RegistryEntries<S> {
    values: Vec<Option<Entry<S>>>,
    positions: HashMap<usize, usize>,
}

impl<S> Default for RegistryEntries<S> {
    fn default() -> Self {
        Self {
            values: Vec::new(),
            positions: HashMap::new(),
        }
    }
}

/// Rust 持有的有序约束对象；宿主索引只保存键和不透明标记。 /
/// Ordered Rust-owned constraint objects; the host index holds only keys and opaque tokens.
pub struct ConstraintObjectRegistry<S> {
    index: S,
    entries: Mutex<RegistryEntries<S>>,
}

impl<S: Clone> ConstraintObjectRegistry<S> {
    /// 使用空的宿主键索引创建注册表。 / Create a registry with an empty host key index.
    pub fn new(index: S) -> Self {
        Self {
            index,
            entries: Mutex::new(RegistryEntries::default()),
        }
    }

    fn entries(&self) -> MutexGuard<'_, RegistryEntries<S>> {
        self.entries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    /// 返回保留的宿主索引句柄。 / Return the retained host index handle.
    pub fn index(&self) -> S {
        self.index.clone()
    }

    /// 注册表大小。 / Registry size.
    pub fn len(&self) -> usize {
        self.entries().positions.len()
    }

    /// 注册表是否为空。 / Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries().positions.is_empty()
    }

    /// 返回垃圾回收需要访问的句柄。 / Return retained handles for garbage-collector traversal.
    pub fn retained_objects(&self) -> Vec<S> {
        let entries = self.entries();
        let mut objects = Vec::with_capacity(1 + entries.positions.len() * 3);
        objects.push(self.index.clone());
        for entry in entries.values.iter().flatten() {
            objects.push(entry.key.clone());
            objects.push(entry.token.clone());
            objects.push(entry.value.clone());
        }
        objects
    }

    /// 按不透明标记取得已注册对象。 / Obtain a registered object by opaque token.
    pub fn value_for_token<H>(&self, host: &H, token: &H::Object) -> Option<H::Object>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        let identity = host.token_identity(token);
        let entries = self.entries();
        let position = entries.positions.get(&identity)?;
        let entry = entries.values.get(*position)?.as_ref()?;
        if host.identical(&entry.token, token) {
            Some(host.bind(&entry.value))
        } else {
            None
        }
    }

    /// 按宿主键协议查询对象。 / Look up an object using the host key protocol.
    pub fn get<H>(&self, host: &H, key: &H::Object) -> Result<Option<H::Object>, H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        match host.index_get(&self.index, key)? {
            Some(token) => self
                .value_for_token(host, &token)
                .map(Some)
                .ok_or_else(|| host.index_error()),
            None => Ok(None),
        }
    }

    /// 按宿主键协议判断是否存在。 / Test membership using the host key protocol.
    pub fn contains<H>(&self, host: &H, key: &H::Object) -> Result<bool, H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        Ok(host.index_get(&self.index, key)?.is_some())
    }

    /// 插入或替换对象，保留宿主字典的再次哈希及重入行为。 /
    /// Insert or replace an object, preserving the host dictionary's second hash and reentry.
    pub fn set<H>(&self, host: &H, key: &H::Object, value: &H::Object) -> Result<(), H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        let token = host.token();
        let (inserted, actual_token) = host.index_set_default(&self.index, key, &token)?;
        let identity = host.token_identity(&actual_token);
        let value = host.retain(value);
        let old = {
            let mut entries = self.entries();
            if inserted {
                let position = entries.values.len();
                entries.values.push(Some(Entry {
                    identity,
                    key: host.retain(key),
                    value,
                    token: host.retain(&actual_token),
                }));
                entries.positions.insert(identity, position);
                None
            } else {
                let position = *entries
                    .positions
                    .get(&identity)
                    .ok_or_else(|| host.index_error())?;
                let entry = entries
                    .values
                    .get_mut(position)
                    .and_then(Option::as_mut)
                    .ok_or_else(|| host.index_error())?;
                if !host.identical(&entry.token, &actual_token) {
                    return Err(host.index_error());
                }
                Some(std::mem::replace(&mut entry.value, value))
            }
        };
        drop(old);
        Ok(())
    }

    /// 根据宿主第二次键查找删除对象。 / Remove an object using the host's second key lookup.
    pub fn remove<H>(&self, host: &H, key: &H::Object) -> Result<(), H::Error>
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        let token = host
            .index_pop(&self.index, key)?
            .ok_or_else(|| host.key_error(key))?;
        let identity = host.token_identity(&token);
        let removed = {
            let mut entries = self.entries();
            let position = *entries
                .positions
                .get(&identity)
                .ok_or_else(|| host.index_error())?;
            if !entries
                .values
                .get(position)
                .and_then(Option::as_ref)
                .is_some_and(|entry| host.identical(&entry.token, &token))
            {
                return Err(host.index_error());
            }
            let RegistryEntries { values, positions } = &mut *entries;
            let removed = values
                .get_mut(position)
                .and_then(Option::take)
                .ok_or_else(|| host.index_error())?;
            positions.remove(&identity);
            // 摊还压缩空槽，避免逐次注销时移动所有后续条目。 /
            // Amortize tombstone compaction instead of shifting every later entry on each removal.
            if values.len() > 64 && positions.len().saturating_mul(2) < values.len() {
                values.retain(Option::is_some);
                for (position, entry) in values.iter().enumerate() {
                    if let Some(entry) = entry {
                        positions.insert(entry.identity, position);
                    }
                }
            }
            removed
        };
        drop(removed);
        Ok(())
    }

    /// 清空对象和索引，允许析构回调重新进入注册表。 /
    /// Clear objects and index while allowing destructor callbacks to reenter the registry.
    pub fn clear<H>(&self, host: &H)
    where
        H: ConstraintObjectHost<Stored = S>,
    {
        let previous = {
            let mut entries = self.entries();
            std::mem::take(&mut *entries)
        };
        host.index_clear(&self.index);
        drop(previous);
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
