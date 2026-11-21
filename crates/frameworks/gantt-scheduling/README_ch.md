# OSPF Rust Framework Gantt Scheduling

:us: [English](README.md) | :cn: 简体中文

## 简介

`ospf-rust-framework-gantt-scheduling` 是 Kotlin `ospf-kotlin-framework-gantt-scheduling` 的 Rust 迁移目标。它提供可复用 Gantt scheduling 领域框架基础、task/bunch compilation、resource/produce/capacity context、pricing graph 和 label search、迭代列生命周期、隔离 branch-and-price tree search，以及已有测试覆盖的小型 final-MILP branch-and-price flow。

## 作用范围

本 crate 拥有 task modeling、task compilation、bunch compilation、bunch generation、capacity scheduling、resource constraint、produce/consumption tracking、time infrastructure 和 application-level branch-and-price 编排等可复用排程内核。

明确非目标：

1. 业务专用请求 DTO、租户上下文、公式语言和项目运行时策略。
2. solver backend 安装、许可证管理或 backend plugin 所有权。
3. 并发 tree execution 和 solver-native node callback；本 crate 暴露 hook 给下游集成。

## 模块结构

| Rust 模块或目录 | Kotlin 边界 | 职责 |
| --- | --- | --- |
| [`src/domain/activity`](src/domain/activity/README_ch.md) | `3f15899` 的 `gantt-scheduling-domain-activity-context` | 有限候选、事务注册、事件库存、原域校验和完整审计的单次 MILP 服务。 |
| [`src/infrastructure`](src/infrastructure/README_ch.md) | `gantt-scheduling-infrastructure` | Time range、window、slot、duration range、working calendar、calendar policy、local date offset 和 render DTO。 |
| [`src/domain/task`](src/domain/task/README_ch.md) | `gantt-scheduling-domain-task-context` | Task、executor、assignment、task plan、task bunch、cost、solver value adapter、task-step graph 和 shadow-price key。 |
| [`src/domain/task_compilation`](src/domain/task_compilation/README_ch.md) | `gantt-scheduling-domain-task-compilation-context` | task-level MILP component、CP assignment/NoOverlap component、time variable、switch、makespan、solution analysis 和 limit/objective pipeline。 |
| [`src/domain/task_generation`](src/domain/task_generation/README_ch.md) | `gantt-scheduling-domain-task-generation-context` | 从 Kotlin 映射保留的 task-generation 扩展点。 |
| [`src/domain/bunch_compilation`](src/domain/bunch_compilation/README_ch.md) | `gantt-scheduling-domain-bunch-compilation-context` | task bunch 的 column-generation master problem、slot-based compilation、迭代列和 bunch solution。 |
| [`src/domain/bunch_generation`](src/domain/bunch_generation/README_ch.md) | `gantt-scheduling-domain-bunch-generation-context` | pricing graph、label-setting search、feasibility policy 和 slot-based bunch generation。 |
| [`src/domain/capacity_scheduling`](src/domain/capacity_scheduling/README_ch.md) | `gantt-scheduling-domain-capacity-scheduling-context` | capacity action、capacity/order compilation、capacity column、action bound 和 capacity solution。 |
| [`src/domain/resource`](src/domain/resource/README_ch.md) | `gantt-scheduling-domain-resource-context` | execution/storage/connection resource、resource usage、capacity、slack 和 resource limit。 |
| [`src/domain/produce`](src/domain/produce/README_ch.md) | `gantt-scheduling-domain-produce-context` | material demand、reserve、production task、produce usage、consumption usage 和 quantity objective。 |
| [`src/domain/common`](src/domain/common/README_ch.md) | shared Gantt domain helpers | constraint index 和 dynamic model lifecycle 兼容 alias。 |
| [`src/application`](src/application/README_ch.md) | `gantt-scheduling-application` | APS/MPS/LSP marker、column generation、branch-and-price algorithm、service constructor、hook 和 iteration state。 |

## 架构概览

本 crate 遵循 context / aggregation / pipeline 架构：

1. domain context 定义可复用排程实体，并向 `MetaModel` 注册变量、中间值、约束、目标和提取逻辑。
2. bunch compilation 是 column-generation master problem；bunch generation 是 pricing problem。
3. task compilation、capacity scheduling、resource 和 produce context 提供可复用 MILP component 与可选约束/目标族。
4. application algorithm 负责编排 LP/MILP 阶段、列生命周期、branch decision、hook 和状态恢复。

普通 MILP、RMP LP 和 final MILP 尽量共享 context 与 iterative compilation 入口，用于注册、加列、shadow-price 提取和 solution extraction。

`materialize_gantt_triad` 控制校验顺序、默认边界、松弛、变量引用检查和快照装配。
其宿主 `GanttTriadRuntime` 提供对象访问、集合、数值比较、回调与结果构造；该接口
不选择求解器，也不修改源模型。

## 核心概念

1. task 是可排程工作单元，包含 executor、time、duration、status 和可选 multi-step dependency graph。
2. task bunch 是分配给同一 executor 的有序路线/列。
3. bunch compilation 在 master problem 中选择列。
4. bunch generation 通过 pricing graph 和 label search 产生改进列。
5. dynamic model lifecycle 跟踪 warm-start state、column range、hidden/fixed/removed column 和 solver solution。

## Public API

| API | 职责 | 稳定性 |
| --- | --- | --- |
| `domain::task::{TaskTrait, ExecutorTrait, AssignmentPolicyTrait, TaskPlanTrait}` | 核心 task 与 assignment 抽象。 | migration |
| `domain::common::{GanttId, ExecutorIdTrait, TaskIdTrait, TaskPlanIdTrait}` | 强类型业务 ID 契约与默认字符串 newtype。 | migration |
| `domain::task::{TaskStepGraph, TaskStepTrait, BasicTaskStep, StepRelation}` | multi-step task dependency model。 | migration |
| `domain::task::{Cost, BunchCostPolicy, CostBreakdown, DefaultBunchCostPolicy}` | cost 与 reduced-cost policy surface。 | migration |
| `domain::task::{SolverValueAdapter, F64SolverValueAdapter}` | 泛型 solver value conversion 和 `f64` 边界。 | migration |
| `domain::task_compilation::{BasicTaskCompilationContext, IterativeTaskCompilationContext, NoOverlapConstraintProgrammingComponent, NoOverlapTask, Switch, SwitchCostMinimization, SwitchTimeMinimization}` | task compilation context、生产 CP assignment/NoOverlap snapshot 和 switch objective pipeline。 | migration |
| `domain::capacity_scheduling::{CapacityCompilation, CapacityOrderCompilation, CapacityColumn, CapacityColumnAggregation, CapacitySchedulingSolution}` | capacity scheduling 注册和提取。 | migration |
| `domain::bunch_compilation::{BasicBunchCompilationContext, IterativeBunchCompilationContext, BasicSlotBasedBunchCompilationContext, SlotBasedBunchCompilationContext, SlotBasedCapacityPreSolver, BunchEntry, BunchSolution}` | bunch master problem 和 slot-based column lifecycle。 | migration |
| `domain::bunch_generation::{SlotBasedBunchGenerator, BunchFeasibilityPolicy, BunchTaskCandidate, CapacityIntermediateValues}` | pricing 与 feasibility 扩展面。 | migration |
| `application::service::{create_bunch_branch_and_price, create_slot_bunch_branch_and_price, search_bunch_branch_and_price_with_fresh_model, search_bunch_branch_and_price_with_hooks}` | application helper constructor、slot capacity pre-solving 和 search 入口。 | migration |
| `application::algorithm::{BranchAndPriceTreeSearch, StrongBranchingStrategy, BranchCutCallback, BranchNodeCallback}` | 隔离 branch-and-price tree search hook。 | migration |
| `application::algorithm::{GanttTriadRuntime, materialize_gantt_triad, gantt_triad_upper_bound}` | 通过宿主协议有序校验和物化线性快照。 | migration |
| `domain::common::GanttDynamicModelLifecycle` | shared framework dynamic lifecycle 的兼容 alias。 | migration |
| `infrastructure::{CalendarPolicy, CompositeCalendarPolicy}` | calendar 扩展 policy surface。 | migration |

## 建模扩展点

扩展点包括：

1. `domain::bunch_generation::BunchFeasibilityPolicy` 注入 task、resource、produce、capacity 和业务可行性规则。
2. `domain::task::BunchCostPolicy` 注入 task、executor、connection、capacity 和软约束 cost formula。
3. `infrastructure::CalendarPolicy` 注入复杂班次、额外不可用区间、连接窗口和休息规则。
4. `domain::task::TaskStepGraph` 表达经过校验的 multi-step task dependency。
5. `domain::task_compilation::Switch` objective pipeline 支持 static-time 与可选 dynamic `TaskTime` switch path。
6. `domain::capacity_scheduling::CapacityCompilation` 和 `CapacityOrderCompilation` 支持 unordered/ordered capacity extraction。
7. `domain::bunch_compilation::SlotBasedBunchCompilationContext` 支持 capacity pre-solving、slot constraint lookup、slot-wise column addition 和 slot-wise bunch query。
8. `domain::common::ConstraintIndexMap` 支持稳定 shadow-price extraction。
9. `application::algorithm::BranchAndPriceTreeSearch` 暴露 strong branching、cut 和 node tracing hook。

本次列生成扩展还包括：

10. `domain::bunch_compilation::ExecutorSlotCompilationConstraint` 为每个 `(executor, slot)` 注册恰选一列约束。
11. `ConstraintIndexMap` 支持 executor-slot 对偶值；`BunchPricingRequest` 将 slot 对偶、固定/保留 group 和最小列配额传入定价策略。
12. `BranchGroupTracker` 按 `(executor, slot)` 跟踪分支状态，部分 slot 固定时不会误移除整个 executor。
13. `SlotBunchPricingRequest` 将时隙入口状态和分支限制传入时隙定价策略；`CapacityColumnSelectionConstraint` 支持产能列恰选约束及其对偶提取。

## 任务束主问题生命周期

`BunchEntry::id: BunchId` 区分任务覆盖相同的完整业务候选。
`IterativeBunchCompilation::configure_master` 可启用标准覆盖、取消、执行器选择行及自有费用目标。
注册、增列和带模型的退休操作均绑定原模型并以事务执行；真实变更刷新自有行与目标，不覆盖无关扩展。
退休及 `apply_lifecycle` 现在需要 `&mut MetaModel`，返回 `GanttResult<()>`。
生产提取校验完整当前后端矩阵、整数值及实际取消变量。任务束算法遵循模型目标方向，初始零费用不
终止定价，最终 MILP 失败向上传播。保留较早 incumbent 前必须在扩展后的模型重验，并丢弃旧证明。
API 迁移以及受管动态行与既有静态管道快照的区别见
[任务束编译](src/domain/bunch_compilation/README_ch.md)。

## 泛型数值边界

domain API 通过 `SolverValueAdapter` 使用泛型 solver-value 抽象。`F64SolverValueAdapter` 标记当前 `f64` solver 边界。solver conversion 集中在 context registration、application solver call 和 result extraction，不应散落在 domain logic 中。

## CP/NoOverlap 生产边界

`domain::task_compilation::NoOverlapConstraintProgrammingComponent` 是生产 CP model component。
`from_compilation` 入口接收 task/executor identity 和显式 `i64` 持续时长，在 immutable core
snapshot 中构造 assignment `ExactlyOne`、start variable，以及每个 `(task, executor)` 的
optional fixed-duration interval。每个 interval 使用对应 assignment literal 作为 presence，
并为每个 executor 建立独立的 `NoOverlap` constraint；它不选择或调用 solver。

该 snapshot 可由 offline exact solver 或 Gurobi/SCIP MIP-backed `ExactLowering` facade 求解。
原生 optional/variable-duration interval binding 仍为 `Unsupported`，Cumulative raw-handler
路径仍为 `Conditional`。Gantt differential 门禁通过生产 `from_compilation` snapshot 与对应
有限 MILP formulation 穷举比较，并覆盖不同 executor 上的并行 assignment；不再在测试中手写 CP model。

## 物理量边界

时间、持续时长、产能、资源数量、产量、消耗量、slack 和需求满足应使用 infrastructure time type、`ospf-rust-quantities` 物理量或明确 domain wrapper。裸 `f64` 限于 solver adapter、registration、extraction 和低层系数边界。

## 求解生命周期

已测试 slot branch-and-price application flow：

1. 预求解 capacity，并把 `CapacityIntermediateValues` 固化到 bunch-generation policy。
2. 为每个 branch node 构造新的 `MetaModel<f64>`。
3. 注册 bunch compilation context。
4. 求解 initial MILP。
5. 求解 RMP LP，并通过 context 提取 shadow price。
6. 通过 `BunchCGPolicy` 生成 slot bunch，并使用 `add_columns` 注册。
7. 求解 final MILP，并通过共享 context 提取 `BunchSolution`。
8. 在进入下一个 tree node 前恢复 application 和 context state。

multi-node tree search 优先使用 `solve_branch_node_with_fresh_model`，它会恢复 application state、dynamic lifecycle 和 compilation context，并在求解后丢弃 node-local `MetaModel`。

## 定价作用域与证据

task 和 bunch 定价均消费 `ospf_rust_framework::model::ColumnGenerationBatch`。
搜索完成、无改进证据、当前 RMP 最优和整数最优保持独立合同。
旧生成器一律返回启发式批次，即使候选为空也不能据此认证。

- `domain::task_generation::{TaskCGPolicy, TaskPricingRequest, TaskPricingColumn,
  TaskPricingDomain}` 提供任务-执行器定价。当前任务编译不含时隙；时隙零表示既有任务-执行器对，
  非零时隙直接拒绝，不会在注册时静默丢弃。
- `TaskColumnGenerationAlgorithm::solve_rmp_lp_report` 实际执行模型松弛，保留正常不可行、限时无
  incumbent 和取消报告。`accept_pricing_report` 接收原报告；`accept_pricing_lp` 还逐项核对旧式
  primal、目标和对偶投影没有被篡改。两者都不从裸外部对偶重建来源。
- task/bunch 请求从当前模型独立验证通过的 LP 证书重新计算有符号价格。等式对偶按 `le - ge`
  折叠，大于等于行只归一化一次符号；`row_duals` 保留所有原模型扩展行及显式零。
  未映射的隐藏编译行被拒绝。伪造的最优报告返回错误，不静默降级为启发式。
- context 声明 `pricing_domain` 和 `pricing_revision`；task context 可通过 `task_pricing_rows`
  适配下游 pipeline 行名。自定义 context 的修订必须覆盖所有影响定价的业务变化；缺省实现不认证
  完整域。修订只是附加生命周期防护，不能代替实际模型绑定的 LP 来源验证。
  task context 只有在外部策略回调前的同一只读阶段内，这些投影不会发生内部变化时，才可启用
  `pricing_state_is_stable`。默认值为 false，仍逐次复核；基础 context 显式启用，每个阶段精确编码
  所观测的公开列/项/生命周期状态，不依赖会漏掉直接字段写入的递增计数。修订只是不可解析的相等性令牌，不是持久化 ID；
  不跨策略回调或新请求复用投影。
- 只有匹配的穷尽无改进批次与可靠当前 LP 证书同时成立，才产生 `certified_lower_bound`。
  局部域、固定、保留列、子域组合覆盖缺失、预算及中断均不能认证完整域。每次调用生成新请求身份。
  该界只认证完整定价域 LP，不认证全局整数最优。
- `add_priced_columns` 复用既有 context 注册生命周期；任务索引和全部成本有限性在整批注册前检查。
  context/model 改变使任务定价证据失效；公开价格缓存的改写不能替换证书中实际使用的价格。

这些入口不新增第二套任务建模内核或私有求解循环。`TaskPricingColumn<V>` 保留领域数值类型，
既有任务编译与定价策略边界仍使用 `f64`；其他精确数值 feature 不扩大运行时单位序列化承诺。

## 输出

`BunchSolution` 及相关 bunch scheduling 输出包含 selected bunch、task assignment、canceled task、executor assignment 和 total cost。`CapacitySchedulingSolution` 包含 capacity column 和每个 time slot 的 production action。iteration 与 branch-search 输出记录 LP/IP objective、node status、branch decision、incumbent state 和 trace hook。

## 使用方式

```rust,ignore
use ospf_rust_framework_gantt_scheduling::application::service::{
    create_bunch_branch_and_price,
    search_bunch_branch_and_price_with_fresh_model,
};

let algorithm = create_bunch_branch_and_price(config);
let result = search_bunch_branch_and_price_with_fresh_model(algorithm, input)?;
```

## 本地验证

```powershell
cargo check -p ospf-rust-framework-gantt-scheduling
cargo test -p ospf-rust-framework-gantt-scheduling
cargo check -p ospf-rust-framework-gantt-scheduling --features serde
```

## 当前边界

`extract_bunch_schedule` 按顺序检查模型和求解器，选择有限列或编译模型恢复
路径，并通过宿主协议装配返回快照。取消参数校验由调用方边界负责。

`route_task_schedule` 控制任务提取时的模型与问题注册、求解器结果、取消状态、
活跃列选择以及有限列或编译模型分支。时限、取消类型和进度回调可调用性仍由
Python 公开边界校验。

`publish_bunch_solutions` 选择有限列或编译模型路径，并按顺序检查结果和
发布束方案快照。宿主运行时提供求解调用、迭代、对象构造和错误协议；该入口
不证明定价域完整性或全局最优性。

`recover_finite_bunch` 按既定顺序校验报告、检查选中列的任务覆盖、恢复排程并
发布结果快照。`finite_bunch_task_uncovered` 通过宿主迭代、哈希和相等协议
逐任务重建覆盖集合。这些操作仅针对给定的有限列，不证明定价域完整性或连续日历。

`prepare_task_shadow_input` 按顺序校验任务数和约束索引，再按约束名称顺序准备对偶值。
`TaskShadowInputRuntime` 提供宿主集合、数值和惰性回调协议，并保留宿主错误。
此输入准备不证明对偶证书的来源。

`refresh_task_shadow_prices` 按既定顺序选择模型与求解器、保存求解前快照、
检查取消及 LP 状态和证书、验证源行、选择任务数并发布价格。
`TaskShadowSolveRuntime` 提供宿主的求解器、对象和结果协议；价格发布仍依赖
调用方验证证书与模型身份。

`BunchBranchAndPriceAlgorithm::run_report` 复用同一循环，保留初始不可行、限时无 incumbent、取消和中断的
结构化报告；后端/数值技术失败及非法 incumbent 仍返回错误。报告最多覆盖当前有限主问题，不自动成为完整定价域证明。
Demo4 的恢复应用通过迭代 context 和不可变业务目录接入本循环，详见
[恢复应用说明](../../../apps/example/src/framework/demo4/README_ch.md)。

1. 普通 MILP、RMP LP 和 final MILP 共享 context 与 iterative compilation 入口，用于注册、加列、shadow-price extraction 和 solution extraction。solver conversion 仍在 application 层。
2. multi-step task graph 作为 domain extension model 暴露；既有 single-step task compilation 保持不变。
3. slot-based bunch compilation 当前使用共享 `MetaModel<f64>` solver 边界和可插拔 capacity pre-solver trait。
4. capacity scheduling 与 task switch registration 使用共享 core variable-range、solution、function-symbol 和 objective-pipeline interface，而不是 Gantt-local lifecycle shim。
5. native solver warm start 仍是 adapter 能力。shared lifecycle 把缓存的 solver-order solution 写入 `MetaModel`；Gurobi adapter 已能把 token result 映射到 native `Start`。
6. 并发 tree execution 和 solver-native node callback 仍在本 crate 之外，但 branch-and-price search 暴露 strong-branching、cut 和 node callback trait 给下游集成。
7. complex shift calendar 和 custom cost formula 已通过标准 policy extension point 支持，并有最小测试覆盖。

详细迁移目标、清单和验收标准应与本节当前边界清单以及 Kotlin Gantt Scheduling README 保持一致。

Branch-and-price 精确门禁消费共享 `SolveReport` 与 certificate helper。limit 返回的 incumbent 只能作为
候选解保留，不能关闭 node bound。详见[统一求解合同](../../core/README_ch.md#统一求解合同)和
[native 矩阵](../../core/README_ch.md#solver-原生验收矩阵)。

## 相关模块

- [根 README](../../../README_ch.md)
- [Gantt application README](src/application/README_ch.md)
- [Gantt domain README](src/domain/README_ch.md)
- [Kotlin Gantt Scheduling README](../../../../ospf-kotlin/ospf-kotlin-framework-gantt-scheduling/README_ch.md)
