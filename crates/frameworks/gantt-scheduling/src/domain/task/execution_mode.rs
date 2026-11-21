//! 任务执行模式的兼容策略 / Compatibility policy for task execution modes.
//!
//! Python 公共枚举固定使用 `fixed`、`variable` 和 `preemptive` 三种值。
//! 本模块在 Rust 领域层保存这些值的抢占、时长调整和并行兼容语义。
//! The Python public enum uses the fixed `fixed`, `variable`, and `preemptive`
//! values. This module keeps their preemption, duration-change, and parallel
//! compatibility semantics in the Rust domain layer.

/// 任务执行模式 / Task execution mode.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TaskExecutionMode {
    /// 固定任务 / Fixed task.
    Fixed,
    /// 可变时长任务 / Variable-duration task.
    Variable,
    /// 可抢占任务 / Preemptive task.
    Preemptive,
}

impl TaskExecutionMode {
    /// 从稳定字符串值解析执行模式 / Parse an execution mode from its stable string value.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "fixed" => Some(Self::Fixed),
            "variable" => Some(Self::Variable),
            "preemptive" => Some(Self::Preemptive),
            _ => None,
        }
    }

    /// 是否允许抢占 / Whether preemption is allowed.
    pub const fn allows_preemption(self) -> bool {
        matches!(self, Self::Preemptive)
    }

    /// 是否允许调整时长 / Whether duration changes are allowed.
    pub const fn allows_duration_change(self) -> bool {
        matches!(self, Self::Variable | Self::Preemptive)
    }

    /// 判断两种执行模式是否可并行兼容 / Check whether two execution modes can run in parallel.
    ///
    /// `None` 表示调用方传入的对象并非当前枚举成员；原 Python 合同允许该情况，
    /// 只要它不是固定/抢占模式中的反向成员即可。
    /// `None` means the caller supplied an object outside the current enum. The
    /// original Python contract permits that case unless it is the opposite
    /// fixed/preemptive member.
    pub const fn is_compatible_with(self, other: Option<Self>) -> bool {
        !matches!(
            (self, other),
            (Self::Fixed, Some(Self::Preemptive)) | (Self::Preemptive, Some(Self::Fixed))
        )
    }
}

#[cfg(test)]
mod tests {
    use super::TaskExecutionMode;

    #[test]
    fn parses_only_the_stable_public_values() {
        assert_eq!(
            TaskExecutionMode::from_name("fixed"),
            Some(TaskExecutionMode::Fixed)
        );
        assert_eq!(
            TaskExecutionMode::from_name("variable"),
            Some(TaskExecutionMode::Variable)
        );
        assert_eq!(
            TaskExecutionMode::from_name("preemptive"),
            Some(TaskExecutionMode::Preemptive)
        );
        assert_eq!(TaskExecutionMode::from_name("Fixed"), None);
        assert_eq!(TaskExecutionMode::from_name(""), None);
    }

    #[test]
    fn preserves_preemption_and_duration_policy() {
        assert!(!TaskExecutionMode::Fixed.allows_preemption());
        assert!(!TaskExecutionMode::Variable.allows_preemption());
        assert!(TaskExecutionMode::Preemptive.allows_preemption());

        assert!(!TaskExecutionMode::Fixed.allows_duration_change());
        assert!(TaskExecutionMode::Variable.allows_duration_change());
        assert!(TaskExecutionMode::Preemptive.allows_duration_change());
    }

    #[test]
    fn rejects_only_fixed_preemptive_parallel_pairs() {
        use TaskExecutionMode::{Fixed, Preemptive, Variable};

        assert!(!Fixed.is_compatible_with(Some(Preemptive)));
        assert!(!Preemptive.is_compatible_with(Some(Fixed)));
        assert!(Fixed.is_compatible_with(Some(Fixed)));
        assert!(Fixed.is_compatible_with(Some(Variable)));
        assert!(Variable.is_compatible_with(Some(Fixed)));
        assert!(Variable.is_compatible_with(Some(Variable)));
        assert!(Variable.is_compatible_with(Some(Preemptive)));
        assert!(Preemptive.is_compatible_with(Some(Variable)));
        assert!(Preemptive.is_compatible_with(Some(Preemptive)));
    }

    #[test]
    fn unknown_other_objects_preserve_python_identity_semantics() {
        use TaskExecutionMode::{Fixed, Preemptive, Variable};

        assert!(Fixed.is_compatible_with(None));
        assert!(Variable.is_compatible_with(None));
        assert!(Preemptive.is_compatible_with(None));
    }
}
