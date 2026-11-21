# 应用层算法

:us: [English](README.md) | :cn: 简体中文

本目录放置应用层求解算法。算法负责协调模型生命周期、定价、分支和策略决策，具体建模注册仍由 domain 模块负责。

## 职责

- 编排任务级和任务束级模型生命周期，但不持有领域表达式。
- 运行列生成迭代、branch-and-price 搜索、回调和可选强分支。
- 将搜索策略、hook 和迭代状态保持在 application 边界附近。

## 模块

- `policy.rs`：可复用的列生成策略配置。
- `task_column_generation.rs`：任务级列生成算法。
- `finite_task_pool.rs`：固定窗口有限任务候选池生命周期及运行时适配接口。
- `finite_task_pricing.rs`：按公开浮点价格精确比较任务候选。
- `finite_task_shadow_prices.rs`：有限任务池源行对偶的有序校验和任务价格提取。
- `task_shadow_consumer.rs`：通过宿主集合和错误协议有序消费任务价格。
- `task_service_state.rs`：任务服务价格、证书、迭代和有限池状态，以及刷新结果的有序发布。
- `triad_snapshot.rs`：通过宿主协议有序校验和物化线性模型快照。
- `bunch_column_generation.rs`：任务束级列生成与 branch-and-price 适配。
- `bunch_final_solve.rs`：束编组编译模型求解与报告检查的有序流程。
- `bunch_schedule_extraction.rs`：束调度路径选择及快照发布的有序流程。
- `bunch_shadow_refresh.rs`：束 LP 松弛、源行价格提取、当前模型校验和发布的有序流程。
- `bunch_solution_publication.rs`：束方案路径选择及快照构造的有序流程。
- `finite_bunch_recovery.rs`：有限束列覆盖检查和排程恢复的有序流程。
- `finite_bunch_selection.rs`：有限束列求解的有序编排与报告发布检查。
- `branch_and_price.rs`：branch-and-price 树搜索、分支决策、节点回调、cut 回调和强分支扩展点。

## 公共 API

- `ColumnGenerationPolicy`
- `TaskColumnGenerationAlgorithm`
- `FiniteTaskCandidate`、`FiniteTaskPoolRuntime`、`FiniteTaskPoolStop`、`run_finite_task_pool`
- `FiniteTaskCertificatePricingRuntime`、`price_certified_finite_task_candidates`
- `FiniteTaskPricingError`、`classify_finite_task_columns`
- `FiniteTaskShadowSnapshot`、`FiniteTaskShadowError`、`PreparedFiniteTaskShadowPrices`、`prepare_finite_task_shadow_prices`、`TaskShadowRowError`、`extract_task_shadow_prices_flt64`
- `TaskShadowConsumerKind`、`TaskShadowConsumerLocal`、`TaskShadowConsumerRuntime`、`consume_task_shadow_prices`
- `TaskServiceState`、`TaskShadowRefreshRuntime`、`publish_task_shadow_refresh`
- `GanttTriadRuntime`、`GanttTriadSnapshot`、`GanttTriadLocal`、`GanttTriadLiteral`、`GanttTriadCollection`、`GanttTriadAllowed`、`GanttTriadInvalid`、`materialize_gantt_triad`、`gantt_triad_upper_bound`
- `BunchShadowExtractionRuntime`、`BunchShadowRefreshRuntime`、`extract_bunch_shadow_prices`、`refresh_bunch_shadow_prices`
- `BunchFinalSolveLocal`、`BunchFinalSolveInvalid`、`BunchFinalSolveRuntime`、`solve_bunch_final`
- `BunchScheduleLocal`、`BunchScheduleRuntime`、`extract_bunch_schedule`
- `TaskScheduleLocal`、`TaskScheduleExtractionRuntime`、`route_task_schedule`
- `BunchPublicationLocal`、`BunchPublicationRuntime`、`BunchSolutionItemRuntime`、`publish_bunch_solutions`、`build_bunch_solution`、`build_bunch_assignment`
- `FiniteBunchRecoveryLocal`、`FiniteBunchRecoveryRuntime`、`FiniteBunchCoverageRuntime`、`recover_finite_bunch`、`finite_bunch_task_uncovered`
- `FiniteBunchLocal`、`FiniteBunchSelectionRuntime`、`select_finite_bunch`、`FiniteBunchReportInvalid`、`FiniteBunchReportRuntime`、`validate_finite_bunch_report`
- `BunchBranchAndPriceAlgorithm`
- `BunchCGPolicy`
- `BranchAndPriceTreeSearch`
- `BranchSearchConfig`
- `BranchSearchHooks`
- `StrongBranchingStrategy`
- `BranchCutCallback`
- `BranchNodeCallback`

## 扩展点

本目录的算法应编排既有 context 与 service。它们可以管理生命周期快照、warm start 状态、节点搜索顺序和回调分发，但领域约束与目标应保留在 `src/domain` 中。

`run_finite_task_pool` 通过 `FiniteTaskPoolRuntime` 驱动有序批次；运行时提供模型构建、认证定价、发布、取消和宿主时钟。运行时须按请求释放未发布模型，并原子提交已构建批次。候选值可使用泛型宿主句柄或快照，传给求解适配器的时间以秒为单位。有限池耗尽只针对输入候选，不代表完整定价域或整数最优性已获证明。

`classify_finite_task_columns` 将候选成本和公开浮点对偶作为精确二进制有理数比较，采用最小化严格阈值。该入口不校验证书，不能代替绑定模型的认证定价。

`prepare_finite_task_shadow_prices` 通过调用方提供的证书接口读取当前源行身份，保留源行顺序和首个提供方错误，再校验求解前导出快照及解向量长度。调用方须在构造 `FiniteTaskShadowSnapshot` 前校验导出结构，并确保价格提供方校验证书来源。准备结果提供完整源行对偶，并通过既有任务编译上下文按任务编号顺序提取价格；未显式指定任务数时，调用方可先按宿主字符串协议推断任务数。

`extract_task_shadow_prices_flt64` 是任务价格的求解器数值边界。提供行名时，它依次拒绝重复源索引、数量不匹配以及重复或未知行名；对偶按给定行顺序关联，源索引稀疏也适用。不提供行名时直接使用原索引，保留共享索引及越界索引的既有行为。此裸数值入口不证明证书来源。

`consume_task_shadow_prices` 收集当前约束名、拒绝未知对偶、选择任务数、构建行索引，并按宿主排序顺序返回任务价格。公开入口即使显式指定任务数也会先推断；三元组入口仅在未指定时推断，并通过宿主映射指定的提取失败。运行时提供集合、格式化、回调和错误协议；该消费入口不证明对偶证书来源。

`TaskServiceState` 使用宿主提供的值类型持有已发布价格、完整对偶、证书、迭代值和有限池标志。替换和重置方法返回旧值，供宿主在状态锁外释放。`publish_task_shadow_refresh` 按既有发布次序调用运行时，包括宿主数值递增和上限比较；中途出错时保留此前已发布的状态。

`materialize_gantt_triad` 按顺序校验目标、变量、约束及引用的变量名，再将有序字段交给 `GanttTriadRuntime::success`。缺省下界取零；`gantt_triad_upper_bound` 对未指定上界的二元变量取一，对其他类型使用宿主的无穷值。松弛会将输出变量类型设为连续，同时保留原来的上界规则。运行时提供宿主属性、集合、数值、结果和错误协议；算法不负责注册领域模型或选择求解器。

`refresh_bunch_shadow_prices` 导出并求解最初获取的模型，按源行顺序读取对偶，再以当前模型的三元组校验价格。求解或读取价格期间的回调可以替换当前模型。运行时保留宿主对象、数值、集合、结果和取消协议；后续回调失败时保留此前已发布的状态。`extract_bunch_shadow_prices` 单独校验当前约束名称并复制输入的真实对偶。

`solve_bunch_final` 控制模型与取消检查、编译模型求解、报告校验、解值数量比较及选中束列提取。运行时提供宿主结果、比较、集合与错误协议；调用方提供模型和求解器，该函数不认证全局最优性。

`extract_bunch_schedule` 检查模型与问题注册和求解器结果，再选择有限束列恢复或编译模型求解与恢复。宿主提供字段、构造器、结果和错误协议；取消参数校验由调用方边界负责。

`route_task_schedule` 检查模型与问题注册、求解器结果和取消状态，再选择有限任务列或编译模型提取。求解器失败保留原结果身份，triad 失败只在编译路径映射，宿主保留原局部值以维持异常和对象生命周期语义。时限、取消类型和进度回调可调用性检查留在公开入口边界。

`publish_bunch_solutions` 选择有限列或编译模型路径，按顺序检查结果，并通过宿主运行时构造束方案和任务分配快照；宿主提供迭代、构造器和错误协议。`recover_finite_bunch` 校验报告及任务覆盖后发布恢复的排程；`finite_bunch_task_uncovered` 使用宿主迭代、哈希和相等协议。两者只处理给定的有限列，不认证完整定价域。

`select_finite_bunch` 控制问题与单位检查、求解调用、取消、不可行判断、报告校验和选中列提取的顺序。`validate_finite_bunch_report` 按解存在性、终止状态和目标值的次序检查报告。运行时提供宿主对象、回调、结果和错误协议；这两个函数不认证最优性，也不选择求解器。

`price_certified_finite_task_candidates` 先准备候选系数，再读取定价证据，要求宿主按当前模型身份核对证据后才执行认证定价。宿主回调保留其值、错误和数值协议。

## 生命周期与数据流

列生成算法创建或刷新主问题模型，向 pricing service 请求新列，记录迭代快照，并在满足 policy 阈值后停止。branch-and-price 将任务束列生成流程包在节点选择、分支决策、cut 和 callback hook 之上。

## 验证

运行 `cargo test -p ospf-rust-framework-gantt-scheduling --lib`，重点关注 task column generation、bunch column generation 和 branch-and-price 测试。

## 相关目录

- [`../service`](../service/README_ch.md)
- [`../../domain/bunch_compilation`](../../domain/bunch_compilation/README_ch.md)
- [`../../domain/bunch_generation`](../../domain/bunch_generation/README_ch.md)
- [`../../domain/task_compilation`](../../domain/task_compilation/README_ch.md)
