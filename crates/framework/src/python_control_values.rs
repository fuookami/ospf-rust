//! Python 控制值类型的宿主无关分支。
//! Host-independent branches for Python control-value types.
//!
//! Either、Variant 和 Condition 的分支选择、回调选择与结果构造顺序由
//! Rust 唯一决定；宿主只执行用户回调并构造既有公开对象。
//! Rust alone decides branch selection, callback selection, and result-construction order for
//! Either, Variant, and Condition. The host only invokes user callbacks and constructs the
//! existing public objects.

/// Either 操作。
/// Either operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EitherOperation {
    /// 映射 Right 分支。
    /// Map the Right branch.
    Map,
    /// 映射 Left 分支。
    /// Map the Left branch.
    MapLeft,
    /// 折叠当前分支。
    /// Fold the selected branch.
    Fold,
}

/// Either 操作需要宿主执行的下一步。
/// Next host action required by an Either operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EitherAction {
    /// 直接用原值构造 Left。
    /// Construct Left directly from the input value.
    ConstructLeft,
    /// 直接用原值构造 Right。
    /// Construct Right directly from the input value.
    ConstructRight,
    /// 调用回调后用结果构造 Left。
    /// Invoke the callback and construct Left from its result.
    InvokeThenConstructLeft,
    /// 调用回调后用结果构造 Right。
    /// Invoke the callback and construct Right from its result.
    InvokeThenConstructRight,
    /// 只调用 Left 分支回调。
    /// Invoke only the Left branch callback.
    InvokeLeft,
    /// 只调用 Right 分支回调。
    /// Invoke only the Right branch callback.
    InvokeRight,
}

/// 选择既有 Left/Right map、map_left 或 fold 的下一步。
/// Select the next step for the existing Left/Right map, map_left, or fold operation.
pub fn either_action(is_left: bool, operation: EitherOperation) -> EitherAction {
    match (is_left, operation) {
        (true, EitherOperation::Map) => EitherAction::ConstructLeft,
        (true, EitherOperation::MapLeft) => EitherAction::InvokeThenConstructLeft,
        (true, EitherOperation::Fold) => EitherAction::InvokeLeft,
        (false, EitherOperation::MapLeft) => EitherAction::ConstructRight,
        (false, EitherOperation::Map) => EitherAction::InvokeThenConstructRight,
        (false, EitherOperation::Fold) => EitherAction::InvokeRight,
    }
}

/// Variant 分支形状错误。
/// Variant branch-shape error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VariantShapeError {
    /// 请求的分支索引。
    /// Requested branch index.
    pub branch: u8,
    /// 当前变体的分支数量。
    /// Number of branches in the current variant.
    pub arity: u8,
}

/// 返回经过形状校验的 Variant 分支索引。
/// Return a shape-checked Variant branch index.
pub fn variant_index(branch: u8, arity: u8) -> Result<u8, VariantShapeError> {
    if branch < arity {
        Ok(branch)
    } else {
        Err(VariantShapeError { branch, arity })
    }
}

/// Variant 回调协议。
/// Variant callback protocol.
pub trait PythonVariantRuntime<Input, Callback, Output> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 调用当前分支回调。
    /// Invoke the callback for the selected branch.
    fn invoke(&mut self, callback: &Callback, value: &Input) -> Result<Output, Self::Error>;
}

/// 按分支索引选择并调用 Variant 回调。
/// Select and invoke the Variant callback by branch index.
pub fn match_variant<Input, Callback, Output, Runtime>(
    runtime: &mut Runtime,
    branch: u8,
    callbacks: &[Callback],
    value: &Input,
) -> Result<Result<Output, VariantShapeError>, Runtime::Error>
where
    Runtime: PythonVariantRuntime<Input, Callback, Output>,
{
    let arity = callbacks.len().try_into().unwrap_or(u8::MAX);
    let branch = match variant_index(branch, arity) {
        Ok(branch) => branch,
        Err(error) => return Ok(Err(error)),
    };
    let callback = &callbacks[usize::from(branch)];
    runtime.invoke(callback, value).map(Ok)
}

/// Condition 回调协议。
/// Condition callback protocol.
pub trait PythonConditionRuntime<Input, Callback, Output> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 调用条件谓词。
    /// Invoke the condition predicate.
    fn invoke(&mut self, callback: &Callback, value: &Input) -> Result<Output, Self::Error>;
}

/// 按既有 `predicate(value)` 表达式求值 Condition。
/// Evaluate Condition with the existing `predicate(value)` expression.
pub fn evaluate_condition<Input, Callback, Output, Runtime>(
    runtime: &mut Runtime,
    predicate: &Callback,
    value: &Input,
) -> Result<Output, Runtime::Error>
where
    Runtime: PythonConditionRuntime<Input, Callback, Output>,
{
    runtime.invoke(predicate, value)
}

#[cfg(test)]
mod tests {
    use super::{
        EitherAction, EitherOperation, PythonConditionRuntime, PythonVariantRuntime,
        VariantShapeError, either_action, evaluate_condition, match_variant, variant_index,
    };

    #[test]
    fn either_actions_skip_callbacks_on_unmapped_branches() {
        assert_eq!(
            either_action(true, EitherOperation::Map),
            EitherAction::ConstructLeft
        );
        assert_eq!(
            either_action(false, EitherOperation::Map),
            EitherAction::InvokeThenConstructRight
        );
        assert_eq!(
            either_action(true, EitherOperation::MapLeft),
            EitherAction::InvokeThenConstructLeft
        );
        assert_eq!(
            either_action(false, EitherOperation::MapLeft),
            EitherAction::ConstructRight
        );
        assert_eq!(
            either_action(true, EitherOperation::Fold),
            EitherAction::InvokeLeft
        );
        assert_eq!(
            either_action(false, EitherOperation::Fold),
            EitherAction::InvokeRight
        );
    }

    #[test]
    fn variant_shape_rejects_missing_branches() {
        assert_eq!(variant_index(0, 2), Ok(0));
        assert_eq!(variant_index(1, 2), Ok(1));
        assert_eq!(
            variant_index(2, 2),
            Err(VariantShapeError {
                branch: 2,
                arity: 2
            })
        );
    }

    struct VariantRuntime {
        calls: Vec<u8>,
    }

    impl PythonVariantRuntime<i32, (u8, i32), i32> for VariantRuntime {
        type Error = ();

        fn invoke(&mut self, callback: &(u8, i32), value: &i32) -> Result<i32, Self::Error> {
            self.calls.push(callback.0);
            Ok(*value * callback.1)
        }
    }

    #[test]
    fn variant_match_invokes_only_the_selected_callback() {
        let mut runtime = VariantRuntime { calls: Vec::new() };
        let callbacks = [(0, 2), (1, 3), (2, 5)];
        assert_eq!(match_variant(&mut runtime, 1, &callbacks, &4), Ok(Ok(12)));
        assert_eq!(runtime.calls, [1]);
        assert_eq!(
            match_variant(&mut runtime, 3, &callbacks, &4),
            Ok(Err(VariantShapeError {
                branch: 3,
                arity: 3
            }))
        );
        assert_eq!(runtime.calls, [1]);
    }

    struct ConditionRuntime {
        calls: Vec<(u8, i32)>,
    }

    impl PythonConditionRuntime<i32, (u8, i32), bool> for ConditionRuntime {
        type Error = ();

        fn invoke(&mut self, callback: &(u8, i32), value: &i32) -> Result<bool, Self::Error> {
            self.calls.push((callback.0, *value));
            Ok(*value > callback.1)
        }
    }

    #[test]
    fn condition_invokes_once_with_the_original_value() {
        let mut runtime = ConditionRuntime { calls: Vec::new() };
        assert_eq!(evaluate_condition(&mut runtime, &(7, 10), &11), Ok(true));
        assert_eq!(runtime.calls, [(7, 11)]);
    }
}
