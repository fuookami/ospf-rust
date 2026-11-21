//! Python 并行工具的状态与控制流。 / State and control flow for Python parallel utilities.
//!
//! 本模块唯一决定短路状态、选择规则、聚合顺序和异步守卫生命周期。具体运行时
//! 只提供 asyncio 调度、任务对象和 Python 回调协议。
//! This module alone decides short-circuit state, selection rules, aggregation order,
//! and async-guard lifecycle. The concrete runtime supplies only asyncio scheduling,
//! task objects, and Python callback protocols.

/// Python 并行集合操作 / Python parallel collection operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParallelCollectionKind {
    All,
    Any,
    None,
    Associate,
    Count,
    Filter,
    Find,
    FlatMap,
    Fold,
    Map,
}

impl ParallelCollectionKind {
    /// 从稳定绑定名称解析操作 / Parse an operation from its stable binding name.
    pub fn from_wire(value: &str) -> Option<Self> {
        Some(match value {
            "all" => Self::All,
            "any" => Self::Any,
            "none" => Self::None,
            "associate" => Self::Associate,
            "count" => Self::Count,
            "filter" => Self::Filter,
            "find" => Self::Find,
            "flat_map" => Self::FlatMap,
            "fold" => Self::Fold,
            "map" => Self::Map,
            _ => return None,
        })
    }

    /// 是否为使用谓词协议的集合操作 / Whether the operation uses predicate protocol.
    pub fn uses_predicate(self) -> bool {
        matches!(
            self,
            Self::All | Self::Any | Self::None | Self::Count | Self::Filter | Self::Find
        )
    }

    /// 是否在触发事件后跳过尚未开始的谓词 / Whether later predicates are skipped after a trigger.
    pub fn short_circuits_predicates(self) -> bool {
        matches!(self, Self::All | Self::Any | Self::None | Self::Find)
    }
}

/// 并行集合状态错误 / Parallel collection state error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParallelStateError {
    IndexOutOfBounds,
    DuplicateObservation,
    MissingObservation,
    UnsupportedOperation,
}

/// 并行布尔观察的状态机 / State machine for parallel Boolean observations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParallelCollectionState {
    kind: ParallelCollectionKind,
    item_count: usize,
    trigger_reached: bool,
    observations: Vec<Option<bool>>,
    selected_index: Option<usize>,
}

impl ParallelCollectionState {
    /// 创建固定大小集合的状态 / Create state for a fixed-size collection.
    pub fn new(kind: ParallelCollectionKind, item_count: usize) -> Self {
        Self {
            kind,
            item_count,
            trigger_reached: false,
            observations: vec![None; item_count],
            selected_index: None,
        }
    }

    /// 返回集合规模 / Return the collection size.
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// 返回操作种类 / Return the operation kind.
    pub fn kind(&self) -> ParallelCollectionKind {
        self.kind
    }

    fn validate_index(&self, index: usize) -> Result<(), ParallelStateError> {
        if index < self.item_count {
            Ok(())
        } else {
            Err(ParallelStateError::IndexOutOfBounds)
        }
    }

    /// 判断当前索引是否应在取得并发许可后调用谓词。
    /// Decide whether the current index should invoke its predicate after acquiring concurrency.
    pub fn should_evaluate(&self, index: usize) -> Result<bool, ParallelStateError> {
        self.validate_index(index)?;
        if !self.kind.uses_predicate() {
            return Ok(true);
        }
        Ok(!self.kind.short_circuits_predicates() || !self.trigger_reached)
    }

    /// 记录一次谓词调用。`trigger_truth` 驱动短路，`returned_truth` 对应旧实现返回的
    /// `bool(result)`；两者分开保存以保留自定义 `__bool__` 被调用两次的语义。
    /// Record one predicate call. `trigger_truth` drives short-circuiting while
    /// `returned_truth` is the legacy returned `bool(result)`; keeping both preserves
    /// the observable double call to a custom `__bool__`.
    pub fn observe_predicate(
        &mut self,
        index: usize,
        trigger_truth: bool,
        returned_truth: bool,
    ) -> Result<(), ParallelStateError> {
        self.validate_index(index)?;
        if !self.kind.uses_predicate() {
            return Err(ParallelStateError::UnsupportedOperation);
        }
        if self.observations[index].is_some() {
            return Err(ParallelStateError::DuplicateObservation);
        }
        self.observations[index] = Some(returned_truth);

        if self.trigger_reached {
            return Ok(());
        }
        match self.kind {
            ParallelCollectionKind::All if !trigger_truth => {
                self.trigger_reached = true;
            }
            ParallelCollectionKind::Any | ParallelCollectionKind::None if trigger_truth => {
                self.trigger_reached = true;
            }
            ParallelCollectionKind::Find if trigger_truth => {
                self.trigger_reached = true;
                self.selected_index = Some(index);
            }
            _ => {}
        }
        Ok(())
    }

    /// 返回首个命中的索引 / Return the first matched index.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// 计算 `all()` 结果，未运行的短路项按 `True` 处理。
    /// Calculate the `all()` result, treating skipped short-circuit entries as `True`.
    pub fn all_result(&self) -> Result<bool, ParallelStateError> {
        if self.kind != ParallelCollectionKind::All {
            return Err(ParallelStateError::UnsupportedOperation);
        }
        Ok(self.observations.iter().all(|value| value.unwrap_or(true)))
    }

    /// 计算 `any()` 结果，未运行的短路项按 `True` 处理。
    /// Calculate the `any()` result, treating skipped short-circuit entries as `True`.
    pub fn any_result(&self) -> Result<bool, ParallelStateError> {
        if !matches!(
            self.kind,
            ParallelCollectionKind::Any | ParallelCollectionKind::None
        ) {
            return Err(ParallelStateError::UnsupportedOperation);
        }
        Ok(self.observations.iter().any(|value| value.unwrap_or(true)))
    }

    /// 计算计数结果 / Calculate the count result.
    pub fn count_result(&self) -> Result<usize, ParallelStateError> {
        if self.kind != ParallelCollectionKind::Count {
            return Err(ParallelStateError::UnsupportedOperation);
        }
        self.observations
            .iter()
            .map(|value| value.ok_or(ParallelStateError::MissingObservation))
            .collect::<Result<Vec<_>, _>>()
            .map(|values| values.into_iter().filter(|value| *value).count())
    }

    /// 按输入顺序返回过滤保留的索引 / Return retained filter indexes in input order.
    pub fn filter_indices(&self) -> Result<Vec<usize>, ParallelStateError> {
        if self.kind != ParallelCollectionKind::Filter {
            return Err(ParallelStateError::UnsupportedOperation);
        }
        self.observations
            .iter()
            .enumerate()
            .map(|(index, value)| {
                value
                    .map(|value| (index, value))
                    .ok_or(ParallelStateError::MissingObservation)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|values| {
                values
                    .into_iter()
                    .filter_map(|(index, accepted)| accepted.then_some(index))
                    .collect()
            })
    }
}

/// 并行极值操作 / Parallel extreme operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParallelExtremeKind {
    Min,
    Max,
    MinMax,
}

impl ParallelExtremeKind {
    /// 从稳定绑定名称解析操作 / Parse an operation from its stable binding name.
    pub fn from_wire(value: &str) -> Option<Self> {
        Some(match value {
            "min" => Self::Min,
            "max" => Self::Max,
            "min_max" => Self::MinMax,
            _ => return None,
        })
    }

    /// 返回独立比较通道数量 / Return the number of independent comparison lanes.
    pub fn lane_count(self) -> usize {
        usize::from(self == Self::MinMax) + 1
    }

    /// 返回通道选择的极值方向 / Return the extreme selected by one lane.
    pub fn lane_kind(self, lane: usize) -> Option<ExtremeLane> {
        match (self, lane) {
            (Self::Min, 0) => Some(ExtremeLane::Minimum),
            (Self::Max, 0) => Some(ExtremeLane::Maximum),
            (Self::MinMax, 0) => Some(ExtremeLane::Minimum),
            (Self::MinMax, 1) => Some(ExtremeLane::Maximum),
            _ => None,
        }
    }
}

/// 单条极值比较通道 / One extreme comparison lane.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExtremeLane {
    Minimum,
    Maximum,
}

/// 根据宿主严格比较结果决定是否替换当前最佳项。
/// Decide whether to replace the current best from host strict-comparison outcomes.
pub fn extreme_replaces(lane: ExtremeLane, less: bool, greater: bool) -> bool {
    match lane {
        ExtremeLane::Minimum => less,
        ExtremeLane::Maximum => greater,
    }
}

/// 有界通道生命周期错误 / Bounded-channel lifecycle error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelGuardStateError {
    /// 成功发送计数溢出 / Successful-send counter overflow.
    SendOverflow,
    /// 接收时没有已发送元素 / A receive was recorded without a sent element.
    ReceiveEmpty,
}

/// 有界通道的 Rust 权威生命周期 / Rust-authoritative bounded-channel lifecycle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelGuardLifecycle<C> {
    capacity: C,
    size: usize,
}

impl<C> ChannelGuardLifecycle<C> {
    /// 创建通道生命周期 / Create channel lifecycle.
    pub fn new(capacity: C) -> Self {
        Self { capacity, size: 0 }
    }

    /// 返回原始容量对象 / Return the original capacity object.
    pub fn capacity(&self) -> &C {
        &self.capacity
    }

    /// 返回当前已发送且尚未接收的元素数 / Return sent elements not yet received.
    pub fn size(&self) -> usize {
        self.size
    }

    /// 记录一次成功发送 / Record one successful send.
    pub fn record_send(&mut self) -> Result<(), ChannelGuardStateError> {
        self.size = self
            .size
            .checked_add(1)
            .ok_or(ChannelGuardStateError::SendOverflow)?;
        Ok(())
    }

    /// 记录一次成功接收 / Record one successful receive.
    pub fn record_receive(&mut self) -> Result<(), ChannelGuardStateError> {
        self.size = self
            .size
            .checked_sub(1)
            .ok_or(ChannelGuardStateError::ReceiveEmpty)?;
        Ok(())
    }

    /// 替换容量对象并返回旧值，供 Python GC 清理引用。
    /// Replace the capacity object and return the previous value for Python GC clearing.
    pub fn replace_capacity(&mut self, capacity: C) -> C {
        std::mem::replace(&mut self.capacity, capacity)
    }
}

/// 异步守卫生命周期 / Async-guard lifecycle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AsyncGuardLifecycle {
    timeout_present: bool,
}

impl AsyncGuardLifecycle {
    /// 创建守卫生命周期 / Create guard lifecycle.
    pub fn new(timeout_present: bool) -> Self {
        Self { timeout_present }
    }

    /// 开始一次运行并返回是否应用超时分支 / Begin one run and return whether timeout applies.
    pub fn begin_run(&self) -> bool {
        self.timeout_present
    }

    /// 根据任务完成状态决定是否请求取消 / Decide whether to request cancellation.
    pub fn should_cancel(&self, task_done: bool) -> bool {
        !task_done
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AsyncGuardLifecycle, ChannelGuardLifecycle, ChannelGuardStateError, ExtremeLane,
        ParallelCollectionKind, ParallelCollectionState, ParallelExtremeKind, ParallelStateError,
        extreme_replaces,
    };

    #[test]
    fn all_tracks_trigger_and_returned_truth_separately() {
        let mut state = ParallelCollectionState::new(ParallelCollectionKind::All, 3);
        state.observe_predicate(0, true, false).unwrap();
        state.observe_predicate(1, false, true).unwrap();
        assert!(!state.should_evaluate(2).unwrap());
        assert!(!state.all_result().unwrap());
    }

    #[test]
    fn any_and_none_keep_legacy_skipped_true_result() {
        let mut state = ParallelCollectionState::new(ParallelCollectionKind::Any, 3);
        state.observe_predicate(0, true, false).unwrap();
        assert!(!state.should_evaluate(1).unwrap());
        assert!(state.any_result().unwrap());
        assert!(!state.should_evaluate(2).unwrap());

        let mut none = ParallelCollectionState::new(ParallelCollectionKind::None, 2);
        none.observe_predicate(0, true, false).unwrap();
        assert!(none.any_result().unwrap());
    }

    #[test]
    fn filter_and_count_preserve_input_order_and_require_every_result() {
        let mut filter = ParallelCollectionState::new(ParallelCollectionKind::Filter, 4);
        filter.observe_predicate(0, false, false).unwrap();
        filter.observe_predicate(1, true, true).unwrap();
        filter.observe_predicate(2, false, false).unwrap();
        filter.observe_predicate(3, true, true).unwrap();
        assert_eq!(filter.filter_indices().unwrap(), [1, 3]);

        let mut count = ParallelCollectionState::new(ParallelCollectionKind::Count, 3);
        count.observe_predicate(0, true, true).unwrap();
        assert_eq!(
            count.count_result(),
            Err(ParallelStateError::MissingObservation)
        );
    }

    #[test]
    fn find_records_first_completed_match() {
        let mut state = ParallelCollectionState::new(ParallelCollectionKind::Find, 4);
        state.observe_predicate(2, true, true).unwrap();
        state.observe_predicate(1, true, true).unwrap();
        assert_eq!(state.selected_index(), Some(2));
    }

    #[test]
    fn extreme_kinds_expose_compatible_lanes() {
        assert_eq!(ParallelExtremeKind::Min.lane_count(), 1);
        assert_eq!(ParallelExtremeKind::Max.lane_count(), 1);
        assert_eq!(ParallelExtremeKind::MinMax.lane_count(), 2);
        assert_eq!(
            ParallelExtremeKind::MinMax.lane_kind(0),
            Some(ExtremeLane::Minimum)
        );
        assert_eq!(
            ParallelExtremeKind::MinMax.lane_kind(1),
            Some(ExtremeLane::Maximum)
        );
        assert!(extreme_replaces(ExtremeLane::Minimum, true, false));
        assert!(!extreme_replaces(ExtremeLane::Minimum, false, true));
        assert!(extreme_replaces(ExtremeLane::Maximum, false, true));
    }

    #[test]
    fn async_lifecycle_preserves_timeout_and_cancel_decisions() {
        let lifecycle = AsyncGuardLifecycle::new(true);
        assert!(lifecycle.begin_run());
        assert!(lifecycle.should_cancel(false));
        assert!(!lifecycle.should_cancel(true));
        assert!(!AsyncGuardLifecycle::new(false).begin_run());
    }

    #[test]
    fn channel_guard_tracks_capacity_and_queue_size() {
        let mut lifecycle = ChannelGuardLifecycle::new("capacity");
        assert_eq!(lifecycle.capacity(), &"capacity");
        assert_eq!(lifecycle.size(), 0);
        lifecycle.record_send().unwrap();
        lifecycle.record_send().unwrap();
        assert_eq!(lifecycle.size(), 2);
        lifecycle.record_receive().unwrap();
        assert_eq!(lifecycle.size(), 1);
    }

    #[test]
    fn channel_guard_rejects_receive_without_send() {
        let mut lifecycle = ChannelGuardLifecycle::new(1);
        assert_eq!(
            lifecycle.record_receive(),
            Err(ChannelGuardStateError::ReceiveEmpty)
        );
    }
}
