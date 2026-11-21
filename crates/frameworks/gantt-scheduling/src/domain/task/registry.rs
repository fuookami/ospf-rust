//! 任务注册表的可扩展状态与操作 / Extensible state and operations for a task registry.

/// Rust 持有的注册表存储 / Registry storage owned by Rust.
#[derive(Debug)]
pub struct TaskRegistry<S> {
    storage: S,
}

impl<S> TaskRegistry<S> {
    /// 使用给定存储创建注册表 / Create a registry with the given storage.
    pub fn new(storage: S) -> Self {
        Self { storage }
    }

    /// 借用注册表存储 / Borrow the registry storage.
    pub fn storage(&self) -> &S {
        &self.storage
    }
}

/// 对象和映射协议由调用边界提供 / Object and mapping protocols supplied by the caller.
pub trait TaskRegistryBackend {
    /// 原任务或键 / Original task or key.
    type Value;
    /// 当前映射的引用 / Reference to the current mapping.
    type Storage;
    /// 保持原始对象的查询快照 / Query snapshot retaining original objects.
    type Snapshot;
    /// 调用方错误 / Caller error.
    type Error;

    /// 宿主是否逆序释放临时对象 / Whether host temporary objects are released in reverse order.
    fn reverse_temporaries_drop(&self) -> bool;
    /// 读取当前映射；调用方可在回调中替换它。 /
    /// Read the current mapping; a callback may replace it.
    fn storage(&self) -> Result<Self::Storage, Self::Error>;
    /// 读取任务键 / Read the task key.
    fn task_key(&self, task: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按映射协议判断成员 / Test membership using the mapping protocol.
    fn contains(&self, storage: &Self::Storage, key: &Self::Value) -> Result<bool, Self::Error>;
    /// 按映射协议写入任务 / Insert a task using the mapping protocol.
    fn insert(
        &self,
        storage: &Self::Storage,
        key: &Self::Value,
        task: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 按映射协议删除任务 / Remove a task using the mapping protocol.
    fn remove(&self, storage: &Self::Storage, key: &Self::Value) -> Result<(), Self::Error>;
    /// 按映射协议读取任务 / Read a task using the mapping protocol.
    fn get(
        &self,
        storage: &Self::Storage,
        key: &Self::Value,
    ) -> Result<Option<Self::Value>, Self::Error>;
    /// 取得任务视图 / Obtain the task view.
    fn tasks(&self, storage: &Self::Storage) -> Result<Self::Value, Self::Error>;
    /// 取得键视图 / Obtain the key view.
    fn keys(&self, storage: &Self::Storage) -> Result<Self::Value, Self::Error>;
    /// 按视图顺序取得快照 / Snapshot values in view order.
    fn snapshot(&self, view: &Self::Value) -> Result<Self::Snapshot, Self::Error>;
    /// 读取映射大小 / Read the mapping size.
    fn size(&self, storage: &Self::Storage) -> Result<usize, Self::Error>;
    /// 清空当前映射 / Clear the current mapping.
    fn clear(&self, storage: &Self::Storage) -> Result<(), Self::Error>;
}

/// 注册任务；重复键返回 false。 / Register a task; return false for a duplicate key.
pub fn register_task<B: TaskRegistryBackend>(
    backend: &B,
    task: &B::Value,
) -> Result<bool, B::Error> {
    let key = backend.task_key(task)?;
    let storage = backend.storage()?;
    let duplicate = backend.contains(&storage, &key);
    if backend.reverse_temporaries_drop() {
        drop(storage);
        drop(key);
    } else {
        drop(key);
        drop(storage);
    }
    if duplicate? {
        return Ok(false);
    }
    let storage = backend.storage()?;
    let key = backend.task_key(task)?;
    let inserted = backend.insert(&storage, &key, task);
    if backend.reverse_temporaries_drop() {
        drop(key);
        drop(storage);
    } else {
        drop(storage);
        drop(key);
    }
    inserted?;
    Ok(true)
}

/// 注销任务；缺失键返回 false。 / Unregister a task; return false for a missing key.
pub fn unregister_task<B: TaskRegistryBackend>(
    backend: &B,
    key: &B::Value,
) -> Result<bool, B::Error> {
    let storage = backend.storage()?;
    let exists = backend.contains(&storage, key)?;
    drop(storage);
    if !exists {
        return Ok(false);
    }
    let storage = backend.storage()?;
    backend.remove(&storage, key)?;
    Ok(true)
}

/// 读取任务；空值与缺失项使用相同的公开语义。 /
/// Read a task; None and an absent entry share the public behavior.
pub fn get_task<B: TaskRegistryBackend>(
    backend: &B,
    key: &B::Value,
) -> Result<Option<B::Value>, B::Error> {
    backend.get(&backend.storage()?, key)
}

/// 按映射顺序读取任务 / Read tasks in mapping order.
pub fn tasks<B: TaskRegistryBackend>(backend: &B) -> Result<B::Snapshot, B::Error> {
    let storage = backend.storage()?;
    let view = backend.tasks(&storage);
    drop(storage);
    backend.snapshot(&view?)
}

/// 按映射顺序读取任务键 / Read task keys in mapping order.
pub fn task_keys<B: TaskRegistryBackend>(backend: &B) -> Result<B::Snapshot, B::Error> {
    let storage = backend.storage()?;
    let view = backend.keys(&storage);
    drop(storage);
    backend.snapshot(&view?)
}

/// 判断任务键是否存在 / Check whether a task key exists.
pub fn contains_task<B: TaskRegistryBackend>(
    backend: &B,
    key: &B::Value,
) -> Result<bool, B::Error> {
    backend.contains(&backend.storage()?, key)
}

/// 返回任务数量 / Return the number of tasks.
pub fn task_count<B: TaskRegistryBackend>(backend: &B) -> Result<usize, B::Error> {
    backend.size(&backend.storage()?)
}

/// 判断注册表是否为空 / Check whether the registry is empty.
pub fn is_empty<B: TaskRegistryBackend>(backend: &B) -> Result<bool, B::Error> {
    Ok(task_count(backend)? == 0)
}

/// 清空任务 / Clear all tasks.
pub fn clear_tasks<B: TaskRegistryBackend>(backend: &B) -> Result<(), B::Error> {
    backend.clear(&backend.storage()?)
}
