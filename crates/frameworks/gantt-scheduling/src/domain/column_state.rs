//! Task/Bunch 列状态与原子更新。 / Task/Bunch column state and atomic updates.

use std::collections::{HashMap, HashSet};

use crate::domain::bunch_compilation::BunchCompilationColumn;
use crate::domain::task_compilation::TaskCompilationColumn;

/// 列状态更新失败。 / Column-state update failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GanttColumnStateError {
    /// 输入中有重复任务列键。 / Duplicate task-column key in the input.
    #[error("任务列键重复 / Duplicate task-column key: {0}")]
    DuplicateTaskKey(String),
    /// 任务列已经存在。 / The task column already exists.
    #[error("任务列已存在 / Task column already exists")]
    ExistingTaskKey,
    /// 输入中有重复束列键。 / Duplicate bunch-column key in the input.
    #[error("束列键重复 / Duplicate bunch-column key: {0}")]
    DuplicateBunchKey(String),
    /// 束列已经存在。 / The bunch column already exists.
    #[error("束列已存在 / Bunch column already exists")]
    ExistingBunchKey,
    /// 列状态在预览后改变，或版本已耗尽。 / Column state changed after preview, or its revision is exhausted.
    #[error("列状态已改变或版本已耗尽 / Column state changed or revision exhausted")]
    RevisionChanged,
    /// 提交结果与已建模的候选列不同。 / Committed columns differ from the modeled candidate.
    #[error("候选列在建模后改变 / Candidate columns changed after model construction")]
    CandidateChanged,
}

fn require_revision(current: u64, expected: u64) -> Result<(), GanttColumnStateError> {
    if current == expected && current != u64::MAX {
        Ok(())
    } else {
        Err(GanttColumnStateError::RevisionChanged)
    }
}

fn task_columns_match(left: &[TaskCompilationColumn], right: &[TaskCompilationColumn]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            left.column_key == right.column_key
                && left.cost.to_bits() == right.cost.to_bits()
                && left.reduced_cost.to_bits() == right.reduced_cost.to_bits()
                && left.task_assignments.len() == right.task_assignments.len()
                && left
                    .task_assignments
                    .iter()
                    .zip(&right.task_assignments)
                    .all(|(left, right)| {
                        left.0 == right.0
                            && left.1 == right.1
                            && left.2.to_bits() == right.2.to_bits()
                    })
        })
}

fn bunch_columns_match(left: &[BunchCompilationColumn], right: &[BunchCompilationColumn]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            left.bunch_key == right.bunch_key
                && left.resource_key == right.resource_key
                && left.cost.to_bits() == right.cost.to_bits()
                && left.reduced_cost.to_bits() == right.reduced_cost.to_bits()
                && left.task_assignments.len() == right.task_assignments.len()
                && left
                    .task_assignments
                    .iter()
                    .zip(&right.task_assignments)
                    .all(|(left, right)| left.0 == right.0 && left.1.to_bits() == right.1.to_bits())
        })
}

trait ColumnKey {
    fn key(&self) -> &str;
    fn duplicate(key: &str) -> GanttColumnStateError;
    fn existing() -> GanttColumnStateError;
}

impl ColumnKey for TaskCompilationColumn {
    fn key(&self) -> &str {
        &self.column_key
    }

    fn duplicate(key: &str) -> GanttColumnStateError {
        GanttColumnStateError::DuplicateTaskKey(key.into())
    }

    fn existing() -> GanttColumnStateError {
        GanttColumnStateError::ExistingTaskKey
    }
}

impl ColumnKey for BunchCompilationColumn {
    fn key(&self) -> &str {
        &self.bunch_key
    }

    fn duplicate(key: &str) -> GanttColumnStateError {
        GanttColumnStateError::DuplicateBunchKey(key.into())
    }

    fn existing() -> GanttColumnStateError {
        GanttColumnStateError::ExistingBunchKey
    }
}

fn validate_unique<T: ColumnKey>(columns: &[T]) -> Result<(), GanttColumnStateError> {
    let mut keys = HashSet::new();
    for column in columns {
        if !keys.insert(column.key()) {
            return Err(T::duplicate(column.key()));
        }
    }
    Ok(())
}

fn validate_add<T: ColumnKey>(active: &[T], new: &[T]) -> Result<(), GanttColumnStateError> {
    validate_unique(new)?;
    if active
        .iter()
        .any(|existing| new.iter().any(|column| column.key() == existing.key()))
    {
        return Err(T::existing());
    }
    Ok(())
}

fn remaining<T: ColumnKey + Clone>(active: &[T], keys: &[String]) -> Vec<T> {
    let removed: HashSet<&str> = keys.iter().map(String::as_str).collect();
    active
        .iter()
        .filter(|column| !removed.contains(column.key()))
        .cloned()
        .collect()
}

pub(crate) fn merge_task_columns(
    columns: impl IntoIterator<Item = TaskCompilationColumn>,
) -> Vec<TaskCompilationColumn> {
    let mut positions = HashMap::new();
    let mut merged = Vec::new();
    for column in columns {
        if let Some(&position) = positions.get(&column.column_key) {
            merged[position] = column;
        } else {
            positions.insert(column.column_key.clone(), merged.len());
            merged.push(column);
        }
    }
    merged
}

/// 持有任务活跃列和固定窗口列。 / Own active task columns and fixed-window columns.
#[derive(Debug, Clone, Default)]
pub struct BareTaskColumnState {
    active: Vec<TaskCompilationColumn>,
    window: Vec<TaskCompilationColumn>,
    revision: u64,
}

impl BareTaskColumnState {
    /// 读取列状态版本。 / Read the column-state revision.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 读取活跃列。 / Read active columns.
    pub fn active_columns(&self) -> &[TaskCompilationColumn] {
        &self.active
    }

    /// 读取窗口列。 / Read window columns.
    pub fn window_columns(&self) -> &[TaskCompilationColumn] {
        &self.window
    }

    /// 仅在指定版本上恢复事务快照。 / Restore a transaction snapshot only at the expected revision.
    pub fn rollback(
        &mut self,
        snapshot: &Self,
        expected_revision: u64,
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected_revision)?;
        *self = snapshot.clone();
        Ok(())
    }

    /// 原子替换列状态。 / Atomically replace column state.
    pub fn replace(
        &mut self,
        active: Vec<TaskCompilationColumn>,
        window: Option<Vec<TaskCompilationColumn>>,
    ) -> Result<(), GanttColumnStateError> {
        validate_unique(&active)?;
        self.window = window.unwrap_or_else(|| active.clone());
        self.active = active;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    /// 预览加列结果且不改变状态。 / Preview an add without mutating state.
    pub fn candidate_add(
        &self,
        new: Vec<TaskCompilationColumn>,
    ) -> Result<(Vec<TaskCompilationColumn>, Vec<TaskCompilationColumn>), GanttColumnStateError>
    {
        validate_add(&self.active, &new)?;
        let active: Vec<_> = self.active.iter().cloned().chain(new).collect();
        let window = merge_task_columns(self.window.iter().cloned().chain(active.iter().cloned()));
        Ok((active, window))
    }

    /// 原子提交加列。 / Atomically commit an add.
    pub fn commit_add(
        &mut self,
        new: Vec<TaskCompilationColumn>,
    ) -> Result<(), GanttColumnStateError> {
        let (active, window) = self.candidate_add(new)?;
        self.active = active;
        self.window = window;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    /// 仅当版本未改变时提交加列。 / Commit an addition only if the revision is unchanged.
    pub fn commit_add_if_revision(
        &mut self,
        new: Vec<TaskCompilationColumn>,
        expected: u64,
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected)?;
        self.commit_add(new)
    }

    /// 仅提交与已建模快照一致的加列。 / Commit an addition only if it matches the modeled snapshot.
    pub fn commit_add_if_matching(
        &mut self,
        new: Vec<TaskCompilationColumn>,
        expected: u64,
        active: &[TaskCompilationColumn],
        window: &[TaskCompilationColumn],
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected)?;
        let (candidate_active, candidate_window) = self.candidate_add(new)?;
        if !task_columns_match(&candidate_active, active)
            || !task_columns_match(&candidate_window, window)
        {
            return Err(GanttColumnStateError::CandidateChanged);
        }
        self.active = candidate_active;
        self.window = candidate_window;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    /// 预览删列结果且保留原有窗口。 / Preview removal while retaining existing windows.
    pub fn candidate_remove(
        &self,
        keys: &[String],
    ) -> (Vec<TaskCompilationColumn>, Vec<TaskCompilationColumn>) {
        let active = remaining(&self.active, keys);
        let window = if self.window.is_empty() {
            active.clone()
        } else {
            self.window.clone()
        };
        (active, window)
    }

    /// 原子提交删列。 / Atomically commit removal.
    pub fn commit_remove(&mut self, keys: &[String]) {
        let (active, window) = self.candidate_remove(keys);
        self.active = active;
        self.window = window;
        self.revision = self.revision.saturating_add(1);
    }

    /// 仅当版本未改变时提交删列。 / Commit a removal only if the revision is unchanged.
    pub fn commit_remove_if_revision(
        &mut self,
        keys: &[String],
        expected: u64,
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected)?;
        self.commit_remove(keys);
        Ok(())
    }

    /// 仅提交与已建模快照一致的删列。 / Commit a removal only if it matches the modeled snapshot.
    pub fn commit_remove_if_matching(
        &mut self,
        keys: &[String],
        expected: u64,
        active: &[TaskCompilationColumn],
        window: &[TaskCompilationColumn],
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected)?;
        let (candidate_active, candidate_window) = self.candidate_remove(keys);
        if !task_columns_match(&candidate_active, active)
            || !task_columns_match(&candidate_window, window)
        {
            return Err(GanttColumnStateError::CandidateChanged);
        }
        self.active = candidate_active;
        self.window = candidate_window;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }
}

/// 持有束活跃列。 / Own active bunch columns.
#[derive(Debug, Clone, Default)]
pub struct BareBunchColumnState {
    active: Vec<BunchCompilationColumn>,
    revision: u64,
}

impl BareBunchColumnState {
    /// 读取列状态版本。 / Read the column-state revision.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 读取活跃列。 / Read active columns.
    pub fn active_columns(&self) -> &[BunchCompilationColumn] {
        &self.active
    }

    /// 仅在指定版本上恢复事务快照。 / Restore a transaction snapshot only at the expected revision.
    pub fn rollback(
        &mut self,
        snapshot: &Self,
        expected_revision: u64,
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected_revision)?;
        *self = snapshot.clone();
        Ok(())
    }

    /// 原子替换活跃列。 / Atomically replace active columns.
    pub fn replace(
        &mut self,
        active: Vec<BunchCompilationColumn>,
    ) -> Result<(), GanttColumnStateError> {
        validate_unique(&active)?;
        self.active = active;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    /// 预览加列结果且不改变状态。 / Preview an add without mutating state.
    pub fn candidate_add(
        &self,
        new: Vec<BunchCompilationColumn>,
    ) -> Result<Vec<BunchCompilationColumn>, GanttColumnStateError> {
        validate_add(&self.active, &new)?;
        Ok(self.active.iter().cloned().chain(new).collect())
    }

    /// 原子提交加列。 / Atomically commit an add.
    pub fn commit_add(
        &mut self,
        new: Vec<BunchCompilationColumn>,
    ) -> Result<(), GanttColumnStateError> {
        validate_add(&self.active, &new)?;
        self.active.extend(new);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    /// 仅当版本未改变时提交加列。 / Commit an addition only if the revision is unchanged.
    pub fn commit_add_if_revision(
        &mut self,
        new: Vec<BunchCompilationColumn>,
        expected: u64,
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected)?;
        self.commit_add(new)
    }

    /// 仅提交与已建模快照一致的加列。 / Commit an addition only if it matches the modeled snapshot.
    pub fn commit_add_if_matching(
        &mut self,
        new: Vec<BunchCompilationColumn>,
        expected: u64,
        active: &[BunchCompilationColumn],
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected)?;
        let candidate = self.candidate_add(new)?;
        if !bunch_columns_match(&candidate, active) {
            return Err(GanttColumnStateError::CandidateChanged);
        }
        self.active = candidate;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    /// 预览删列结果且不改变状态。 / Preview removal without mutating state.
    pub fn candidate_remove(&self, keys: &[String]) -> Vec<BunchCompilationColumn> {
        remaining(&self.active, keys)
    }

    /// 原子提交删列。 / Atomically commit removal.
    pub fn commit_remove(&mut self, keys: &[String]) {
        let removed: HashSet<&str> = keys.iter().map(String::as_str).collect();
        self.active.retain(|column| !removed.contains(column.key()));
        self.revision = self.revision.saturating_add(1);
    }

    /// 仅当版本未改变时提交删列。 / Commit a removal only if the revision is unchanged.
    pub fn commit_remove_if_revision(
        &mut self,
        keys: &[String],
        expected: u64,
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected)?;
        self.commit_remove(keys);
        Ok(())
    }

    /// 仅提交与已建模快照一致的删列。 / Commit a removal only if it matches the modeled snapshot.
    pub fn commit_remove_if_matching(
        &mut self,
        keys: &[String],
        expected: u64,
        active: &[BunchCompilationColumn],
    ) -> Result<(), GanttColumnStateError> {
        require_revision(self.revision, expected)?;
        let candidate = self.candidate_remove(keys);
        if !bunch_columns_match(&candidate, active) {
            return Err(GanttColumnStateError::CandidateChanged);
        }
        self.active = candidate;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(key: &str, cost: f64) -> TaskCompilationColumn {
        TaskCompilationColumn {
            column_key: key.into(),
            task_assignments: Vec::new(),
            cost,
            reduced_cost: 0.0,
        }
    }

    fn bunch(key: &str) -> BunchCompilationColumn {
        BunchCompilationColumn {
            bunch_key: key.into(),
            task_assignments: Vec::new(),
            resource_key: "r".into(),
            cost: 1.0,
            reduced_cost: 0.0,
        }
    }

    #[test]
    fn task_windows_preserve_first_position_and_latest_value() {
        let mut state = BareTaskColumnState::default();
        state
            .replace(
                vec![task("a", 1.0), task("b", 2.0)],
                Some(vec![task("a", 9.0), task("old", 7.0)]),
            )
            .unwrap();
        let (active, window) = state.candidate_add(vec![task("c", 3.0)]).unwrap();
        assert_eq!(
            window,
            vec![
                task("a", 1.0),
                task("old", 7.0),
                task("b", 2.0),
                task("c", 3.0)
            ]
        );
        assert_eq!(state.active_columns().len(), 2);
        state.commit_add(vec![task("c", 3.0)]).unwrap();
        assert_eq!(state.active_columns(), active);
        state.commit_remove(&["a".into()]);
        assert_eq!(state.active_columns(), &[task("b", 2.0), task("c", 3.0)]);
        assert_eq!(state.window_columns(), window);
    }

    #[test]
    fn task_and_bunch_errors_do_not_change_active_state() {
        let mut task_state = BareTaskColumnState::default();
        task_state.replace(vec![task("a", 1.0)], None).unwrap();
        assert_eq!(
            task_state.commit_add(vec![task("b", 1.0), task("b", 2.0)]),
            Err(GanttColumnStateError::DuplicateTaskKey("b".into()))
        );
        assert_eq!(
            task_state.commit_add(vec![task("a", 3.0)]),
            Err(GanttColumnStateError::ExistingTaskKey)
        );
        assert_eq!(task_state.active_columns(), &[task("a", 1.0)]);

        let mut bunch_state = BareBunchColumnState::default();
        bunch_state.replace(vec![bunch("a")]).unwrap();
        assert_eq!(
            bunch_state.commit_add(vec![bunch("b"), bunch("b")]),
            Err(GanttColumnStateError::DuplicateBunchKey("b".into()))
        );
        assert_eq!(
            bunch_state.commit_add(vec![bunch("a")]),
            Err(GanttColumnStateError::ExistingBunchKey)
        );
        assert_eq!(bunch_state.active_columns(), &[bunch("a")]);
        bunch_state.commit_add(vec![bunch("b")]).unwrap();
        bunch_state.commit_remove(&["a".into(), "missing".into()]);
        assert_eq!(bunch_state.active_columns(), &[bunch("b")]);
    }

    #[test]
    fn task_removal_from_empty_window_uses_remaining_columns() {
        let mut state = BareTaskColumnState::default();
        state
            .replace(vec![task("a", 1.0), task("b", 2.0)], Some(Vec::new()))
            .unwrap();
        let expected = vec![task("b", 2.0)];
        assert_eq!(
            state.candidate_remove(&["a".into()]),
            (expected.clone(), expected.clone())
        );
        assert!(state.window_columns().is_empty());
        state.commit_remove(&["a".into()]);
        assert_eq!(state.active_columns(), expected);
        assert_eq!(state.window_columns(), expected);
    }

    #[test]
    fn revision_guard_rejects_stale_updates_and_preserves_columns() {
        let mut tasks = BareTaskColumnState::default();
        let task_revision = tasks.revision();
        tasks.commit_add(vec![task("inner", 1.0)]).unwrap();
        assert_eq!(
            tasks.commit_add_if_revision(vec![task("outer", 1.0)], task_revision),
            Err(GanttColumnStateError::RevisionChanged)
        );
        assert_eq!(
            tasks.commit_remove_if_revision(&["inner".into()], task_revision),
            Err(GanttColumnStateError::RevisionChanged)
        );
        assert_eq!(tasks.active_columns(), &[task("inner", 1.0)]);
        tasks
            .commit_remove_if_revision(&["inner".into()], tasks.revision())
            .unwrap();
        assert!(tasks.active_columns().is_empty());

        let mut bunches = BareBunchColumnState::default();
        let bunch_revision = bunches.revision();
        bunches.commit_add(vec![bunch("inner")]).unwrap();
        assert_eq!(
            bunches.commit_add_if_revision(vec![bunch("outer")], bunch_revision),
            Err(GanttColumnStateError::RevisionChanged)
        );
        assert_eq!(
            bunches.commit_remove_if_revision(&["inner".into()], bunch_revision),
            Err(GanttColumnStateError::RevisionChanged)
        );
        assert_eq!(bunches.active_columns(), &[bunch("inner")]);
        bunches
            .commit_remove_if_revision(&["inner".into()], bunches.revision())
            .unwrap();
        assert!(bunches.active_columns().is_empty());
    }

    #[test]
    fn failed_mutation_keeps_revision_and_exhaustion_never_reuses_it() {
        let mut tasks = BareTaskColumnState::default();
        let revision = tasks.revision();
        assert!(
            tasks
                .commit_add(vec![task("a", 1.0), task("a", 2.0)])
                .is_err()
        );
        assert_eq!(tasks.revision(), revision);
        tasks.revision = u64::MAX;
        assert_eq!(
            tasks.commit_add_if_revision(vec![task("a", 1.0)], u64::MAX),
            Err(GanttColumnStateError::RevisionChanged)
        );
        tasks.commit_remove(&[]);
        assert_eq!(tasks.revision(), u64::MAX);

        let mut bunches = BareBunchColumnState::default();
        let revision = bunches.revision();
        assert!(bunches.commit_add(vec![bunch("a"), bunch("a")]).is_err());
        assert_eq!(bunches.revision(), revision);
        bunches.revision = u64::MAX;
        assert_eq!(
            bunches.commit_remove_if_revision(&[], u64::MAX),
            Err(GanttColumnStateError::RevisionChanged)
        );
        bunches.commit_remove(&[]);
        assert_eq!(bunches.revision(), u64::MAX);
    }

    #[test]
    fn modeled_candidate_must_match_bitwise_before_commit() {
        let mut tasks = BareTaskColumnState::default();
        let original = task("a", -0.0);
        let (active, window) = tasks.candidate_add(vec![original.clone()]).unwrap();
        assert_eq!(
            tasks.commit_add_if_matching(vec![task("a", 0.0)], 0, &active, &window),
            Err(GanttColumnStateError::CandidateChanged)
        );
        assert_eq!(tasks.revision(), 0);
        tasks
            .commit_add_if_matching(vec![original], 0, &active, &window)
            .unwrap();
        assert_eq!(
            tasks.commit_remove_if_matching(&["a".into()], 1, &active, &window),
            Err(GanttColumnStateError::CandidateChanged)
        );
        assert_eq!(
            tasks.active_columns()[0].cost.to_bits(),
            (-0.0_f64).to_bits()
        );

        let mut bunches = BareBunchColumnState::default();
        let mut value = bunch("a");
        value.cost = f64::from_bits(0x7ff8_0000_0000_0001);
        let active = bunches.candidate_add(vec![value.clone()]).unwrap();
        bunches
            .commit_add_if_matching(vec![value], 0, &active)
            .unwrap();
        assert_eq!(
            bunches.commit_remove_if_matching(&["a".into()], 1, &active),
            Err(GanttColumnStateError::CandidateChanged)
        );
        assert_eq!(
            bunches.active_columns()[0].cost.to_bits(),
            0x7ff8_0000_0000_0001
        );
    }

    #[test]
    fn transaction_rollback_restores_exact_columns_only_at_expected_revision() {
        let mut tasks = BareTaskColumnState::default();
        tasks.replace(vec![task("seed", 1.0)], None).unwrap();
        let snapshot = tasks.clone();
        let committed_revision = tasks.revision().checked_add(1).unwrap();
        tasks.commit_add(vec![task("candidate", -0.0)]).unwrap();
        assert_eq!(
            tasks.rollback(&snapshot, snapshot.revision()),
            Err(GanttColumnStateError::RevisionChanged)
        );
        tasks.rollback(&snapshot, committed_revision).unwrap();
        assert_eq!(tasks.active_columns(), &[task("seed", 1.0)]);
        assert_eq!(tasks.revision(), snapshot.revision());

        let mut bunches = BareBunchColumnState::default();
        bunches.replace(vec![bunch("seed")]).unwrap();
        let snapshot = bunches.clone();
        let committed_revision = bunches.revision().checked_add(1).unwrap();
        bunches.commit_remove(&["seed".into()]);
        bunches.rollback(&snapshot, committed_revision).unwrap();
        assert_eq!(bunches.active_columns(), &[bunch("seed")]);
        assert_eq!(bunches.revision(), snapshot.revision());
    }
}
