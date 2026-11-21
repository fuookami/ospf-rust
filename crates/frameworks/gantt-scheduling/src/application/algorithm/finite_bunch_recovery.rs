//! 有限束列解恢复与任务覆盖判断。 / Finite-bunch recovery and task coverage.

/// 恢复期间由宿主保留的局部值。 / Host locals retained during recovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum FiniteBunchRecoveryLocal {
    /// 问题结果。 / Problem result.
    Problem,
    /// 注册的问题。 / Registered problem.
    Registered,
    /// 列选择结果。 / Selection result.
    Selected,
    /// 已选择的列。 / Selected columns.
    Selection,
    /// 求解报告。 / Solve report.
    Report,
    /// 报告校验结果。 / Report validation result.
    Validation,
    /// 恢复结果。 / Recovery result.
    Recovered,
    /// 已恢复的排程。 / Recovered schedule.
    Recovery,
    /// 排程条目。 / Schedule entries.
    Entries,
    /// 完工时间。 / Makespan.
    Makespan,
}

/// 恢复流程使用的宿主对象与结果协议。 / Host object and result protocols for recovery.
pub trait FiniteBunchRecoveryRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;

    /// 保留局部值。 / Retain a local value.
    fn remember(
        &mut self,
        local: FiniteBunchRecoveryLocal,
        value: &Self::Value,
    ) -> Result<(), Self::Error>;
    /// 获取问题结果。 / Require the problem result.
    fn require_problem(&mut self) -> Result<Self::Value, Self::Error>;
    /// 判断结果是否失败。 / Check whether a result failed.
    fn failed(&mut self, value: &Self::Value) -> Result<bool, Self::Error>;
    /// 解包结果。 / Unwrap a result.
    fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 映射绑定失败。 / Map a binding failure.
    fn mapped_failure(&mut self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 求解并选择束列。 / Solve and select bunch columns.
    fn select(&mut self) -> Result<Self::Value, Self::Error>;
    /// 按宿主协议解包选择结果。 / Unpack the selection through the host protocol.
    fn unpack_selection(
        &mut self,
        value: Self::Value,
    ) -> Result<(Self::Value, Self::Value), Self::Error>;
    /// 校验报告。 / Validate the report.
    fn validate_report(&mut self, report: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 判断是否有未覆盖任务。 / Check whether any task is uncovered.
    fn uncovered(
        &mut self,
        problem: &Self::Value,
        selection: &Self::Value,
    ) -> Result<bool, Self::Error>;
    /// 创建未覆盖任务的错误。 / Construct the uncovered-task failure.
    fn uncovered_failure(&mut self) -> Result<Self::Value, Self::Error>;
    /// 恢复选中列。 / Recover the selected columns.
    fn recover(
        &mut self,
        problem: &Self::Value,
        selection: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 转换排程条目。 / Convert schedule entries.
    fn entries(&mut self, recovery: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取完工时间。 / Read the makespan.
    fn makespan(&mut self, recovery: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 发布结果快照。 / Publish the result snapshot.
    fn success(
        &mut self,
        problem: &Self::Value,
        report: &Self::Value,
        recovery: &Self::Value,
        entries: &Self::Value,
        makespan: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
}

/// 按既有失败优先级恢复有限束列排程。 / Recover a finite-bunch schedule in the established failure order.
pub fn recover_finite_bunch<R: FiniteBunchRecoveryRuntime>(
    runtime: &mut R,
) -> Result<R::Value, R::Error> {
    let problem = runtime.require_problem()?;
    runtime.remember(FiniteBunchRecoveryLocal::Problem, &problem)?;
    if runtime.failed(&problem)? {
        return Ok(problem);
    }
    let registered = runtime.unwrap(&problem)?;
    runtime.remember(FiniteBunchRecoveryLocal::Registered, &registered)?;
    let selected = runtime.select()?;
    runtime.remember(FiniteBunchRecoveryLocal::Selected, &selected)?;
    if runtime.failed(&selected)? {
        return runtime.mapped_failure(&selected);
    }
    let selected_values = runtime.unwrap(&selected)?;
    let (selection, report) = runtime.unpack_selection(selected_values)?;
    runtime.remember(FiniteBunchRecoveryLocal::Selection, &selection)?;
    runtime.remember(FiniteBunchRecoveryLocal::Report, &report)?;
    let validation = runtime.validate_report(&report)?;
    runtime.remember(FiniteBunchRecoveryLocal::Validation, &validation)?;
    if runtime.failed(&validation)? {
        return Ok(validation);
    }
    if runtime.uncovered(&registered, &selection)? {
        return runtime.uncovered_failure();
    }
    let recovered = runtime.recover(&registered, &selection)?;
    runtime.remember(FiniteBunchRecoveryLocal::Recovered, &recovered)?;
    if runtime.failed(&recovered)? {
        return runtime.mapped_failure(&recovered);
    }
    let recovery = runtime.unwrap(&recovered)?;
    runtime.remember(FiniteBunchRecoveryLocal::Recovery, &recovery)?;
    let entries = runtime.entries(&recovery)?;
    runtime.remember(FiniteBunchRecoveryLocal::Entries, &entries)?;
    let makespan = runtime.makespan(&recovery)?;
    runtime.remember(FiniteBunchRecoveryLocal::Makespan, &makespan)?;
    runtime.success(&registered, &report, &recovery, &entries, &makespan)
}

/// 任务覆盖判断所需的宿主集合与迭代协议。 / Host collection and iteration protocols for task coverage.
pub trait FiniteBunchCoverageRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 宿主值。 / Host value.
    type Value;
    /// 宿主迭代器。 / Host iterator.
    type Iterator;

    /// 读取任务键。 / Read the task key.
    fn task_key(&mut self, task: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 读取所选列。 / Read the selected columns.
    fn columns(&mut self) -> Result<Self::Value, Self::Error>;
    /// 创建空集合。 / Create an empty set.
    fn empty_set(&mut self) -> Result<Self::Value, Self::Error>;
    /// 获取宿主迭代器。 / Obtain a host iterator.
    fn iter(&mut self, value: Self::Value) -> Result<Self::Iterator, Self::Error>;
    /// 取得下一个值。 / Obtain the next value.
    fn next(&mut self, iterator: &mut Self::Iterator) -> Result<Option<Self::Value>, Self::Error>;
    /// 读取列的任务分配。 / Read a column's task assignments.
    fn assignments(&mut self, column: &Self::Value) -> Result<Self::Value, Self::Error>;
    /// 解包任务分配。 / Unpack a task assignment.
    fn unpack_assignment(
        &mut self,
        value: Self::Value,
    ) -> Result<(Self::Value, Self::Value), Self::Error>;
    /// 将任务键加入集合。 / Add a task key to the set.
    fn add(&mut self, set: &Self::Value, key: &Self::Value) -> Result<(), Self::Error>;
    /// 判断任务键是否不在集合中。 / Check whether the task key is absent from the set.
    fn absent(&mut self, set: &Self::Value, key: &Self::Value) -> Result<bool, Self::Error>;
}

/// 按宿主哈希与相等协议判断一个任务是否未被选中列覆盖。
/// Check whether selected columns miss a task using host hashing and equality.
pub fn finite_bunch_task_uncovered<R: FiniteBunchCoverageRuntime>(
    runtime: &mut R,
    task: &R::Value,
) -> Result<bool, R::Error> {
    let task_key = runtime.task_key(task)?;
    let columns = runtime.columns()?;
    let covered = runtime.empty_set()?;
    let mut columns = runtime.iter(columns)?;
    let mut last_column = None;
    let mut last_key = None;
    let mut last_value = None;
    while let Some(column) = runtime.next(&mut columns)? {
        let column = last_column.insert(column);
        let assignments = runtime.assignments(column)?;
        let mut assignments = runtime.iter(assignments)?;
        while let Some(assignment) = runtime.next(&mut assignments)? {
            let (key, value) = runtime.unpack_assignment(assignment)?;
            let key = last_key.insert(key);
            last_value = Some(value);
            runtime.add(&covered, key)?;
        }
    }
    drop(columns);
    drop(last_value);
    drop(last_key);
    drop(last_column);
    runtime.absent(&covered, &task_key)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Coverage {
        task: &'static str,
        keys: Vec<&'static str>,
        events: Vec<&'static str>,
    }

    impl FiniteBunchCoverageRuntime for Coverage {
        type Error = ();
        type Value = &'static str;
        type Iterator = std::vec::IntoIter<&'static str>;

        fn task_key(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("task");
            Ok(self.task)
        }

        fn columns(&mut self) -> Result<Self::Value, ()> {
            self.events.push("columns");
            Ok("columns")
        }

        fn empty_set(&mut self) -> Result<Self::Value, ()> {
            self.events.push("set");
            self.keys.clear();
            Ok("set")
        }

        fn iter(&mut self, value: Self::Value) -> Result<Self::Iterator, ()> {
            self.events.push("iter");
            Ok(match value {
                "columns" => vec!["first", "second"],
                "first" => vec!["a"],
                "second" => vec!["b"],
                _ => Vec::new(),
            }
            .into_iter())
        }

        fn next(&mut self, iterator: &mut Self::Iterator) -> Result<Option<Self::Value>, ()> {
            Ok(iterator.next())
        }

        fn assignments(&mut self, column: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("assignments");
            Ok(*column)
        }

        fn unpack_assignment(
            &mut self,
            value: Self::Value,
        ) -> Result<(Self::Value, Self::Value), ()> {
            self.events.push("unpack");
            Ok((value, "value"))
        }

        fn add(&mut self, _: &Self::Value, key: &Self::Value) -> Result<(), ()> {
            self.events.push("add");
            self.keys.push(*key);
            Ok(())
        }

        fn absent(&mut self, _: &Self::Value, key: &Self::Value) -> Result<bool, ()> {
            self.events.push("contains");
            Ok(!self.keys.contains(key))
        }
    }

    #[test]
    fn task_coverage_rebuilds_the_set_for_each_task() {
        let mut runtime = Coverage {
            task: "a",
            keys: Vec::new(),
            events: Vec::new(),
        };
        assert_eq!(
            finite_bunch_task_uncovered(&mut runtime, &"task"),
            Ok(false)
        );
        assert_eq!(
            runtime.events,
            [
                "task",
                "columns",
                "set",
                "iter",
                "assignments",
                "iter",
                "unpack",
                "add",
                "assignments",
                "iter",
                "unpack",
                "add",
                "contains",
            ]
        );
        runtime.task = "missing";
        runtime.events.clear();
        assert_eq!(finite_bunch_task_uncovered(&mut runtime, &"task"), Ok(true));
        assert_eq!(runtime.keys, ["a", "b"]);
        assert_eq!(runtime.events[0..3], ["task", "columns", "set"]);
    }

    struct Recovery {
        scenario: &'static str,
        events: Vec<&'static str>,
    }

    impl FiniteBunchRecoveryRuntime for Recovery {
        type Error = ();
        type Value = &'static str;

        fn remember(&mut self, _: FiniteBunchRecoveryLocal, _: &Self::Value) -> Result<(), ()> {
            Ok(())
        }

        fn require_problem(&mut self) -> Result<Self::Value, ()> {
            self.events.push("problem");
            Ok("problem")
        }

        fn failed(&mut self, value: &Self::Value) -> Result<bool, ()> {
            Ok(*value == self.scenario)
        }

        fn unwrap(&mut self, value: &Self::Value) -> Result<Self::Value, ()> {
            Ok(match *value {
                "problem" => "registered",
                "selected" => "selected-values",
                "recovered" => "recovery",
                _ => *value,
            })
        }

        fn mapped_failure(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            Ok("mapped")
        }

        fn select(&mut self) -> Result<Self::Value, ()> {
            self.events.push("select");
            Ok("selected")
        }

        fn unpack_selection(&mut self, _: Self::Value) -> Result<(Self::Value, Self::Value), ()> {
            Ok(("selection", "report"))
        }

        fn validate_report(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("validate");
            Ok("validation")
        }

        fn uncovered(&mut self, _: &Self::Value, _: &Self::Value) -> Result<bool, ()> {
            self.events.push("coverage");
            Ok(self.scenario == "uncovered")
        }

        fn uncovered_failure(&mut self) -> Result<Self::Value, ()> {
            Ok("uncovered")
        }

        fn recover(&mut self, _: &Self::Value, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("recover");
            Ok("recovered")
        }

        fn entries(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("entries");
            Ok("entries")
        }

        fn makespan(&mut self, _: &Self::Value) -> Result<Self::Value, ()> {
            self.events.push("makespan");
            Ok("makespan")
        }

        fn success(
            &mut self,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
            _: &Self::Value,
        ) -> Result<Self::Value, ()> {
            self.events.push("success");
            Ok("success")
        }
    }

    #[test]
    fn recovery_stops_at_the_first_failure() {
        for (scenario, expected, events) in [
            ("problem", "problem", vec!["problem"]),
            ("selected", "mapped", vec!["problem", "select"]),
            (
                "validation",
                "validation",
                vec!["problem", "select", "validate"],
            ),
            (
                "uncovered",
                "uncovered",
                vec!["problem", "select", "validate", "coverage"],
            ),
            (
                "recovered",
                "mapped",
                vec!["problem", "select", "validate", "coverage", "recover"],
            ),
            (
                "success",
                "success",
                vec![
                    "problem", "select", "validate", "coverage", "recover", "entries", "makespan",
                    "success",
                ],
            ),
        ] {
            let mut runtime = Recovery {
                scenario,
                events: Vec::new(),
            };
            assert_eq!(recover_finite_bunch(&mut runtime), Ok(expected));
            assert_eq!(runtime.events, events);
        }
    }
}
