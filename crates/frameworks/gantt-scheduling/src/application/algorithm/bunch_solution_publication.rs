//! 束编组方案的选择与发布。 / Selection and publication of bunch solutions.

/// 发布期间由宿主保留的局部值。 / Host locals retained during publication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum BunchPublicationLocal {
    /// 求解器结果。 / Solver result.
    SolverResult,
    /// 求解器名称。 / Solver name.
    Solver,
    /// 有限列选择结果。 / Finite-column selection result.
    Selected,
    /// 有限列快照。 / Finite-column snapshot.
    Selection,
    /// 求解报告。 / Solve report.
    Report,
    /// 报告校验结果。 / Report validation result.
    Validation,
    /// 编译模型结果。 / Compiled-model result.
    Triad,
    /// 最终求解结果。 / Final-solve result.
    Solved,
    /// 忽略的求解结果字段。 / Ignored solve-output field.
    Ignored,
    /// 已选列。 / Selected columns.
    Columns,
}

/// 束方案发布的宿主结果、求解及迭代协议。 / Host result, solve and iteration protocols for publication.
pub trait BunchPublicationRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留局部值。 / Retain a local value.
    fn remember(
        &mut self,
        local: BunchPublicationLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 检查模型是否注册。 / Check whether a model is registered.
    fn has_model(&mut self) -> Result<bool, Self::Error>;
    /// 创建未注册错误。 / Construct the unregistered-model failure.
    fn unregistered(&mut self) -> Result<Self::Value, Self::Error>;
    /// 是否使用调用方求解器。 / Whether the caller's solver is selected.
    fn external_mode(&mut self) -> Result<bool, Self::Error>;
    /// 用调用方求解器发布束方案。 / Publish bunch solutions using the caller's solver.
    fn external(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取求解器结果。 / Require the solver result.
    fn solver(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射绑定失败。 / Map a binding failure.
    fn mapped_failure(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 判断是否有活动列。 / Check whether active columns exist.
    fn has_active_columns(&mut self) -> Result<bool, Self::Error>;
    /// 求解有限列。 / Solve the finite columns.
    fn select(&mut self, solver: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 解包选择结果。 / Unpack the selection result.
    fn unpack_selection(
        &mut self,
        value: Self::Value,
    ) -> Result<(Self::Value, Self::Value), Self::Error>;
    /// 校验报告。 / Validate the report.
    fn validate_report(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取最终模型。 / Read the final model.
    fn triad(&mut self) -> Result<Self::Value, Self::Error>;
    /// 求解最终模型。 / Solve the final model.
    fn solve(
        &mut self,
        solver: &Self::Value,
        triad: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 解包最终求解结果。 / Unpack the final solve output.
    fn unpack_solve(
        &mut self,
        value: Self::Value,
    ) -> Result<(Self::Value, Self::Value, Self::Value), Self::Error>;
    /// 解析成功结果构造器。 / Resolve the success-result constructor.
    fn success_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 解析元组构造器。 / Resolve the tuple constructor.
    fn tuple_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 依据来源创建束方案生成器。 / Create a bunch-solution generator for the source.
    fn solutions_generator(
        &mut self,
        source: &Self::Value,
        selection: bool,
    ) -> Result<Self::Value, Self::Error>;
    /// 调用宿主元组构造器。 / Call the host tuple constructor.
    fn materialize(
        &mut self,
        constructor: &Self::Value,
        generator: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 发布成功结果。 / Publish the success result.
    fn success(
        &mut self,
        constructor: &Self::Value,
        value: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按既有优先级选择并发布束方案。 / Select and publish bunch solutions in the established order.
pub fn publish_bunch_solutions<R: BunchPublicationRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    if !runtime.has_model()? {
        return runtime.unregistered();
    }
    if runtime.external_mode()? {
        return runtime.external();
    }
    let solver_result = runtime.solver()?;
    runtime.remember(BunchPublicationLocal::SolverResult, &solver_result)?;
    if runtime.failed(&solver_result)? {
        return Ok(solver_result);
    }
    let solver = runtime.unwrap(&solver_result)?;
    runtime.remember(BunchPublicationLocal::Solver, &solver)?;
    let (source, selection) = if runtime.has_active_columns()? {
        let selected = runtime.select(&solver)?;
        runtime.remember(BunchPublicationLocal::Selected, &selected)?;
        if runtime.failed(&selected)? {
            return runtime.mapped_failure(&selected);
        }
        let values = runtime.unwrap(&selected)?;
        let (selection, report) = runtime.unpack_selection(values)?;
        runtime.remember(BunchPublicationLocal::Selection, &selection)?;
        runtime.remember(BunchPublicationLocal::Report, &report)?;
        let validation = runtime.validate_report(&report)?;
        runtime.remember(BunchPublicationLocal::Validation, &validation)?;
        if runtime.failed(&validation)? {
            return Ok(validation);
        }
        (selection, true)
    } else {
        let triad = runtime.triad()?;
        runtime.remember(BunchPublicationLocal::Triad, &triad)?;
        if runtime.failed(&triad)? {
            return runtime.mapped_failure(&triad);
        }
        let solved = runtime.solve(&solver, &triad)?;
        runtime.remember(BunchPublicationLocal::Solved, &solved)?;
        if runtime.failed(&solved)? {
            return Ok(solved);
        }
        let values = runtime.unwrap(&solved)?;
        let (first, columns, last) = runtime.unpack_solve(values)?;
        runtime.remember(BunchPublicationLocal::Ignored, &first)?;
        runtime.remember(BunchPublicationLocal::Columns, &columns)?;
        runtime.remember(BunchPublicationLocal::Ignored, &last)?;
        drop(first);
        (columns, false)
    };
    let ok = runtime.success_constructor()?;
    let tuple = runtime.tuple_constructor()?;
    let generator = runtime.solutions_generator(&source, selection)?;
    let solutions = runtime.materialize(&tuple, &generator)?;
    drop(generator);
    drop(tuple);
    runtime.success(&ok, &solutions)
}

/// 单个束方案与任务分配的宿主协议。 / Host protocols for one bunch solution and task assignment.
pub trait BunchSolutionItemRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 解析束方案构造器。 / Resolve the bunch-solution constructor.
    fn solution_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 读取束键。 / Read the bunch key.
    fn bunch_key(&mut self, column: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 解析元组构造器。 / Resolve the tuple constructor.
    fn tuple_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 创建任务分配生成器。 / Create the task-assignment generator.
    fn assignments_generator(&mut self, column: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 调用宿主元组构造器。 / Call the host tuple constructor.
    fn materialize(
        &mut self,
        constructor: &Self::Value,
        generator: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 读取费用。 / Read the cost.
    fn cost(&mut self, column: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取资源键。 / Read the resource key.
    fn resource_key(&mut self, column: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 构造束方案快照。 / Construct a bunch-solution snapshot.
    fn solution(
        &mut self,
        constructor: &Self::Value,
        key: &Self::Value,
        assignments: &Self::Value,
        cost: &Self::Value,
        resource: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 解析任务分配构造器。 / Resolve the task-assignment constructor.
    fn assignment_constructor(&mut self) -> Result<Self::Value, Self::Error>;
    /// 构造任务分配快照。 / Construct a task-assignment snapshot.
    fn assignment(
        &mut self,
        constructor: &Self::Value,
        key: &Self::Value,
        start: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按宿主属性和回调次序构造单个束方案。
/// Construct one bunch solution in host attribute and callback order.
pub fn build_bunch_solution<R: BunchSolutionItemRuntime>(
    runtime: &mut R,
    column: &R::Value,
) -> Result<R::Value, R::Error> {
    let constructor = runtime.solution_constructor()?;
    let key = runtime.bunch_key(column)?;
    let tuple = runtime.tuple_constructor()?;
    let generator = runtime.assignments_generator(column)?;
    let assignments = runtime.materialize(&tuple, &generator)?;
    drop(generator);
    drop(tuple);
    let cost = runtime.cost(column)?;
    let resource = runtime.resource_key(column)?;
    let solution = runtime.solution(&constructor, &key, &assignments, &cost, &resource);
    drop(key);
    drop(assignments);
    drop(cost);
    drop(resource);
    drop(constructor);
    solution
}

/// 按宿主回调构造单个任务分配。 / Construct one task assignment using the host callback.
pub fn build_bunch_assignment<R: BunchSolutionItemRuntime>(
    runtime: &mut R,
    key: &R::Value,
    start: &R::Value,
) -> Result<R::Value, R::Error> {
    let constructor = runtime.assignment_constructor()?;
    runtime.assignment(&constructor, key, start)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host(Vec<&'static str>);

    impl BunchSolutionItemRuntime for Host {
        type Error = ();
        type Value = &'static str;

        fn solution_constructor(&mut self) -> Result<Self::Value, ()> {
            self.0.push("constructor");
            Ok("constructor")
        }
        fn bunch_key(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.0.push("key");
            Ok("key")
        }
        fn tuple_constructor(&mut self) -> Result<Self::Value, ()> {
            self.0.push("tuple");
            Ok("tuple")
        }
        fn assignments_generator(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.0.push("generator");
            Ok("generator")
        }
        fn materialize(&mut self, _: &Self::Value, _: &Self::Value) -> Result<Self::Value, ()> {
            self.0.push("assignments");
            Ok("assignments")
        }
        fn cost(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.0.push("cost");
            Ok("cost")
        }
        fn resource_key(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.0.push("resource");
            Ok("resource")
        }
        fn solution(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            self.0.push("solution");
            Ok("solution")
        }
        fn assignment_constructor(&mut self) -> Result<Self::Value, ()> {
            self.0.push("assignment-constructor");
            Ok("constructor")
        }
        fn assignment(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            self.0.push("assignment");
            Ok("assignment")
        }
    }

    #[test]
    fn publication_preserves_item_and_callback_order() {
        let mut host = Host(Vec::new());
        assert_eq!(build_bunch_solution(&mut host, &"column"), Ok("solution"));
        assert_eq!(
            host.0,
            [
                "constructor",
                "key",
                "tuple",
                "generator",
                "assignments",
                "cost",
                "resource",
                "solution",
            ]
        );
        host.0.clear();
        assert_eq!(
            build_bunch_assignment(&mut host, &"key", &"start"),
            Ok("assignment")
        );
        assert_eq!(host.0, ["assignment-constructor", "assignment"]);
    }
}
