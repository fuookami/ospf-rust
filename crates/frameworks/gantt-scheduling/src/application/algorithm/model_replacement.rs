//! 甘特服务模型替换顺序。 / Gantt service model-replacement ordering.

/// 需要替换模型的甘特服务。 / Gantt service whose model is being replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GanttModelReplacementKind {
    /// 任务服务需要核验定价证据。 / Task services must check pricing evidence.
    Task,
    /// 束服务没有任务定价证据。 / Bunch services have no task-pricing evidence.
    Bunch,
}

/// 模型、证据与宿主对象协议的边界。 / Boundary to model, evidence and host object protocols.
pub trait GanttModelReplacementRuntime {
    /// 宿主错误。 / Host error.
    type Error;
    /// 已发布的旧模型句柄。 / Handle to the previously published model.
    type Previous;

    /// 保留旧模型的引用。 / Retain a reference to the previous model.
    fn previous_model(&mut self) -> Result<Option<Self::Previous>, Self::Error>;
    /// 发布候选模型。 / Publish the candidate model.
    fn publish_model(&mut self) -> Result<(), Self::Error>;
    /// 失效不属于候选模型的定价证据。 / Invalidate pricing evidence from a different model.
    fn invalidate_task_certificate(&mut self) -> Result<(), Self::Error>;
    /// 关闭之前保留的模型。 / Close the retained previous model.
    fn close_previous(&mut self, previous: &Self::Previous) -> Result<(), Self::Error>;
}

/// 先发布新模型，再按服务语义处理证据和旧模型。
/// Publish the new model before handling evidence and the previous model.
pub fn replace_gantt_model<R: GanttModelReplacementRuntime>(
    runtime: &mut R,
    kind: GanttModelReplacementKind,
) -> Result<(), R::Error> {
    let previous = runtime.previous_model()?;
    runtime.publish_model()?;
    if kind == GanttModelReplacementKind::Task {
        runtime.invalidate_task_certificate()?;
    }
    if let Some(previous) = &previous {
        runtime.close_previous(previous)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        events: Vec<&'static str>,
        previous: bool,
        fail_publish: bool,
        fail_invalidate: bool,
        fail_close: bool,
    }

    impl GanttModelReplacementRuntime for Host {
        type Error = &'static str;
        type Previous = usize;

        fn previous_model(&mut self) -> Result<Option<usize>, Self::Error> {
            self.events.push("previous");
            Ok(self.previous.then_some(1))
        }

        fn publish_model(&mut self) -> Result<(), Self::Error> {
            self.events.push("publish");
            if self.fail_publish {
                Err("publish")
            } else {
                Ok(())
            }
        }

        fn invalidate_task_certificate(&mut self) -> Result<(), Self::Error> {
            self.events.push("invalidate");
            if self.fail_invalidate {
                Err("invalidate")
            } else {
                Ok(())
            }
        }

        fn close_previous(&mut self, previous: &usize) -> Result<(), Self::Error> {
            assert_eq!(*previous, 1);
            self.events.push("close");
            if self.fail_close {
                Err("close")
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn task_and_bunch_keep_their_distinct_evidence_order() {
        let mut task = Host {
            previous: true,
            ..Host::default()
        };
        assert_eq!(
            replace_gantt_model(&mut task, GanttModelReplacementKind::Task),
            Ok(())
        );
        assert_eq!(task.events, ["previous", "publish", "invalidate", "close"]);

        let mut bunch = Host {
            previous: true,
            ..Host::default()
        };
        assert_eq!(
            replace_gantt_model(&mut bunch, GanttModelReplacementKind::Bunch),
            Ok(())
        );
        assert_eq!(bunch.events, ["previous", "publish", "close"]);

        let mut first = Host::default();
        assert_eq!(
            replace_gantt_model(&mut first, GanttModelReplacementKind::Task),
            Ok(())
        );
        assert_eq!(first.events, ["previous", "publish", "invalidate"]);
    }

    #[test]
    fn failure_stops_later_steps_in_the_original_order() {
        let mut publish = Host {
            previous: true,
            fail_publish: true,
            ..Host::default()
        };
        assert_eq!(
            replace_gantt_model(&mut publish, GanttModelReplacementKind::Task),
            Err("publish")
        );
        assert_eq!(publish.events, ["previous", "publish"]);

        let mut invalidation = Host {
            previous: true,
            fail_invalidate: true,
            ..Host::default()
        };
        assert_eq!(
            replace_gantt_model(&mut invalidation, GanttModelReplacementKind::Task),
            Err("invalidate")
        );
        assert_eq!(invalidation.events, ["previous", "publish", "invalidate"]);

        let mut close = Host {
            previous: true,
            fail_close: true,
            ..Host::default()
        };
        assert_eq!(
            replace_gantt_model(&mut close, GanttModelReplacementKind::Bunch),
            Err("close")
        );
        assert_eq!(close.events, ["previous", "publish", "close"]);
    }
}
