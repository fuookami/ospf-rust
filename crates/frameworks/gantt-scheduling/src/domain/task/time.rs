//! 任务时间计算 / Task timing calculations.

/// 时间计算所读取的任务字段 / Task fields read by timing calculations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskTimeField {
    /// 截止时间 / Deadline.
    Deadline,
    /// 持续时间 / Duration.
    Duration,
    /// 最早开始时间 / Earliest start.
    EarliestStart,
    /// 最晚开始时间，可由调用方覆盖 / Latest start, potentially overridden by the caller.
    LatestStart,
}

/// 时间计算的字段与数值协议 / Field and numeric protocols for task timing.
pub trait TaskTimeBackend {
    /// 数值对象 / Numeric value.
    type Value;
    /// 比较结果对象 / Comparison result.
    type Comparison;
    /// 协议错误 / Protocol error.
    type Error;

    /// 读取字段 / Read a field.
    fn field(&self, field: TaskTimeField) -> Result<Self::Value, Self::Error>;
    /// 构造正无穷 / Construct positive infinity.
    fn infinity(&self) -> Result<Self::Value, Self::Error>;
    /// 比较相等并取真值 / Compare equality and obtain its truth value.
    fn equal(&self, left: &Self::Value, right: &Self::Value) -> Result<bool, Self::Error>;
    /// 按调用方协议取最大值 / Take the maximum using the caller's protocol.
    fn maximum(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 按调用方协议取最小值 / Take the minimum using the caller's protocol.
    fn minimum(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 相加 / Add.
    fn add(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 相减 / Subtract.
    fn subtract(&self, left: &Self::Value, right: &Self::Value)
    -> Result<Self::Value, Self::Error>;
    /// 大于等于比较，保留调用方原始比较结果 / Compare greater-or-equal and retain its result.
    fn greater_equal(
        &self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Comparison, Self::Error>;
}

fn deadline_offset<B: TaskTimeBackend>(
    backend: &B,
    zero: &B::Value,
    offset_field: TaskTimeField,
) -> Result<B::Value, B::Error> {
    let deadline = backend.field(TaskTimeField::Deadline)?;
    let infinity = backend.infinity()?;
    if backend.equal(&deadline, &infinity)? {
        return backend.infinity();
    }
    let deadline = backend.field(TaskTimeField::Deadline)?;
    let offset = backend.field(offset_field)?;
    let difference = backend.subtract(&deadline, &offset)?;
    backend.maximum(zero, &difference)
}

/// 按截止时间计算最晚开始时间 / Compute the latest start from the deadline.
pub fn latest_start<B: TaskTimeBackend>(
    backend: &B,
    zero: &B::Value,
) -> Result<B::Value, B::Error> {
    deadline_offset(backend, zero, TaskTimeField::Duration)
}

/// 计算最早结束时间 / Compute the earliest end.
pub fn earliest_end<B: TaskTimeBackend>(backend: &B) -> Result<B::Value, B::Error> {
    let start = backend.field(TaskTimeField::EarliestStart)?;
    let duration = backend.field(TaskTimeField::Duration)?;
    backend.add(&start, &duration)
}

/// 计算可用时间窗口 / Compute the available time window.
pub fn time_window<B: TaskTimeBackend>(backend: &B, zero: &B::Value) -> Result<B::Value, B::Error> {
    deadline_offset(backend, zero, TaskTimeField::EarliestStart)
}

/// 计算松弛时间，读取可覆盖的最晚开始属性 / Compute slack using the overridable latest-start field.
pub fn slack<B: TaskTimeBackend>(backend: &B, zero: &B::Value) -> Result<B::Value, B::Error> {
    let latest = backend.field(TaskTimeField::LatestStart)?;
    let earliest = backend.field(TaskTimeField::EarliestStart)?;
    let difference = backend.subtract(&latest, &earliest)?;
    backend.maximum(zero, &difference)
}

/// 判断给定时间窗口能否容纳任务 / Check whether the window can accommodate the task.
pub fn feasible_in_window<B: TaskTimeBackend>(
    backend: &B,
    window_start: &B::Value,
    window_end: &B::Value,
) -> Result<B::Comparison, B::Error> {
    let earliest = backend.field(TaskTimeField::EarliestStart)?;
    let start = backend.maximum(&earliest, window_start)?;
    let deadline = backend.field(TaskTimeField::Deadline)?;
    let end = backend.minimum(&deadline, window_end)?;
    let available = backend.subtract(&end, &start)?;
    let duration = backend.field(TaskTimeField::Duration)?;
    backend.greater_equal(&available, &duration)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;

    struct Times {
        deadline: f64,
        duration: f64,
        earliest: f64,
        latest: f64,
    }

    impl TaskTimeBackend for Times {
        type Value = f64;
        type Comparison = bool;
        type Error = Infallible;

        fn field(&self, field: TaskTimeField) -> Result<f64, Infallible> {
            Ok(match field {
                TaskTimeField::Deadline => self.deadline,
                TaskTimeField::Duration => self.duration,
                TaskTimeField::EarliestStart => self.earliest,
                TaskTimeField::LatestStart => self.latest,
            })
        }

        fn infinity(&self) -> Result<f64, Infallible> {
            Ok(f64::INFINITY)
        }
        fn equal(&self, left: &f64, right: &f64) -> Result<bool, Infallible> {
            Ok(left == right)
        }
        fn maximum(&self, left: &f64, right: &f64) -> Result<f64, Infallible> {
            Ok(if right > left { *right } else { *left })
        }
        fn minimum(&self, left: &f64, right: &f64) -> Result<f64, Infallible> {
            Ok(if right < left { *right } else { *left })
        }
        fn add(&self, left: &f64, right: &f64) -> Result<f64, Infallible> {
            Ok(left + right)
        }
        fn subtract(&self, left: &f64, right: &f64) -> Result<f64, Infallible> {
            Ok(left - right)
        }
        fn greater_equal(&self, left: &f64, right: &f64) -> Result<bool, Infallible> {
            Ok(left >= right)
        }
    }

    #[test]
    fn timing_preserves_clamping_and_overridden_latest_start() {
        let task = Times {
            deadline: 10.0,
            duration: 3.0,
            earliest: 2.0,
            latest: 4.0,
        };
        assert_eq!(latest_start(&task, &0.0).unwrap(), 7.0);
        assert_eq!(earliest_end(&task).unwrap(), 5.0);
        assert_eq!(time_window(&task, &0.0).unwrap(), 8.0);
        assert_eq!(slack(&task, &0.0).unwrap(), 2.0);
        assert!(feasible_in_window(&task, &3.0, &6.0).unwrap());
        assert!(!feasible_in_window(&task, &3.0, &5.0).unwrap());
    }

    #[test]
    fn infinity_nan_and_signed_zero_follow_python_selection_order() {
        let task = Times {
            deadline: f64::INFINITY,
            duration: f64::NAN,
            earliest: -0.0,
            latest: -0.0,
        };
        assert_eq!(latest_start(&task, &0.0).unwrap(), f64::INFINITY);
        assert_eq!(time_window(&task, &0.0).unwrap(), f64::INFINITY);
        assert_eq!(slack(&task, &0.0).unwrap().to_bits(), 0.0_f64.to_bits());
        assert!(!feasible_in_window(&task, &0.0, &2.0).unwrap());
        let task = Times {
            deadline: f64::NAN,
            ..task
        };
        assert_eq!(
            latest_start(&task, &0.0).unwrap().to_bits(),
            0.0_f64.to_bits()
        );
    }
}
