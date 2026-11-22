# 任务编译

:us: [English](README.md) | :cn: 简体中文

本目录包含任务编译模型组件、context 封装和限制 pipeline，对应 Kotlin `gantt-scheduling-domain-task-compilation-context`。

## 职责

- 向 `MetaModel` 注册任务分配变量和切换变量。
- 构建时间变量、完工时间和解摘要结构。
- 将 solver 解分析回任务排程结果。
- 提供延迟、提前、成本、完工时间和切换行为的约束与目标 pipeline。

## 模块

- `adapter.rs`：变量数组辅助和表达式构造。
- `context.rs`：任务编译上下文和聚合封装。
- `constraint_programming.rs`：生产 CP assignment/NoOverlap model component。
- `iterative.rs`：迭代编译状态。
- `model.rs`：编译、任务时间、完工时间、切换和解模型。
- `objective.rs`：共享任务目标名称及宿主协议校验。
- `service/limits.rs`：约束和目标 pipeline。
- `service/mod.rs`：服务层重导出和分析器。

## 公共 API

- `Compilation`
- `NoOverlapConstraintProgrammingComponent`
- `NoOverlapTask`
- `TaskTime`
- `Makespan`
- `Switch`
- `TaskSolution`
- `TaskSolutionSummary`
- `TaskTimeInfo`
- `TaskCompilationObjective`、`TaskObjectiveValidationRuntime`、`validate_task_objective`
- `SolutionAnalyzer`
- `IterativeTaskCompilation`
- `IterativeTaskCompilationContext`
- `BasicTaskCompilationContext`
- `TaskCompilationConstraint`
- `ExecutorCompilationConstraint`
- `TaskConflictConstraint`
- `TaskTimeConflictConstraint`
- `TaskDelayTimeConstraint`
- `TaskAdvanceTimeConstraint`
- `TaskOverMaxDelayTimeConstraint`
- `TaskOverMaxAdvanceTimeConstraint`
- `TaskDelayLastEndTimeConstraint`
- `TaskAdvanceEarliestEndTimeConstraint`
- `TaskExecutorCostMinimization`
- `TaskCostMinimization`
- `MakespanMinimization`
- `SwitchCostMinimization`
- `SwitchTimeMinimization`
- `TaskDelayTimeMinimization`
- `TaskAdvanceTimeMinimization`
- `ExecutorCostMinimization`
- `ExecutorLeisureMinimization`

## 扩展点

任务编译行为通过 compilation context、iterative compilation state、solution analyzer，以及 assignment、conflict、time、cost、makespan、switch 相关 limit pipeline 扩展。任务词汇保留在 `task`，任务束级列保留在 `bunch_compilation`。

`TaskCompilationObjective` 统一定义任务编译和有限任务模型使用的 `rank` 与 `makespan_cost` 名称。`from_name` 按 Rust 字符串精确选择目标；`validate_task_objective` 将同一组名称交给宿主执行成员判断和错误处理，在转换其他模型输入之前保留宿主的比较和格式化协议。

CP component 是独立的 model-component 边界：`from_compilation` 将 task/executor identity 和显式
`i64` 持续时长转换为 immutable core snapshot，其中包含 assignment `ExactlyOne`、fixed-duration
interval 和 `NoOverlap`。solver 选择与 `ExactLowering` 保留在 domain module 外；原生 optional/
variable-duration interval 为 `Unsupported`，Cumulative raw handler 为 `Conditional`。

## 生命周期与数据流

compilation context 将 assignment、timing、switch 和 makespan 变量注册到 `MetaModel`；iterative context 维护动态编译状态；limit pipeline 添加约束和目标；analyzer 将 solver value 转换为 task solution 与 summary。

`IterativeTaskCompilation` 在首次注册时绑定 `MetaModel` 的生命周期身份，重复注册同一模型是幂等的，跨模型复用会返回结构化错误。加列整批经模型事务提交；删列先拒绝未知或已退休索引，再在事务内把旧变量固定为零、移除目标项、更新累计表达式并重建中间符号。退役列不会复用身份，同一任务-执行器对重新加入时取得新列编号和模型变量。

CP 路径遵循相同的 ownership 边界：task-compilation component 构造 snapshot，application
提供 CP solver，并消费统一 `SolveReport`。

## 验证

修改 task variable registration、iterative state、limit pipeline 或 solution analysis 时运行 `cargo test -p ospf-rust-framework-gantt-scheduling --lib`。

## 相关目录

- [`../task`](../task/README_ch.md)
- [`../capacity_scheduling`](../capacity_scheduling/README_ch.md)
- [`../../application/algorithm`](../../application/algorithm/README_ch.md)
