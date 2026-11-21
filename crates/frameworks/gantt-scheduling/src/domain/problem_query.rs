//! 公开甘特问题查询 / Queries for public Gantt problems.

use super::problem_index::ProblemEntity;

/// 查询使用的输入集合 / Input collection used by a query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProblemSequence {
    /// 任务 / Tasks.
    Tasks,
    /// 资源 / Resources.
    Resources,
    /// 优先关系 / Precedence relations.
    Relations,
}

/// 查询读取的字段 / Field read by a query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProblemField {
    /// 任务键 / Task key.
    TaskKey,
    /// 资源键 / Resource key.
    ResourceKey,
    /// 前驱任务键 / Predecessor task key.
    Predecessor,
    /// 后继任务键 / Successor task key.
    Successor,
    /// 任务优先级 / Task priority.
    Priority,
}

/// 调用方比较协议 / Caller comparison protocol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProblemComparison {
    /// 相等 / Equal.
    Equal,
    /// 大于等于 / Greater than or equal.
    GreaterOrEqual,
}

/// 优先关系的查询方向 / Direction of a precedence query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProblemDirection {
    /// 查询后继 / Query successors.
    Successors,
    /// 查询前驱 / Query predecessors.
    Predecessors,
}

/// 任务筛选条件 / Task filter criterion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProblemTaskFilter {
    /// 最低优先级 / Minimum priority.
    Priority,
    /// 所需资源 / Required resource.
    Resource,
}

/// 对象、比较和回调协议由调用边界提供 / Object, comparison and callback protocols supplied by the caller.
pub trait ProblemQueryBackend {
    /// 原始对象、字段或参数 / Original object, field or argument.
    type Value: Clone;
    /// 比较或回调返回的原始值 / Original comparison or callback result.
    type Predicate;
    /// 保持惰性的输入迭代器 / Lazy input iterator.
    type Iter: Iterator<Item = Result<Self::Value, Self::Error>>;
    /// 调用方错误 / Caller error.
    type Error;

    /// 按输入顺序迭代 / Iterate in input order.
    fn items(&self, sequence: ProblemSequence) -> Result<Self::Iter, Self::Error>;
    /// 读取原始字段 / Read the original field.
    fn field(&self, item: &Self::Value, field: ProblemField) -> Result<Self::Value, Self::Error>;
    /// 比较字段与参数，保留原始结果 / Compare field and argument without coercion.
    fn compare(
        &self,
        left: &Self::Value,
        right: &Self::Value,
        comparison: ProblemComparison,
    ) -> Result<Self::Predicate, Self::Error>;
    /// 调用任务资源扩展点 / Call the task resource extension point.
    fn requires_resource(
        &self,
        task: &Self::Value,
        resource: &Self::Value,
    ) -> Result<Self::Predicate, Self::Error>;
    /// 按调用方协议计算真值 / Obtain truth using the caller's protocol.
    fn truth(&self, predicate: &Self::Predicate) -> Result<bool, Self::Error>;
    /// 宿主是否先释放筛选中的最后一个任务 / Whether the host drops the last filtered task first.
    fn release_last_before_iterator(&self) -> bool {
        false
    }
    /// 映射生成器主体的错误 / Map errors inside a generator body.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

fn entity_fields(entity: ProblemEntity) -> (ProblemSequence, ProblemField) {
    match entity {
        ProblemEntity::Task => (ProblemSequence::Tasks, ProblemField::TaskKey),
        ProblemEntity::Resource => (ProblemSequence::Resources, ProblemField::ResourceKey),
    }
}

/// 按输入顺序读取原始键 / Read original keys in input order.
pub fn problem_entity_keys<B: ProblemQueryBackend>(
    backend: &B,
    entity: ProblemEntity,
) -> Result<Vec<B::Value>, B::Error> {
    let (sequence, field) = entity_fields(entity);
    let mut result = Vec::new();
    let mut previous = None;
    for item in backend.items(sequence)? {
        let item = previous.insert(item.map_err(|error| backend.generator_body_error(error))?);
        result.push(
            backend
                .field(item, field)
                .map_err(|error| backend.generator_body_error(error))?,
        );
    }
    Ok(result)
}

/// 按关系输入顺序查询前驱或后继键 / Query predecessor or successor keys in relation order.
pub fn problem_relations<B: ProblemQueryBackend>(
    backend: &B,
    direction: ProblemDirection,
    key: &B::Value,
) -> Result<Vec<B::Value>, B::Error> {
    let (filter, output) = match direction {
        ProblemDirection::Successors => (ProblemField::Predecessor, ProblemField::Successor),
        ProblemDirection::Predecessors => (ProblemField::Successor, ProblemField::Predecessor),
    };
    let mut result = Vec::new();
    let mut previous = None;
    for relation in backend.items(ProblemSequence::Relations)? {
        let relation =
            previous.insert(relation.map_err(|error| backend.generator_body_error(error))?);
        let value = backend
            .field(relation, filter)
            .map_err(|error| backend.generator_body_error(error))?;
        let predicate = backend
            .compare(&value, key, ProblemComparison::Equal)
            .map_err(|error| backend.generator_body_error(error))?;
        drop(value);
        let matches = backend
            .truth(&predicate)
            .map_err(|error| backend.generator_body_error(error))?;
        drop(predicate);
        if matches {
            result.push(
                backend
                    .field(relation, output)
                    .map_err(|error| backend.generator_body_error(error))?,
            );
        }
    }
    Ok(result)
}

/// 按优先级或资源筛选原任务对象 / Filter original task objects by priority or resource.
pub fn problem_filter_tasks<B: ProblemQueryBackend>(
    backend: &B,
    filter: ProblemTaskFilter,
    argument: &B::Value,
) -> Result<Vec<B::Value>, B::Error> {
    let mut result = Vec::new();
    let mut previous = None;
    let mut iterator = backend.items(ProblemSequence::Tasks)?;
    for task in iterator.by_ref() {
        let task = previous.insert(task.map_err(|error| backend.generator_body_error(error))?);
        let predicate = match filter {
            ProblemTaskFilter::Priority => {
                let priority = backend
                    .field(task, ProblemField::Priority)
                    .map_err(|error| backend.generator_body_error(error))?;
                backend
                    .compare(&priority, argument, ProblemComparison::GreaterOrEqual)
                    .map_err(|error| backend.generator_body_error(error))?
            }
            ProblemTaskFilter::Resource => backend
                .requires_resource(task, argument)
                .map_err(|error| backend.generator_body_error(error))?,
        };
        let matches = backend
            .truth(&predicate)
            .map_err(|error| backend.generator_body_error(error))?;
        drop(predicate);
        if matches {
            result.push(task.clone());
        }
    }
    if backend.release_last_before_iterator() {
        drop(previous.take());
    }
    drop(iterator);
    Ok(result)
}

/// 使用生成器的比较与短路语义判断成员 / Check membership with generator comparison and short-circuit semantics.
pub fn problem_has_entity<B: ProblemQueryBackend>(
    backend: &B,
    entity: ProblemEntity,
    key: &B::Value,
) -> Result<bool, B::Error> {
    let (sequence, field) = entity_fields(entity);
    let mut previous = None;
    for item in backend.items(sequence)? {
        let item = previous.insert(item.map_err(|error| backend.generator_body_error(error))?);
        let value = backend
            .field(item, field)
            .map_err(|error| backend.generator_body_error(error))?;
        let predicate = backend
            .compare(&value, key, ProblemComparison::Equal)
            .map_err(|error| backend.generator_body_error(error))?;
        drop(value);
        let matches = backend.truth(&predicate)?;
        drop(predicate);
        if matches {
            return Ok(true);
        }
    }
    Ok(false)
}
