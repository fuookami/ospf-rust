//! 任务聚合的可扩展计算与查询 / Extensible task-aggregation calculations and queries.

use std::cell::RefCell;
use std::collections::HashSet;
use std::convert::Infallible;

use ospf_rust_framework::python_sort::{
    PythonSortMode, PythonSortable, python_list_sort, python_list_sort_with_mode,
};

/// 聚合排序和读取使用的任务字段 / Task field used for aggregation ordering and access.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskAggregationField {
    /// 最早开始时间 / Earliest start.
    EarliestStart,
    /// 持续时间 / Duration.
    Duration,
    /// 松弛时间 / Slack.
    Slack,
}

/// 数值、排序和键协议由调用边界提供，领域流程由 Rust 控制。
/// The boundary provides numeric, sorting and key protocols; Rust controls the domain flow.
pub trait TaskAggregationBackend {
    /// 输入任务集合 / Input task sequence.
    type Sequence: ?Sized;
    /// 原任务引用 / Original task reference.
    type Task: Clone;
    /// 数值对象 / Numeric value.
    type Value: Clone;
    /// 任务键对象 / Task key.
    type Key;
    /// 键比较的原始结果 / Original result of a key comparison.
    type KeyComparison;
    /// 原任务键集合 / Existing task-key set.
    type KeySet;
    /// 保持惰性错误和短路行为的迭代器 / Iterator preserving lazy errors and short-circuiting.
    type Iter: Iterator<Item = Result<Self::Task, Self::Error>>;
    /// 协议错误 / Protocol error.
    type Error;

    /// 判断输入是否为空 / Test whether the input is empty.
    fn is_empty(&self, tasks: &Self::Sequence) -> Result<bool, Self::Error>;
    /// 使用调用方的长度协议判断是否为空 / Test emptiness with the caller's length protocol.
    fn length_is_zero(&self, tasks: &Self::Sequence) -> Result<bool, Self::Error>;
    /// 稳定排序 / Stable sort.
    fn sorted(
        &self,
        tasks: &Self::Sequence,
        field: TaskAggregationField,
    ) -> Result<Vec<Self::Task>, Self::Error>;
    /// 读取排序结果首项；空结果由边界映射为对应错误。 /
    /// Read the first sorted task; the boundary maps an empty result to its index error.
    fn first_task(&self, tasks: &[Self::Task]) -> Result<Self::Task, Self::Error>;
    /// 找到最大字段值的首个任务 / Find the first task with the maximum field value.
    fn maximum_task(
        &self,
        tasks: &Self::Sequence,
        field: TaskAggregationField,
    ) -> Result<Self::Task, Self::Error>;
    /// 按输入顺序惰性迭代 / Iterate lazily in input order.
    fn tasks(&self, tasks: &Self::Sequence) -> Result<Self::Iter, Self::Error>;
    /// 读取数值字段 / Read a numeric field.
    fn value(
        &self,
        task: &Self::Task,
        field: TaskAggregationField,
    ) -> Result<Self::Value, Self::Error>;
    /// 读取原始任务键 / Read the original task key.
    fn key(&self, task: &Self::Task) -> Result<Self::Key, Self::Error>;
    /// 构造浮点零 / Construct floating-point zero.
    fn zero(&self) -> Result<Self::Value, Self::Error>;
    /// 按调用方数值协议取最大值 / Take the maximum using the caller's numeric protocol.
    fn maximum(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按调用方数值协议相加 / Add using the caller's numeric protocol.
    fn add(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按调用方数值协议相减 / Subtract using the caller's numeric protocol.
    fn subtract(&self, left: &Self::Value, right: &Self::Value)
    -> Result<Self::Value, Self::Error>;
    /// 比较松弛阈值 / Compare against the slack threshold.
    fn is_critical(&self, slack: &Self::Value) -> Result<bool, Self::Error>;
    /// 新建任务键集合 / Create a task-key set.
    fn empty_key_set(&self) -> Result<Self::KeySet, Self::Error>;
    /// 插入任务键 / Insert a task key.
    fn insert_key(&self, set: &Self::KeySet, key: &Self::Key) -> Result<(), Self::Error>;
    /// 判断任务键是否在集合内 / Check whether a task key is in the set.
    fn contains_key(&self, set: &Self::KeySet, key: &Self::Key) -> Result<bool, Self::Error>;
    /// 比较任务键，保留原始比较结果 / Compare task keys without coercing the result.
    fn compare_keys(
        &self,
        left: &Self::Key,
        right: &Self::Key,
    ) -> Result<Self::KeyComparison, Self::Error>;
    /// 按调用方协议计算比较结果的真值 / Obtain the comparison's truth using the caller's protocol.
    fn comparison_truth(&self, comparison: &Self::KeyComparison) -> Result<bool, Self::Error>;
    /// 比较任务键是否不等 / Compare task keys for inequality.
    fn keys_differ(&self, left: &Self::Key, right: &Self::Key) -> Result<bool, Self::Error>;
    /// 映射生成器主体错误，保留调用方的迭代协议。
    /// Map errors inside a generator body according to the caller's iteration protocol.
    fn generator_body_error(&self, error: Self::Error) -> Self::Error {
        error
    }
}

/// 使用调用方的长度协议判断任务集合是否为空。
/// Test whether the task sequence is empty with the caller's length protocol.
pub fn length_is_zero<B: TaskAggregationBackend>(
    backend: &B,
    tasks: &B::Sequence,
) -> Result<bool, B::Error> {
    backend.length_is_zero(tasks)
}

/// 按最早开始顺序累积持续时间 / Accumulate duration in earliest-start order.
pub fn total_duration<B: TaskAggregationBackend>(
    backend: &B,
    tasks: &B::Sequence,
) -> Result<B::Value, B::Error> {
    if backend.is_empty(tasks)? {
        return backend.zero();
    }
    let ordered = backend.sorted(tasks, TaskAggregationField::EarliestStart)?;
    let mut max_end = backend.zero()?;
    for task in &ordered {
        let start = backend.value(task, TaskAggregationField::EarliestStart)?;
        let start = backend.maximum(&start, &max_end)?;
        let duration = backend.value(task, TaskAggregationField::Duration)?;
        let task_end = backend.add(&start, &duration)?;
        max_end = backend.maximum(&max_end, &task_end)?;
    }
    let first_start = backend.value(
        &backend.first_task(&ordered)?,
        TaskAggregationField::EarliestStart,
    )?;
    backend.subtract(&max_end, &first_start)
}

/// 按松弛阈值选择任务，必要时选择首个最长任务。
/// Select tasks by the slack threshold, or the first longest task when none match.
pub fn critical_path<B: TaskAggregationBackend>(
    backend: &B,
    tasks: &B::Sequence,
) -> Result<Vec<B::Key>, B::Error> {
    if backend.is_empty(tasks)? {
        return Ok(Vec::new());
    }
    let ordered = backend.sorted(tasks, TaskAggregationField::Slack)?;
    let mut result = Vec::new();
    for task in &ordered {
        if backend.is_critical(&backend.value(task, TaskAggregationField::Slack)?)? {
            result.push(backend.key(task)?);
        }
    }
    if result.is_empty() {
        let longest = backend.maximum_task(tasks, TaskAggregationField::Duration)?;
        result.push(backend.key(&longest)?);
    }
    Ok(result)
}

/// 筛除原任务键，保留新批次中的重复任务 / Exclude existing keys but retain duplicates in the new batch.
pub fn added_tasks<B: TaskAggregationBackend>(
    backend: &B,
    existing: &B::Sequence,
    new_tasks: &B::Sequence,
) -> Result<Vec<B::Task>, B::Error> {
    let keys = backend.empty_key_set()?;
    for task in backend.tasks(existing)? {
        backend.insert_key(&keys, &backend.key(&task?)?)?;
    }
    let mut result = Vec::new();
    for task in backend.tasks(new_tasks)? {
        let task = task.map_err(|error| backend.generator_body_error(error))?;
        let key = backend
            .key(&task)
            .map_err(|error| backend.generator_body_error(error))?;
        let present = backend
            .contains_key(&keys, &key)
            .map_err(|error| backend.generator_body_error(error))?;
        if !present {
            result.push(task);
        }
    }
    Ok(result)
}

/// 保留全部原任务并追加新批次中未出现的任务。
/// Retain every existing task and append new-batch tasks whose keys were absent.
pub fn tasks_after_add<B: TaskAggregationBackend>(
    backend: &B,
    existing: &B::Sequence,
    new_tasks: &B::Sequence,
) -> Result<Vec<B::Task>, B::Error> {
    let keys = backend.empty_key_set()?;
    let mut result = Vec::new();
    for task in backend.tasks(existing)? {
        let task = task?;
        backend.insert_key(&keys, &backend.key(&task)?)?;
        result.push(task);
    }
    for task in backend.tasks(new_tasks)? {
        let task = task.map_err(|error| backend.generator_body_error(error))?;
        let key = backend
            .key(&task)
            .map_err(|error| backend.generator_body_error(error))?;
        let present = backend
            .contains_key(&keys, &key)
            .map_err(|error| backend.generator_body_error(error))?;
        if !present {
            result.push(task);
        }
    }
    Ok(result)
}

/// 按不等协议移除所有匹配任务 / Remove matching tasks with the inequality protocol.
pub fn remaining_tasks<B: TaskAggregationBackend>(
    backend: &B,
    tasks: &B::Sequence,
    key: &B::Key,
) -> Result<Vec<B::Task>, B::Error> {
    let mut result = Vec::new();
    for task in backend.tasks(tasks)? {
        let task = task.map_err(|error| backend.generator_body_error(error))?;
        let task_key = backend
            .key(&task)
            .map_err(|error| backend.generator_body_error(error))?;
        let different = backend
            .keys_differ(&task_key, key)
            .map_err(|error| backend.generator_body_error(error))?;
        if different {
            result.push(task);
        }
    }
    Ok(result)
}

/// 按相等协议查找首个任务 / Find the first task using the equality protocol.
pub fn find_task<B: TaskAggregationBackend>(
    backend: &B,
    tasks: &B::Sequence,
    key: &B::Key,
) -> Result<Option<B::Task>, B::Error> {
    let mut previous_task = None;
    for task in backend.tasks(tasks)? {
        let task = previous_task.insert(task?);
        let task_key = backend.key(task)?;
        let comparison = backend.compare_keys(&task_key, key)?;
        drop(task_key);
        if backend.comparison_truth(&comparison)? {
            return Ok(Some(task.clone()));
        }
    }
    Ok(None)
}

/// 按生成器的相等协议判断任务是否存在 / Check task membership with generator equality semantics.
pub fn contains_task<B: TaskAggregationBackend>(
    backend: &B,
    tasks: &B::Sequence,
    key: &B::Key,
) -> Result<bool, B::Error> {
    let mut previous_task = None;
    for task in backend.tasks(tasks)? {
        let task = previous_task.insert(task.map_err(|error| backend.generator_body_error(error))?);
        let task_key = backend
            .key(task)
            .map_err(|error| backend.generator_body_error(error))?;
        let comparison = backend
            .compare_keys(&task_key, key)
            .map_err(|error| backend.generator_body_error(error))?;
        drop(task_key);
        if backend.comparison_truth(&comparison)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 普通数值任务快照 / Ordinary numeric task snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskAggregationRecord {
    /// 任务键 / Task key.
    pub task_key: String,
    /// 最早开始时间 / Earliest start.
    pub earliest_start: f64,
    /// 持续时间 / Duration.
    pub duration: f64,
    /// 松弛时间 / Slack.
    pub slack: f64,
}

impl TaskAggregationRecord {
    fn field(&self, field: TaskAggregationField) -> f64 {
        match field {
            TaskAggregationField::EarliestStart => self.earliest_start,
            TaskAggregationField::Duration => self.duration,
            TaskAggregationField::Slack => self.slack,
        }
    }
}

#[derive(Clone)]
struct SortRecord {
    task: TaskAggregationRecord,
    field: TaskAggregationField,
}

impl PythonSortable for SortRecord {
    fn python_less(&self, other: &Self) -> bool {
        self.task.field(self.field) < other.task.field(other.field)
    }
}

/// 裸值后端的空集合错误 / Empty-sequence error for the bare-value backend.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EmptyTaskAggregation;

/// 字符串键及浮点数的普通任务聚合后端 / Task-aggregation backend for string keys and floating-point values.
#[derive(Clone, Copy, Debug, Default)]
pub struct BareTaskAggregationBackend;

impl TaskAggregationBackend for BareTaskAggregationBackend {
    type Sequence = Vec<TaskAggregationRecord>;
    type Task = TaskAggregationRecord;
    type Value = f64;
    type Key = String;
    type KeyComparison = bool;
    type KeySet = RefCell<HashSet<String>>;
    type Iter = std::vec::IntoIter<Result<Self::Task, Self::Error>>;
    type Error = EmptyTaskAggregation;

    fn is_empty(&self, tasks: &Self::Sequence) -> Result<bool, Self::Error> {
        Ok(tasks.is_empty())
    }

    fn length_is_zero(&self, tasks: &Self::Sequence) -> Result<bool, Self::Error> {
        Ok(tasks.is_empty())
    }

    fn sorted(
        &self,
        tasks: &Self::Sequence,
        field: TaskAggregationField,
    ) -> Result<Vec<Self::Task>, Self::Error> {
        let mut ordered: Vec<_> = tasks
            .iter()
            .cloned()
            .map(|task| SortRecord { task, field })
            .collect();
        python_list_sort(&mut ordered);
        Ok(ordered.into_iter().map(|item| item.task).collect())
    }

    fn first_task(&self, tasks: &[Self::Task]) -> Result<Self::Task, Self::Error> {
        tasks.first().cloned().ok_or(EmptyTaskAggregation)
    }

    fn maximum_task(
        &self,
        tasks: &Self::Sequence,
        field: TaskAggregationField,
    ) -> Result<Self::Task, Self::Error> {
        let mut iter = tasks.iter();
        let mut selected = iter.next().ok_or(EmptyTaskAggregation)?;
        for task in iter {
            if task.field(field) > selected.field(field) {
                selected = task;
            }
        }
        Ok(selected.clone())
    }

    fn tasks(&self, tasks: &Self::Sequence) -> Result<Self::Iter, Self::Error> {
        Ok(tasks
            .iter()
            .cloned()
            .map(Ok)
            .collect::<Vec<_>>()
            .into_iter())
    }

    fn value(
        &self,
        task: &Self::Task,
        field: TaskAggregationField,
    ) -> Result<Self::Value, Self::Error> {
        Ok(task.field(field))
    }

    fn key(&self, task: &Self::Task) -> Result<Self::Key, Self::Error> {
        Ok(task.task_key.clone())
    }

    fn zero(&self) -> Result<Self::Value, Self::Error> {
        Ok(0.0)
    }

    fn maximum(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error> {
        Ok(if right > left { *right } else { *left })
    }

    fn add(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error> {
        Ok(left + right)
    }

    fn subtract(
        &self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error> {
        Ok(left - right)
    }

    fn is_critical(&self, slack: &Self::Value) -> Result<bool, Self::Error> {
        Ok(*slack <= 1e-9)
    }

    fn empty_key_set(&self) -> Result<Self::KeySet, Self::Error> {
        Ok(RefCell::new(HashSet::new()))
    }

    fn insert_key(&self, set: &Self::KeySet, key: &Self::Key) -> Result<(), Self::Error> {
        set.borrow_mut().insert(key.clone());
        Ok(())
    }

    fn contains_key(&self, set: &Self::KeySet, key: &Self::Key) -> Result<bool, Self::Error> {
        Ok(set.borrow().contains(key))
    }

    fn compare_keys(&self, left: &Self::Key, right: &Self::Key) -> Result<bool, Self::Error> {
        Ok(left == right)
    }

    fn comparison_truth(&self, comparison: &bool) -> Result<bool, Self::Error> {
        Ok(*comparison)
    }

    fn keys_differ(&self, left: &Self::Key, right: &Self::Key) -> Result<bool, Self::Error> {
        Ok(left != right)
    }
}

/// 标准浮点任务聚合记录 / Standard floating-point task-aggregation record.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskAggregationFloatRecord {
    /// 原任务位置 / Original task position.
    pub index: usize,
    /// 最早开始时间 / Earliest start.
    pub earliest_start: f64,
    /// 持续时间 / Duration.
    pub duration: f64,
    /// 松弛时间 / Slack.
    pub slack: f64,
}

impl TaskAggregationFloatRecord {
    fn field(&self, field: TaskAggregationField) -> f64 {
        match field {
            TaskAggregationField::EarliestStart => self.earliest_start,
            TaskAggregationField::Duration => self.duration,
            TaskAggregationField::Slack => self.slack,
        }
    }
}

#[derive(Clone)]
struct FloatSortRecord {
    task: TaskAggregationFloatRecord,
    field: TaskAggregationField,
}

impl PythonSortable for FloatSortRecord {
    fn python_less(&self, other: &Self) -> bool {
        self.task.field(self.field) < other.task.field(other.field)
    }
}

#[derive(Clone, Copy)]
struct FloatIndexBackend {
    zero: f64,
    sort_mode: PythonSortMode,
}

impl TaskAggregationBackend for FloatIndexBackend {
    type Sequence = [TaskAggregationFloatRecord];
    type Task = TaskAggregationFloatRecord;
    type Value = f64;
    type Key = usize;
    type KeyComparison = bool;
    type KeySet = RefCell<HashSet<usize>>;
    type Iter = std::vec::IntoIter<Result<Self::Task, Self::Error>>;
    type Error = Infallible;

    fn is_empty(&self, tasks: &Self::Sequence) -> Result<bool, Self::Error> {
        Ok(tasks.is_empty())
    }

    fn length_is_zero(&self, tasks: &Self::Sequence) -> Result<bool, Self::Error> {
        Ok(tasks.is_empty())
    }

    fn sorted(
        &self,
        tasks: &Self::Sequence,
        field: TaskAggregationField,
    ) -> Result<Vec<Self::Task>, Self::Error> {
        let mut ordered: Vec<_> = tasks
            .iter()
            .cloned()
            .map(|task| FloatSortRecord { task, field })
            .collect();
        python_list_sort_with_mode(&mut ordered, self.sort_mode);
        Ok(ordered.into_iter().map(|item| item.task).collect())
    }

    fn first_task(&self, tasks: &[Self::Task]) -> Result<Self::Task, Self::Error> {
        Ok(tasks[0].clone())
    }

    fn maximum_task(
        &self,
        tasks: &Self::Sequence,
        field: TaskAggregationField,
    ) -> Result<Self::Task, Self::Error> {
        let mut selected = &tasks[0];
        for task in &tasks[1..] {
            if task.field(field) > selected.field(field) {
                selected = task;
            }
        }
        Ok(selected.clone())
    }

    fn tasks(&self, tasks: &Self::Sequence) -> Result<Self::Iter, Self::Error> {
        Ok(tasks
            .iter()
            .cloned()
            .map(Ok)
            .collect::<Vec<_>>()
            .into_iter())
    }

    fn value(
        &self,
        task: &Self::Task,
        field: TaskAggregationField,
    ) -> Result<Self::Value, Self::Error> {
        Ok(task.field(field))
    }

    fn key(&self, task: &Self::Task) -> Result<Self::Key, Self::Error> {
        Ok(task.index)
    }

    fn zero(&self) -> Result<Self::Value, Self::Error> {
        Ok(self.zero)
    }

    fn maximum(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error> {
        Ok(if right > left { *right } else { *left })
    }

    fn add(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error> {
        Ok(left + right)
    }

    fn subtract(
        &self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Value, Self::Error> {
        Ok(left - right)
    }

    fn is_critical(&self, slack: &Self::Value) -> Result<bool, Self::Error> {
        Ok(*slack <= 1e-9)
    }

    fn empty_key_set(&self) -> Result<Self::KeySet, Self::Error> {
        Ok(RefCell::new(HashSet::new()))
    }

    fn insert_key(&self, set: &Self::KeySet, key: &Self::Key) -> Result<(), Self::Error> {
        set.borrow_mut().insert(*key);
        Ok(())
    }

    fn contains_key(&self, set: &Self::KeySet, key: &Self::Key) -> Result<bool, Self::Error> {
        Ok(set.borrow().contains(key))
    }

    fn compare_keys(&self, left: &Self::Key, right: &Self::Key) -> Result<bool, Self::Error> {
        Ok(left == right)
    }

    fn comparison_truth(&self, comparison: &bool) -> Result<bool, Self::Error> {
        Ok(*comparison)
    }

    fn keys_differ(&self, left: &Self::Key, right: &Self::Key) -> Result<bool, Self::Error> {
        Ok(left != right)
    }
}

/// 使用共享领域流程计算标准浮点任务的总时长。 /
/// Compute standard floating-point task duration through the shared domain flow.
pub fn total_duration_floats(
    tasks: &[TaskAggregationFloatRecord],
    zero: f64,
    sort_mode: PythonSortMode,
) -> f64 {
    total_duration(&FloatIndexBackend { zero, sort_mode }, tasks)
        .expect("floating-point task aggregation is infallible")
}

/// 使用共享领域流程选择标准浮点任务的关键路径原索引。 /
/// Select original critical-path indices through the shared floating-point domain flow.
pub fn critical_path_float_indices(
    tasks: &[TaskAggregationFloatRecord],
    sort_mode: PythonSortMode,
) -> Vec<usize> {
    critical_path(
        &FloatIndexBackend {
            zero: 0.0,
            sort_mode,
        },
        tasks,
    )
    .expect("floating-point task aggregation is infallible")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(key: &str, start: f64, duration: f64, slack: f64) -> TaskAggregationRecord {
        TaskAggregationRecord {
            task_key: key.into(),
            earliest_start: start,
            duration,
            slack,
        }
    }

    #[test]
    fn computes_duration_and_slack_path_without_a_dependency_graph() {
        let tasks = vec![
            record("late", 5.0, 3.0, 0.0),
            record("first", 0.0, 5.0, 1.0),
        ];
        let backend = BareTaskAggregationBackend;
        assert_eq!(total_duration(&backend, &tasks).unwrap(), 8.0);
        assert_eq!(critical_path(&backend, &tasks).unwrap(), vec!["late"]);
        assert_eq!(total_duration(&backend, &vec![]).unwrap(), 0.0);
        assert!(length_is_zero(&backend, &vec![]).unwrap());
        assert!(!length_is_zero(&backend, &tasks).unwrap());
    }

    #[test]
    fn retains_batch_duplicates_and_first_longest_fallback() {
        let backend = BareTaskAggregationBackend;
        let existing = vec![record("old", 0.0, 1.0, 1.0)];
        let new_tasks = vec![
            record("old", 0.0, 4.0, 1.0),
            record("new", 0.0, 3.0, 1.0),
            record("new", 0.0, 3.0, 1.0),
        ];
        let added = added_tasks(&backend, &existing, &new_tasks).unwrap();
        let merged = tasks_after_add(&backend, &existing, &new_tasks).unwrap();
        assert_eq!(added.len(), 2);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].task_key, "old");
        assert_eq!(merged[1].task_key, "new");
        assert_eq!(merged[2].task_key, "new");
        assert_eq!(merged[0], existing[0]);
        assert_eq!(merged[1], merged[2]);
        assert_eq!(critical_path(&backend, &added).unwrap(), vec!["new"]);
        assert_eq!(
            remaining_tasks(&backend, &added, &"new".into())
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            find_task(&backend, &added, &"new".into()).unwrap(),
            Some(added[0].clone())
        );
        assert!(contains_task(&backend, &added, &"new".into()).unwrap());
        assert!(!contains_task(&backend, &added, &"missing".into()).unwrap());
    }

    #[test]
    fn bare_sort_matches_python_for_unordered_float_keys() {
        let values = [3.0, f64::NAN, -1.0, 1.0, f64::NAN, 0.0, -2.0, -0.0];
        let tasks = values
            .into_iter()
            .enumerate()
            .map(|(index, start)| record(&index.to_string(), start, 1.0, 1.0))
            .collect();
        let sorted = BareTaskAggregationBackend
            .sorted(&tasks, TaskAggregationField::EarliestStart)
            .unwrap();
        assert_eq!(
            sorted
                .iter()
                .map(|task| task.task_key.as_str())
                .collect::<Vec<_>>(),
            vec!["6", "0", "1", "2", "3", "4", "5", "7"],
        );
    }

    #[test]
    fn float_records_reuse_duration_and_critical_path_control_flow() {
        let tasks = vec![
            TaskAggregationFloatRecord {
                index: 7,
                earliest_start: 5.0,
                duration: 3.0,
                slack: 0.0,
            },
            TaskAggregationFloatRecord {
                index: 2,
                earliest_start: 0.0,
                duration: 5.0,
                slack: 1.0,
            },
        ];

        assert_eq!(
            total_duration_floats(&tasks, 0.0, PythonSortMode::Cpython315),
            8.0
        );
        assert_eq!(
            critical_path_float_indices(&tasks, PythonSortMode::Cpython315),
            vec![7]
        );
        assert_eq!(
            critical_path_float_indices(&[], PythonSortMode::Cpython315),
            Vec::<usize>::new()
        );
    }
}
