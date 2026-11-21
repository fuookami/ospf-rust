//! 有限束列模型的工作预算 / Work budget for a finite bunch-column model.

/// 有限束列模型的输入规模 / Input dimensions of a finite bunch-column model.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FiniteBunchWorkShape {
    /// 每列的成员数，空列也占一个工作单元 / Members per column; an empty column still uses one work item.
    pub members_per_column: Vec<usize>,
    /// 每个任务的资源需求数 / Resource requirements per task.
    pub requirements_per_task: Vec<usize>,
    /// 每个资源的可用窗口数 / Availability windows per resource.
    pub windows_per_resource: Vec<usize>,
    /// 先后关系数 / Number of precedence relations.
    pub precedence_count: usize,
}

/// 有限束列预算校验失败 / Finite bunch-column work-budget failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FiniteBunchWorkError {
    /// 预算必须为正 / The work budget must be positive.
    InvalidBudget,
    /// 估算工作量超过预算 / The estimated work exceeds the budget.
    Exhausted,
}

impl FiniteBunchWorkShape {
    fn members(&self) -> u128 {
        self.members_per_column.iter().fold(0_u128, |total, count| {
            total.saturating_add((*count).max(1) as u128)
        })
    }

    /// 按旧有限列合同估算工作量；溢出时保守饱和。 /
    /// Estimate work using the legacy finite-column contract, saturating on overflow.
    pub fn estimated_work(&self) -> u128 {
        let members = self.members();
        let windows = self
            .windows_per_resource
            .iter()
            .fold(0_u128, |total, count| total.saturating_add(*count as u128));
        let requirements = self
            .requirements_per_task
            .iter()
            .fold(0_u128, |total, count| total.saturating_add(*count as u128));
        let max_uses = self
            .requirements_per_task
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
            .max(1) as u128;
        let tasks = self.requirements_per_task.len() as u128;
        let resources = self.windows_per_resource.len() as u128;
        let precedence = self.precedence_count as u128;
        let pair_factor = precedence
            .saturating_add(resources.saturating_mul(max_uses))
            .saturating_add(1);
        let member_factor = tasks
            .saturating_add(windows.saturating_mul(max_uses))
            .saturating_add(max_uses);
        members
            .saturating_mul(members)
            .saturating_mul(pair_factor)
            .saturating_add(members.saturating_mul(member_factor))
            .saturating_add(windows)
            .saturating_add(tasks)
            .saturating_add(resources)
            .saturating_add(requirements)
    }

    /// 在建模和启动求解器前检查工作预算 / Check the budget before model creation and solver startup.
    pub fn validate_budget(&self, max_work: u64) -> Result<(), FiniteBunchWorkError> {
        if max_work == 0 {
            return Err(FiniteBunchWorkError::InvalidBudget);
        }
        if self.estimated_work() > u128::from(max_work) {
            return Err(FiniteBunchWorkError::Exhausted);
        }
        Ok(())
    }

    /// 校验旧有限任务列额外的完成时间层级工作量 / Include the legacy task makespan-level work.
    pub fn validate_task_budget(&self, max_work: u64) -> Result<(), FiniteBunchWorkError> {
        if max_work == 0 {
            return Err(FiniteBunchWorkError::InvalidBudget);
        }
        let members = self.members();
        let work = self
            .estimated_work()
            .saturating_add(members.saturating_mul(members.saturating_add(4)));
        if work > u128::from(max_work) {
            return Err(FiniteBunchWorkError::Exhausted);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_matches_legacy_formula_and_accepts_exact_limit() {
        let shape = FiniteBunchWorkShape {
            members_per_column: vec![2, 0, 1],
            requirements_per_task: vec![0, 2],
            windows_per_resource: vec![2, 0],
            precedence_count: 1,
        };
        assert_eq!(shape.estimated_work(), 136);
        assert_eq!(shape.validate_budget(136), Ok(()));
        assert_eq!(
            shape.validate_budget(135),
            Err(FiniteBunchWorkError::Exhausted)
        );
        assert_eq!(
            shape.validate_budget(0),
            Err(FiniteBunchWorkError::InvalidBudget)
        );
    }

    #[test]
    fn large_counts_saturate_instead_of_wrapping_below_the_limit() {
        let shape = FiniteBunchWorkShape {
            members_per_column: vec![usize::MAX, usize::MAX],
            requirements_per_task: vec![usize::MAX],
            windows_per_resource: vec![usize::MAX],
            precedence_count: usize::MAX,
        };
        assert_eq!(
            shape.validate_budget(u64::MAX),
            Err(FiniteBunchWorkError::Exhausted)
        );
    }

    #[test]
    fn task_budget_includes_the_makespan_level_estimate() {
        let shape = FiniteBunchWorkShape {
            members_per_column: vec![1],
            requirements_per_task: vec![0],
            windows_per_resource: vec![0],
            precedence_count: 0,
        };
        assert_eq!(shape.estimated_work(), 6);
        assert_eq!(
            shape.validate_task_budget(10),
            Err(FiniteBunchWorkError::Exhausted)
        );
        assert_eq!(shape.validate_task_budget(11), Ok(()));
        assert_eq!(
            shape.validate_task_budget(0),
            Err(FiniteBunchWorkError::InvalidBudget)
        );
    }
}
