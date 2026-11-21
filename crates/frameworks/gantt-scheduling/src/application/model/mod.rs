//! 应用层模型 / Application models
//!
//! 承接迭代快照、任务迭代和批次迭代等应用编排状态。
//! Hosts application orchestration states such as iteration snapshots,
//! task iterations, and bunch iterations.

pub mod bunch;
pub mod query;
pub mod task;

pub use crate::application::iteration::{Iteration, IterationSnapshot};
pub use query::{
    ApplicationModelQueryBackend, ShadowPriceScope, attribute_excluding_indices, attribute_greater,
    attribute_indices, attribute_indices_less_or_equal, attribute_length, average_attribute,
    distinct_nonempty_attribute_count, first_attribute_index, intervals_overlap, length,
    maximum_attribute, minimum_attribute, nonempty_attribute_equal, shadow_price_clear,
    shadow_price_contains, shadow_price_for, shadow_price_get, shadow_price_keys,
    shadow_price_reduced_cost, shadow_price_set, shadow_price_size, shadow_price_update,
    subtract_attributes, task_attribute_effective_limit, task_attribute_is_preemptive,
    task_attribute_with_priority, task_contribution_absolute, task_contribution_is_consumption,
    task_contribution_is_release, task_contribution_release_coefficient, task_contribution_scaled,
    task_demand_effective_max, task_demand_effective_min, task_demand_is_flexible,
    task_demand_is_satisfied_by, task_demand_with_amount,
};
