//! 显式无时隙任务定价服务 / Explicit unslotted task-pricing service.
//!
//! 本模块持有任务定价主模型，并在 Rust 中完成完整的一次定价生命周期。
//! This module owns the task-pricing master model and completes one full pricing lifecycle in Rust.

use std::sync::Arc;

use ospf_rust_core::model::{ConstraintGroup, ConstraintRelation, MetaModel, ObjectiveCategory};
use ospf_rust_core::solver::{ProblemStatus, SolveReport, TerminationReason};
use ospf_rust_framework::model::ColumnGenerationBatch;
use ospf_rust_framework::solver::column_generation_solver::ColumnGenerationSolver;

use crate::GanttError;
use crate::GanttResult;
use crate::application::algorithm::policy::ColumnGenerationPolicy;
use crate::application::algorithm::task_column_generation::TaskColumnGenerationAlgorithm;
use crate::domain::bare_compilation::{BareCompilationError, BareSchedulingProblem};
use crate::domain::task_compilation::{
    BasicTaskCompilationContext, validate_task_pricing_indices_with_cancellation,
};
use crate::domain::task_generation::{TaskCGPolicy, TaskPricingColumn, TaskPricingDomain};

const TASK_PRICING_GROUP_ID: u64 = 0x4f53_5046_5450_4d31;

/// 一次显式任务定价的领域结论 / Domain conclusion of one explicit task-pricing run.
#[derive(Debug)]
pub enum TaskPricingRunOutcome {
    /// LP 最优且策略批次成功 / The LP was optimal and the policy batch succeeded.
    Optimal {
        /// LP 原始报告 / Raw LP report.
        report: SolveReport<f64>,
        /// 策略返回批次 / Batch returned by the pricing policy.
        batch: ColumnGenerationBatch<TaskPricingColumn>,
        /// 策略证明无改进列时产生的认证 LP 下界 / Certified LP bound produced when the policy certifies no improving columns.
        certified_lower_bound: Option<f64>,
    },
    /// LP 期间或阶段之间取消 / Cancelled during the LP or between stages.
    Cancelled {
        /// 若 LP 已执行则保留其报告 / Raw report when the LP had already executed.
        report: Option<SolveReport<f64>>,
    },
    /// LP 被证明不可行 / The LP was proven infeasible.
    Infeasible {
        /// LP 原始报告 / Raw LP report.
        report: SolveReport<f64>,
    },
    /// LP 达到时间限制 / The LP reached its time limit.
    TimeLimit {
        /// LP 原始报告 / Raw LP report.
        report: SolveReport<f64>,
    },
    /// LP 未达到最优且不属于已分类状态 / The LP did not reach optimality and has no more specific classified status.
    NotOptimal {
        /// LP 原始报告 / Raw LP report.
        report: SolveReport<f64>,
    },
}

/// 持有主模型和固定上下文的显式任务定价算法 / Explicit task-pricing algorithm owning the master model and pinned context.
pub struct ExplicitTaskPricingAlgorithm<S>
where
    S: ColumnGenerationSolver,
{
    algorithm: TaskColumnGenerationAlgorithm<BasicTaskCompilationContext, S>,
    model: MetaModel<f64>,
    group: Arc<ConstraintGroup>,
    task_count: usize,
    executor_count: usize,
}

impl<S> ExplicitTaskPricingAlgorithm<S>
where
    S: ColumnGenerationSolver,
{
    /// 创建固定维度的任务定价算法 / Create a fixed-shape task-pricing algorithm.
    pub fn new(
        task_count: usize,
        executor_count: usize,
        max_iterations: usize,
        solver: S,
    ) -> GanttResult<Self> {
        if max_iterations == 0 {
            return Err(GanttError::InvalidInput {
                message: "最大迭代数必须为正 / Maximum iterations must be positive".into(),
            });
        }
        let mut model = MetaModel::new("task-pricing");
        let mut algorithm = TaskColumnGenerationAlgorithm::new(
            BasicTaskCompilationContext::new(task_count, executor_count, false, false),
            solver,
            ColumnGenerationPolicy::new().with_max_iterations(max_iterations),
        );
        algorithm.register(&mut model)?;
        let group = model
            .create_constraint_group(TASK_PRICING_GROUP_ID, "task_pricing_rows")
            .map_err(|error| GanttError::Calculation {
                message: error.to_string(),
            })?;
        let mut result = Self {
            algorithm,
            model,
            group,
            task_count,
            executor_count,
        };
        result.rebuild_model()?;
        Ok(result)
    }

    /// 替换本次使用的求解器适配器 / Replace the solver adapter used by this pass.
    pub fn replace_solver(&mut self, solver: S) {
        self.algorithm.solver = solver;
    }

    /// 返回持有模型的稳定身份 / Return the stable identity of the owned model.
    pub fn model_identity(&self) -> u64 {
        self.model.model_identity()
    }

    /// 注册初始列 / Register initial columns.
    pub fn add_initial_columns(
        &mut self,
        columns: Vec<TaskPricingColumn>,
    ) -> GanttResult<Vec<TaskPricingColumn>> {
        self.validate_columns(&columns)?;
        let pairs = columns
            .into_iter()
            .map(|column| (column.task_index, column.executor_index, column.cost))
            .collect();
        let added = self.algorithm.add_initial_columns(pairs, &mut self.model)?;
        self.rebuild_model()?;
        Ok(added
            .iter()
            .map(|column| TaskPricingColumn {
                task_index: column.task_index,
                executor_index: column.executor_index,
                cost: column.cost.clone(),
            })
            .collect())
    }

    /// 注册已定价列 / Register priced columns.
    pub fn add_priced_columns(
        &mut self,
        columns: Vec<TaskPricingColumn>,
    ) -> GanttResult<Vec<TaskPricingColumn>> {
        self.validate_columns(&columns)?;
        let added = self
            .algorithm
            .add_priced_columns(columns, &mut self.model)?;
        self.rebuild_model()?;
        Ok(added
            .iter()
            .map(|column| TaskPricingColumn {
                task_index: column.task_index,
                executor_index: column.executor_index,
                cost: column.cost.clone(),
            })
            .collect())
    }

    /// 求解当前主问题 LP / Solve the current master LP.
    pub fn solve_lp(&mut self) -> GanttResult<SolveReport<f64>> {
        self.algorithm.solve_rmp_lp_report(&self.model)
    }

    /// 请求完整定价域批次 / Request a batch over the complete pricing domain.
    pub fn generate(
        &mut self,
        policy: &dyn TaskCGPolicy,
    ) -> GanttResult<ColumnGenerationBatch<TaskPricingColumn>> {
        self.algorithm.generate_task_batch(
            &self.model,
            TaskPricingDomain::unslotted(self.task_count, self.executor_count),
            policy,
        )
    }

    /// 读取认证 LP 下界 / Read the certified LP lower bound.
    pub fn certified_lower_bound(&self) -> GanttResult<Option<f64>> {
        self.algorithm.certified_lower_bound(&self.model)
    }

    /// 读取最近批次的完成状态 / Read the latest batch completion.
    pub fn completion(&self) -> Option<ospf_rust_framework::model::ColumnGenerationCompletion> {
        self.algorithm.pricing_completion()
    }

    /// 在一个 Rust 生命周期中执行一次定价 / Execute one pricing pass in a single Rust lifecycle.
    pub fn run_once<P, F>(
        &mut self,
        initial_columns: Vec<TaskPricingColumn>,
        policy: &P,
        mut checkpoint: F,
    ) -> GanttResult<TaskPricingRunOutcome>
    where
        P: TaskCGPolicy,
        F: FnMut() -> bool,
    {
        if checkpoint() {
            return Ok(TaskPricingRunOutcome::Cancelled { report: None });
        }
        self.add_initial_columns(initial_columns)?;
        if checkpoint() {
            return Ok(TaskPricingRunOutcome::Cancelled { report: None });
        }

        let report = self.solve_lp()?;
        if checkpoint() || report.termination_reason == TerminationReason::Cancelled {
            return Ok(TaskPricingRunOutcome::Cancelled {
                report: Some(report),
            });
        }
        if report.problem_status == ProblemStatus::Infeasible {
            return Ok(TaskPricingRunOutcome::Infeasible { report });
        }
        if report.termination_reason == TerminationReason::TimeLimit {
            return Ok(TaskPricingRunOutcome::TimeLimit { report });
        }
        if !report.is_optimal() {
            return Ok(TaskPricingRunOutcome::NotOptimal { report });
        }

        let batch = self.generate(policy)?;
        if checkpoint() {
            return Ok(TaskPricingRunOutcome::Cancelled {
                report: Some(report),
            });
        }
        let certified_lower_bound = self.certified_lower_bound()?;
        Ok(TaskPricingRunOutcome::Optimal {
            report,
            batch,
            certified_lower_bound,
        })
    }

    fn validate_columns(&self, columns: &[TaskPricingColumn]) -> GanttResult<()> {
        for column in columns {
            if column.task_index >= self.task_count
                || column.executor_index >= self.executor_count
                || (column.cost.cost_sum.is_none() && !column.cost.items.is_empty())
                || column.cost.cost_sum.is_some_and(|value| !value.is_finite())
                || column
                    .cost
                    .items
                    .iter()
                    .any(|item| item.cost_quantity.is_some_and(|value| !value.is_finite()))
            {
                return Err(GanttError::InvalidInput {
                    message: "任务列索引或成本非法 / Invalid task-column indices or costs".into(),
                });
            }
        }
        Ok(())
    }

    fn rebuild_model(&mut self) -> GanttResult<()> {
        self.model.remove_constraints_by_group_id(self.group.id);
        let mut objective = vec![0.0; self.model.num_tokens()];
        for column in &self.algorithm.context.compilation.columns {
            if !self
                .algorithm
                .context
                .compilation
                .removed_columns
                .contains(&column.index)
            {
                objective[column.x_model_index] = column.cost.solver_cost(0.0);
            }
        }
        self.model
            .set_linear_objective(objective, ObjectiveCategory::Minimum);
        for (task, terms) in self
            .algorithm
            .context
            .compilation
            .task_compilation_terms
            .iter()
            .enumerate()
        {
            self.model
                .add_linear_constraint_with_metadata(
                    terms,
                    ConstraintRelation::Equal,
                    1.0,
                    &format!("task_compilation_{task}"),
                    Some(Arc::clone(&self.group)),
                    false,
                    0,
                    None,
                )
                .map_err(|error| GanttError::Calculation {
                    message: error.to_string(),
                })?;
        }
        for (executor, terms) in self
            .algorithm
            .context
            .compilation
            .executor_compilation_terms
            .iter()
            .enumerate()
        {
            self.model
                .add_linear_constraint_with_metadata(
                    terms,
                    ConstraintRelation::LessEqual,
                    1.0,
                    &format!("executor_compilation_{executor}"),
                    Some(Arc::clone(&self.group)),
                    false,
                    0,
                    None,
                )
                .map_err(|error| GanttError::Calculation {
                    message: error.to_string(),
                })?;
        }
        Ok(())
    }
}

/// 绑定任务资源域的一次显式定价服务 / Explicit pricing service bound to the task-resource domain.
pub struct BareTaskPricingAlgorithm<S>
where
    S: ColumnGenerationSolver,
{
    algorithm: ExplicitTaskPricingAlgorithm<S>,
    problem: BareSchedulingProblem,
}

impl<S> BareTaskPricingAlgorithm<S>
where
    S: ColumnGenerationSolver,
{
    /// 创建绑定问题快照的定价算法 / Create a pricing algorithm bound to a problem snapshot.
    pub fn new(
        problem: BareSchedulingProblem,
        max_iterations: usize,
        solver: S,
    ) -> GanttResult<Self> {
        let algorithm = ExplicitTaskPricingAlgorithm::new(
            problem.tasks.len(),
            problem.resources.len(),
            max_iterations,
            solver,
        )?;
        Ok(Self { algorithm, problem })
    }

    /// 替换求解器并保留当前模型身份 / Replace the solver while preserving the current model identity.
    pub fn replace_solver(&mut self, solver: S) {
        self.algorithm.replace_solver(solver);
    }

    /// 返回持有模型的稳定身份 / Return the stable identity of the owned model.
    pub fn model_identity(&self) -> u64 {
        self.algorithm.model_identity()
    }

    /// 执行一次带任务资源域校验的定价 / Run one pricing pass validated against the task-resource domain.
    pub fn run<P, F>(
        &mut self,
        initial_columns: Vec<TaskPricingColumn>,
        policy: &P,
        mut checkpoint: F,
    ) -> GanttResult<TaskPricingRunOutcome>
    where
        P: TaskCGPolicy,
        F: FnMut() -> bool,
    {
        self.validate_columns(&initial_columns, &mut checkpoint)?;
        let outcome = self
            .algorithm
            .run_once(initial_columns, policy, &mut checkpoint)?;
        if let TaskPricingRunOutcome::Optimal { batch, .. } = &outcome {
            self.validate_columns(&batch.columns, &mut checkpoint)?;
        }
        Ok(outcome)
    }

    fn validate_columns<F>(
        &self,
        columns: &[TaskPricingColumn],
        checkpoint: &mut F,
    ) -> GanttResult<()>
    where
        F: FnMut() -> bool,
    {
        let indices = columns
            .iter()
            .map(|column| (column.task_index, column.executor_index))
            .collect::<Vec<_>>();
        validate_task_pricing_indices_with_cancellation(&self.problem, &indices, || checkpoint())
            .map_err(compilation_error)
    }
}

fn compilation_error(error: BareCompilationError) -> GanttError {
    match error {
        BareCompilationError::InvalidInput { message } => GanttError::InvalidInput { message },
        BareCompilationError::AlreadyExists { message }
        | BareCompilationError::Modeling { message } => GanttError::Calculation { message },
        BareCompilationError::TaskNotFound { message }
        | BareCompilationError::ResourceNotFound { message }
        | BareCompilationError::NotFound { message } => GanttError::NotFound { message },
        BareCompilationError::ResourceExhausted { message } => GanttError::Calculation { message },
        BareCompilationError::Cancelled => GanttError::Cancelled,
    }
}

#[cfg(test)]
mod tests {
    use ospf_rust_core::error::{CoreError, SolverError};
    use ospf_rust_framework::solver::column_generation_solver::{FeasibleSolution, LPResult};
    use ospf_rust_framework::solver::framework_solve_options::FrameworkSolveOptions;

    use super::*;
    use crate::domain::bare_compilation::{BarePrecedence, BareResource, BareTask};
    use crate::domain::task::Cost;

    struct InfeasibleSolver;

    impl ColumnGenerationSolver for InfeasibleSolver {
        fn name(&self) -> &str {
            "infeasible-task-pricing"
        }

        fn solve_milp_with_options(
            &self,
            _: &ospf_rust_core::model::intermediate::LinearTriadModel,
            _: FrameworkSolveOptions,
        ) -> ospf_rust_core::error::Result<FeasibleSolution> {
            Err(unavailable())
        }

        fn solve_lp_with_options(
            &self,
            _: &ospf_rust_core::model::intermediate::LinearTriadModel,
            _: FrameworkSolveOptions,
        ) -> ospf_rust_core::error::Result<LPResult> {
            Err(unavailable())
        }

        fn solve_lp_report_with_options(
            &self,
            _: &ospf_rust_core::model::intermediate::LinearTriadModel,
            _: FrameworkSolveOptions,
        ) -> ospf_rust_core::error::Result<SolveReport<f64>> {
            SolveReport::builder(ProblemStatus::Infeasible, TerminationReason::Completed).build()
        }
    }

    struct EmptyPolicy;

    impl TaskCGPolicy for EmptyPolicy {
        fn generate_tasks(
            &self,
            _: &crate::domain::task_generation::TaskPricingRequest,
        ) -> GanttResult<Vec<TaskPricingColumn>> {
            Ok(Vec::new())
        }
    }

    fn unavailable() -> CoreError {
        CoreError::Solver(SolverError::NotAvailable(
            "test solver only supports LP reports".into(),
        ))
    }

    fn problem() -> BareSchedulingProblem {
        BareSchedulingProblem {
            name: "task-pricing".into(),
            tasks: vec![
                BareTask {
                    task_key: "t0".into(),
                    duration: 1.0,
                    earliest_start: 0.0,
                    deadline: None,
                    resource_requirements: vec![("r0".into(), 1.0)],
                    resource_demand_totals: None,
                },
                BareTask {
                    task_key: "t1".into(),
                    duration: 1.0,
                    earliest_start: 0.0,
                    deadline: None,
                    resource_requirements: vec![("r1".into(), 1.0)],
                    resource_demand_totals: None,
                },
            ],
            resources: vec![
                BareResource {
                    resource_key: "r0".into(),
                    capacity: 1.0,
                    availability: Vec::new(),
                    capacities: Vec::new(),
                },
                BareResource {
                    resource_key: "r1".into(),
                    capacity: 1.0,
                    availability: Vec::new(),
                    capacities: Vec::new(),
                },
            ],
            precedence_relations: Vec::<BarePrecedence>::new(),
            time_horizon: Some(10.0),
        }
    }

    fn column(task_index: usize, executor_index: usize) -> TaskPricingColumn {
        TaskPricingColumn {
            task_index,
            executor_index,
            cost: Cost::empty(),
        }
    }

    #[test]
    fn run_classifies_infeasible_lp_inside_the_rust_lifecycle() {
        let mut algorithm =
            BareTaskPricingAlgorithm::new(problem(), 100, InfeasibleSolver).unwrap();

        let outcome = algorithm
            .run(vec![column(0, 0)], &EmptyPolicy, || false)
            .unwrap();

        assert!(matches!(outcome, TaskPricingRunOutcome::Infeasible { .. }));
    }

    #[test]
    fn run_rejects_a_task_resource_pair_outside_the_problem_domain() {
        let mut algorithm =
            BareTaskPricingAlgorithm::new(problem(), 100, InfeasibleSolver).unwrap();

        let error = algorithm
            .run(vec![column(0, 1)], &EmptyPolicy, || false)
            .unwrap_err();

        assert!(matches!(
            error,
            GanttError::NotFound { message }
                if message.contains("not required by the task")
        ));
    }

    #[test]
    fn run_honors_a_checkpoint_before_mutating_the_local_model() {
        let mut algorithm =
            BareTaskPricingAlgorithm::new(problem(), 100, InfeasibleSolver).unwrap();

        let error = algorithm
            .run(vec![column(0, 0)], &EmptyPolicy, || true)
            .unwrap_err();

        assert!(matches!(error, GanttError::Cancelled));
    }
}
