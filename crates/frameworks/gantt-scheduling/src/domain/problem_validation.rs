//! 公开甘特问题的兼容校验 / Compatible validation of public Gantt problems.

/// 公开校验的检查顺序 / Ordered checks in the public validation flow.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProblemCheck {
    /// 重复任务键 / Duplicate task key.
    DuplicateTask,
    /// 未知资源引用 / Unknown resource reference.
    ResourceReference,
    /// 非法资源需求 / Invalid resource demand.
    ResourceDemand,
    /// 未知优先关系任务 / Unknown task in a precedence relation.
    Precedence,
}

/// 按旧公开合同报告的首个问题 / First issue under the existing public contract.
#[derive(Clone, Debug, PartialEq)]
pub enum ProblemIssue<T> {
    /// 没有任务 / No tasks.
    NoTasks,
    /// 有具体值的问题 / Issue with its original value.
    Check(ProblemCheck, T),
}

/// 非法需求的任务键、资源键和数值 / Task key, resource key and value of an invalid demand.
pub type ProblemDemandIssue<T> = (T, T, T);

/// 校验流程及调用方重载边界 / Validation flow and caller-override boundary.
pub trait ProblemValidationFlow {
    /// 检查返回的原始值 / Original value returned by a check.
    type Value;
    /// 调用方错误 / Caller error.
    type Error;

    /// 任务集合是否为空 / Whether the task collection is empty.
    fn no_tasks(&self) -> Result<bool, Self::Error>;
    /// 调用对应检查，保留调用方重载 / Call a check, preserving caller overrides.
    fn check(&self, check: ProblemCheck) -> Result<Option<Self::Value>, Self::Error>;
}

/// 按公开合同决定首错 / Decide the first issue in public-contract order.
pub fn validate_problem<B: ProblemValidationFlow>(
    backend: &B,
) -> Result<Option<ProblemIssue<B::Value>>, B::Error> {
    if backend.no_tasks()? {
        return Ok(Some(ProblemIssue::NoTasks));
    }
    for check in [
        ProblemCheck::DuplicateTask,
        ProblemCheck::ResourceReference,
        ProblemCheck::ResourceDemand,
        ProblemCheck::Precedence,
    ] {
        if let Some(value) = backend.check(check)? {
            return Ok(Some(ProblemIssue::Check(check, value)));
        }
    }
    Ok(None)
}

/// 值、集合及回调协议由调用边界实现 / Caller-provided value, set and callback protocols.
pub trait ProblemValidationBackend {
    /// 原始任务、记录或字段值 / Original task, record or field value.
    type Value: Clone;
    /// 任务键或资源键集合 / Set of task or resource keys.
    type Set;
    /// 保持惰性的输入迭代器 / Lazy input iterator.
    type Iter: Iterator<Item = Result<Self::Value, Self::Error>>;
    /// 调用方错误 / Caller error.
    type Error;

    /// 迭代任务 / Iterate tasks.
    fn tasks(&self) -> Result<Self::Iter, Self::Error>;
    /// 迭代优先关系 / Iterate precedence relations.
    fn relations(&self) -> Result<Self::Iter, Self::Error>;
    /// 迭代任务资源需求 / Iterate a task's resource requirements.
    fn requirements(&self, task: &Self::Value) -> Result<Self::Iter, Self::Error>;
    /// 读取任务键 / Read a task key.
    fn task_key(&self, task: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取前驱键 / Read a predecessor key.
    fn predecessor(&self, relation: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取后继键 / Read a successor key.
    fn successor(&self, relation: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 解包单项需求 / Unpack a single requirement.
    fn unpack(&self, pair: &Self::Value) -> Result<(Self::Value, Self::Value), Self::Error>;
    /// 构造空键集合 / Create an empty key set.
    fn empty_set(&self) -> Result<Self::Set, Self::Error>;
    /// 从公开资源键构造集合 / Construct a set from public resource keys.
    fn resource_set(&self) -> Result<Self::Set, Self::Error>;
    /// 从公开任务键构造集合 / Construct a set from public task keys.
    fn task_set(&self) -> Result<Self::Set, Self::Error>;
    /// 按调用方集合协议判断成员 / Test membership using the caller's set protocol.
    fn contains(&self, set: &Self::Set, key: &Self::Value) -> Result<bool, Self::Error>;
    /// 按调用方集合协议加入键 / Insert a key using the caller's set protocol.
    fn insert(&self, set: &Self::Set, key: &Self::Value) -> Result<(), Self::Error>;
    /// 按调用方数值协议判断有限性 / Test finiteness using the caller's numeric protocol.
    fn finite(&self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 按调用方数值协议判断是否小于零 / Test negativity using the caller's numeric protocol.
    fn negative(&self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 调用任务的资源需求扩展点 / Call the task's resource-demand extension point.
    fn demand(&self, task: &Self::Value, key: &Self::Value) -> Result<Self::Value, Self::Error>;
}

/// 查找首个重复任务键 / Find the first duplicate task key.
pub fn duplicate_task_key<B: ProblemValidationBackend>(
    backend: &B,
) -> Result<Option<B::Value>, B::Error> {
    let seen = backend.empty_set()?;
    let mut previous_task = None;
    for task in backend.tasks()? {
        let task = previous_task.insert(task?);
        let key = backend.task_key(task)?;
        let duplicate = backend.contains(&seen, &key)?;
        drop(key);
        if duplicate {
            return backend.task_key(task).map(Some);
        }
        backend.insert(&seen, &backend.task_key(task)?)?;
    }
    Ok(None)
}

/// 查找首个未知资源引用 / Find the first unknown resource reference.
pub fn invalid_resource_reference<B: ProblemValidationBackend>(
    backend: &B,
) -> Result<Option<B::Value>, B::Error> {
    let resources = backend.resource_set()?;
    let mut previous_task = None;
    let mut previous_pair = None;
    for task in backend.tasks()? {
        let task = previous_task.insert(task?);
        for pair in backend.requirements(task)? {
            let pair = pair?;
            let values = backend.unpack(&pair)?;
            drop(pair);
            let (key, _) = previous_pair.insert(values);
            if !backend.contains(&resources, key)? {
                return Ok(Some(key.clone()));
            }
        }
    }
    Ok(None)
}

/// 查找首个非法需求或非有限汇总 / Find the first invalid demand or non-finite aggregate.
pub fn invalid_resource_demand<B: ProblemValidationBackend>(
    backend: &B,
) -> Result<Option<ProblemDemandIssue<B::Value>>, B::Error> {
    let mut previous_task = None;
    let mut previous_seen = None;
    let mut previous_pair = None;
    let mut previous_aggregate = None;
    for task in backend.tasks()? {
        let task = previous_task.insert(task?);
        let seen = previous_seen.insert(backend.empty_set()?);
        for pair in backend.requirements(task)? {
            let pair = pair?;
            let values = backend.unpack(&pair)?;
            drop(pair);
            let (key, amount) = previous_pair.insert(values);
            if !backend.finite(amount)? || backend.negative(amount)? {
                return Ok(Some((backend.task_key(task)?, key.clone(), amount.clone())));
            }
            if backend.contains(seen, key)? {
                continue;
            }
            backend.insert(seen, key)?;
            let aggregate = previous_aggregate.insert(backend.demand(task, key)?);
            if !backend.finite(aggregate)? {
                return Ok(Some((
                    backend.task_key(task)?,
                    key.clone(),
                    aggregate.clone(),
                )));
            }
        }
    }
    Ok(None)
}

/// 查找首个未知的前驱或后继任务 / Find the first unknown predecessor or successor.
pub fn invalid_precedence<B: ProblemValidationBackend>(
    backend: &B,
) -> Result<Option<B::Value>, B::Error> {
    let tasks = backend.task_set()?;
    let mut previous_relation = None;
    for relation in backend.relations()? {
        let relation = previous_relation.insert(relation?);
        let predecessor = backend.predecessor(relation)?;
        let missing_predecessor = !backend.contains(&tasks, &predecessor)?;
        drop(predecessor);
        if missing_predecessor {
            return backend.predecessor(relation).map(Some);
        }
        let successor = backend.successor(relation)?;
        let missing_successor = !backend.contains(&tasks, &successor)?;
        drop(successor);
        if missing_successor {
            return backend.successor(relation).map(Some);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::convert::Infallible;

    struct Flow {
        empty: bool,
        failure: Option<ProblemCheck>,
        calls: RefCell<Vec<ProblemCheck>>,
    }

    impl ProblemValidationFlow for Flow {
        type Value = usize;
        type Error = Infallible;

        fn no_tasks(&self) -> Result<bool, Infallible> {
            Ok(self.empty)
        }

        fn check(&self, check: ProblemCheck) -> Result<Option<usize>, Infallible> {
            self.calls.borrow_mut().push(check);
            Ok((self.failure == Some(check)).then_some(7))
        }
    }

    #[test]
    fn validates_in_order_and_stops_after_the_first_issue() {
        let flow = Flow {
            empty: false,
            failure: Some(ProblemCheck::ResourceDemand),
            calls: RefCell::new(Vec::new()),
        };
        assert_eq!(
            validate_problem(&flow).unwrap(),
            Some(ProblemIssue::Check(ProblemCheck::ResourceDemand, 7))
        );
        assert_eq!(
            *flow.calls.borrow(),
            [
                ProblemCheck::DuplicateTask,
                ProblemCheck::ResourceReference,
                ProblemCheck::ResourceDemand
            ]
        );
        let empty = Flow {
            empty: true,
            failure: None,
            calls: RefCell::new(Vec::new()),
        };
        assert_eq!(
            validate_problem(&empty).unwrap(),
            Some(ProblemIssue::NoTasks)
        );
        assert!(empty.calls.borrow().is_empty());
    }
}
