//! 公开甘特问题的索引与查找 / Indexing and lookup for public Gantt problems.

/// 按输入顺序建立索引的领域对象 / Domain objects indexed in input order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProblemEntity {
    /// 任务 / Task.
    Task,
    /// 资源 / Resource.
    Resource,
}

/// 对象、键和映射协议由调用边界提供 / Object, key and mapping protocols supplied by the caller.
pub trait ProblemIndexBackend {
    /// 输入对象、键或现有索引 / Input object, key or existing index.
    type Value: Clone;
    /// 新建的索引 / Newly constructed index.
    type Index;
    /// 相等比较的原始结果 / Original result of an equality comparison.
    type Comparison;
    /// 保持惰性的输入迭代器 / Lazy input iterator.
    type Iter: Iterator<Item = Result<Self::Value, Self::Error>>;
    /// 调用方错误 / Caller error.
    type Error;

    /// 宿主是否逆序清理局部变量 / Whether host frame locals are cleared in reverse order.
    fn reverse_locals_drop(&self) -> bool;
    /// 按原顺序迭代对象 / Iterate objects in their original order.
    fn items(&self, entity: ProblemEntity) -> Result<Self::Iter, Self::Error>;
    /// 读取原始键 / Read the original key.
    fn key(&self, entity: ProblemEntity, item: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 创建空索引 / Create an empty index.
    fn empty_index(&self) -> Result<Self::Index, Self::Error>;
    /// 仅为未出现的键记录对象 / Record an object only for a previously unseen key.
    fn insert_first(
        &self,
        index: &Self::Index,
        key: &Self::Value,
        item: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 发布完成的索引 / Publish a completed index.
    fn install_index(&self, entity: ProblemEntity, index: &Self::Index) -> Result<(), Self::Error>;
    /// 读取现有索引，缺失或空值表示旧对象 / Read an index; missing or None denotes an old object.
    fn existing_index(&self, entity: ProblemEntity) -> Result<Option<Self::Value>, Self::Error>;
    /// 通过现有索引查询 / Look up through an existing index.
    fn index_get(
        &self,
        index: &Self::Value,
        key: &Self::Value,
    ) -> Result<Option<Self::Value>, Self::Error>;
    /// 比较键并保留原始比较结果 / Compare keys without coercing the result.
    fn compare(
        &self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Comparison, Self::Error>;
    /// 按调用方协议计算真值 / Obtain truth using the caller's protocol.
    fn comparison_truth(&self, comparison: &Self::Comparison) -> Result<bool, Self::Error>;
}

fn build_index<B: ProblemIndexBackend>(
    backend: &B,
    entity: ProblemEntity,
    previous: &mut Option<B::Value>,
) -> Result<B::Index, B::Error> {
    let index = backend.empty_index()?;
    for item in backend.items(entity)? {
        let item = previous.insert(item?);
        let key = backend.key(entity, item)?;
        backend.insert_first(&index, &key, item)?;
    }
    Ok(index)
}

/// 依次建立任务和资源索引，重复键保留首项。
/// Build task and resource indexes in order, keeping the first object for duplicate keys.
pub fn initialize_problem_indices<B: ProblemIndexBackend>(backend: &B) -> Result<(), B::Error> {
    struct PreviousItems<T> {
        reverse: bool,
        task: Option<T>,
        resource: Option<T>,
    }
    impl<T> Drop for PreviousItems<T> {
        fn drop(&mut self) {
            if self.reverse {
                drop(self.resource.take());
                drop(self.task.take());
            } else {
                drop(self.task.take());
                drop(self.resource.take());
            }
        }
    }
    let mut previous = PreviousItems {
        reverse: backend.reverse_locals_drop(),
        task: None,
        resource: None,
    };
    let tasks = build_index(backend, ProblemEntity::Task, &mut previous.task)?;
    backend.install_index(ProblemEntity::Task, &tasks)?;
    let resources = build_index(backend, ProblemEntity::Resource, &mut previous.resource)?;
    backend.install_index(ProblemEntity::Resource, &resources)
}

/// 优先使用已建索引；旧对象没有索引时按输入顺序查找。
/// Use an existing index; scan in input order for old objects without one.
pub fn problem_entity_by_key<B: ProblemIndexBackend>(
    backend: &B,
    entity: ProblemEntity,
    key: &B::Value,
) -> Result<Option<B::Value>, B::Error> {
    if let Some(index) = backend.existing_index(entity)? {
        return backend.index_get(&index, key);
    }
    let mut previous = None;
    for item in backend.items(entity)? {
        let item = previous.insert(item?);
        let item_key = backend.key(entity, item)?;
        let comparison = backend.compare(&item_key, key)?;
        drop(item_key);
        let matches = backend.comparison_truth(&comparison)?;
        drop(comparison);
        if matches {
            return Ok(Some(item.clone()));
        }
    }
    Ok(None)
}
