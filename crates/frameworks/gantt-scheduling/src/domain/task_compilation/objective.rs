//! 任务编译目标名称及宿主校验协议。 / Task-compilation objective names and host validation protocol.

/// 任务列有限模型的目标口径 / Objective mode of the finite task-column model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskCompilationObjective {
    /// 只最小化占用的完成时间层级 / Minimize only the occupied makespan rank.
    Rank,
    /// 最小化业务完工时间与所选列成本 / Minimize business makespan plus selected-column cost.
    MakespanCost,
}

impl TaskCompilationObjective {
    /// 全部受支持目标。 / All supported objectives.
    pub const ALL: [Self; 2] = [Self::Rank, Self::MakespanCost];

    /// 对外使用的目标名称。 / Objective name used at external boundaries.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rank => "rank",
            Self::MakespanCost => "makespan_cost",
        }
    }

    /// 按精确名称选择目标。 / Select an objective by its exact name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|objective| objective.name() == name)
    }
}

/// 宿主成员判断和错误协议。 / Host membership and error protocols.
pub trait TaskObjectiveValidationRuntime {
    /// 宿主错误。 / Host error.
    type Error;

    /// 按宿主集合协议判断输入是否属于名称集合。 / Test membership using the host collection protocol.
    fn contains(&mut self, names: &[&str]) -> Result<bool, Self::Error>;

    /// 构造不支持名称的宿主错误。 / Construct the host error for an unsupported name.
    fn invalid(&mut self) -> Result<(), Self::Error>;
}

/// 在转换其他模型输入之前按宿主协议校验目标名称。
/// Validate the objective name through host protocols before converting other model inputs.
pub fn validate_task_objective<R: TaskObjectiveValidationRuntime>(
    runtime: &mut R,
) -> Result<(), R::Error> {
    let names = TaskCompilationObjective::ALL.map(TaskCompilationObjective::name);
    if runtime.contains(&names)? {
        Ok(())
    } else {
        runtime.invalid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Runtime {
        allowed: bool,
        seen: Vec<String>,
    }

    impl TaskObjectiveValidationRuntime for Runtime {
        type Error = &'static str;

        fn contains(&mut self, names: &[&str]) -> Result<bool, Self::Error> {
            self.seen.extend(names.iter().map(|name| (*name).into()));
            Ok(self.allowed)
        }

        fn invalid(&mut self) -> Result<(), Self::Error> {
            Err("invalid")
        }
    }

    #[test]
    fn supported_names_select_the_same_objectives_exposed_to_the_host() {
        for objective in TaskCompilationObjective::ALL {
            assert_eq!(
                TaskCompilationObjective::from_name(objective.name()),
                Some(objective)
            );
        }
        assert_eq!(TaskCompilationObjective::from_name("Rank"), None);
        assert_eq!(TaskCompilationObjective::from_name(""), None);
        let mut runtime = Runtime {
            allowed: true,
            seen: Vec::new(),
        };
        assert_eq!(validate_task_objective(&mut runtime), Ok(()));
        assert_eq!(runtime.seen, ["rank", "makespan_cost"]);
    }

    #[test]
    fn invalid_name_uses_the_host_error() {
        let mut runtime = Runtime {
            allowed: false,
            seen: Vec::new(),
        };
        assert_eq!(validate_task_objective(&mut runtime), Err("invalid"));
        assert_eq!(runtime.seen, ["rank", "makespan_cost"]);
    }
}
