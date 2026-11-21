//! 宿主梯度与 Hessian 编排协议。
//! Host gradient and Hessian orchestration protocol.
//!
//! Rust 负责变量遍历、微分回调顺序、梯度外层/Hessian 变量内层和容器构造；宿主只提供
//! Python/外部可迭代对象、微分方法、列表行和容器构造协议。
//! Rust owns variable traversal, differentiation callback order, gradient-outer/Hessian
//! variable-inner nesting, and container construction; the host supplies iterable,
//! differentiation, row, and container protocols.

/// 梯度或 Hessian 编排错误。
/// Gradient or Hessian orchestration error.
#[derive(Debug, PartialEq, Eq)]
pub enum DifferentiationOpsError<E> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(E),
}

/// 梯度与 Hessian 编排所需的宿主协议。
/// Host protocol required for gradient and Hessian orchestration.
pub trait DifferentiationOpsHostRuntime {
    /// 输入多项式或待微分的梯度项句柄。
    /// Input polynomial or gradient-item handle.
    type Polynomial;
    /// 变量集合句柄。
    /// Variable collection handle.
    type Variables;
    /// 单个变量句柄。
    /// Single-variable handle.
    type Variable;
    /// 微分结果句柄。
    /// Differentiation-result handle.
    type Derivative;
    /// 梯度句柄。
    /// Gradient handle.
    type Gradient;
    /// Hessian 行句柄。
    /// Hessian-row handle.
    type Row;
    /// Hessian 句柄。
    /// Hessian handle.
    type Hessian;
    /// 变量迭代器句柄。
    /// Variable-cursor handle.
    type VariableCursor;
    /// 梯度迭代器句柄。
    /// Gradient-cursor handle.
    type GradientCursor;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 打开变量迭代器。每一行都重新执行该协议。
    /// Open the variable iterator. The protocol runs again for every row.
    fn variable_cursor(
        &mut self,
        variables: &Self::Variables,
    ) -> Result<Self::VariableCursor, Self::Error>;

    /// 读取下一个变量。
    /// Read the next variable.
    fn next_variable(
        &mut self,
        cursor: &mut Self::VariableCursor,
    ) -> Result<Option<Self::Variable>, Self::Error>;

    /// 调用宿主微分器。
    /// Invoke the host differentiator.
    fn differentiate(
        &mut self,
        polynomial: &Self::Polynomial,
        variable: &Self::Variable,
    ) -> Result<Self::Derivative, Self::Error>;

    /// 按既有列表入口构造梯度。
    /// Construct the gradient through the established list entry.
    fn build_gradient(
        &mut self,
        derivatives: Vec<Self::Derivative>,
    ) -> Result<Self::Gradient, Self::Error>;

    /// 打开梯度迭代器。
    /// Open the gradient iterator.
    fn gradient_cursor(
        &mut self,
        gradient: &Self::Gradient,
    ) -> Result<Self::GradientCursor, Self::Error>;

    /// 读取下一个梯度项。
    /// Read the next gradient item.
    fn next_gradient_item(
        &mut self,
        cursor: &mut Self::GradientCursor,
    ) -> Result<Option<Self::Polynomial>, Self::Error>;

    /// 创建 Hessian 行。
    /// Create a Hessian row.
    fn new_row(&mut self) -> Result<Self::Row, Self::Error>;

    /// 向 Hessian 行追加微分结果。
    /// Append a differentiation result to a Hessian row.
    fn append_to_row(
        &mut self,
        row: &mut Self::Row,
        derivative: Self::Derivative,
    ) -> Result<(), Self::Error>;

    /// 按既有列表入口构造 Hessian。
    /// Construct the Hessian through the established list entry.
    fn build_hessian(&mut self, rows: Vec<Self::Row>) -> Result<Self::Hessian, Self::Error>;
}

/// 按变量输入顺序计算梯度。
/// Compute a gradient in variable input order.
pub fn compute_gradient<R>(
    polynomial: &R::Polynomial,
    variables: &R::Variables,
    runtime: &mut R,
) -> Result<R::Gradient, DifferentiationOpsError<R::Error>>
where
    R: DifferentiationOpsHostRuntime,
{
    let mut cursor = runtime
        .variable_cursor(variables)
        .map_err(DifferentiationOpsError::Host)?;
    let mut derivatives = Vec::new();
    while let Some(variable) = runtime
        .next_variable(&mut cursor)
        .map_err(DifferentiationOpsError::Host)?
    {
        derivatives.push(
            runtime
                .differentiate(polynomial, &variable)
                .map_err(DifferentiationOpsError::Host)?,
        );
    }
    runtime
        .build_gradient(derivatives)
        .map_err(DifferentiationOpsError::Host)
}

/// 按梯度外层和每次重新打开的变量内层顺序计算 Hessian。
/// Compute a Hessian in gradient-outer order while reopening variables for every row.
pub fn compute_hessian<R>(
    gradient: &R::Gradient,
    variables: &R::Variables,
    runtime: &mut R,
) -> Result<R::Hessian, DifferentiationOpsError<R::Error>>
where
    R: DifferentiationOpsHostRuntime,
{
    let mut gradient_cursor = runtime
        .gradient_cursor(gradient)
        .map_err(DifferentiationOpsError::Host)?;
    let mut rows = Vec::new();
    while let Some(item) = runtime
        .next_gradient_item(&mut gradient_cursor)
        .map_err(DifferentiationOpsError::Host)?
    {
        let mut row = runtime.new_row().map_err(DifferentiationOpsError::Host)?;
        let mut variable_cursor = runtime
            .variable_cursor(variables)
            .map_err(DifferentiationOpsError::Host)?;
        while let Some(variable) = runtime
            .next_variable(&mut variable_cursor)
            .map_err(DifferentiationOpsError::Host)?
        {
            let derivative = runtime
                .differentiate(&item, &variable)
                .map_err(DifferentiationOpsError::Host)?;
            runtime
                .append_to_row(&mut row, derivative)
                .map_err(DifferentiationOpsError::Host)?;
        }
        rows.push(row);
    }
    runtime
        .build_hessian(rows)
        .map_err(DifferentiationOpsError::Host)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{
        DifferentiationOpsError, DifferentiationOpsHostRuntime, compute_gradient, compute_hessian,
    };

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
    }

    impl DifferentiationOpsHostRuntime for Runtime {
        type Polynomial = String;
        type Variables = Vec<String>;
        type Variable = String;
        type Derivative = String;
        type Gradient = Vec<String>;
        type Row = Vec<String>;
        type Hessian = Vec<Vec<String>>;
        type VariableCursor = VecDeque<String>;
        type GradientCursor = VecDeque<String>;
        type Error = ();

        fn variable_cursor(&mut self, variables: &Vec<String>) -> Result<VecDeque<String>, ()> {
            self.events.push("variables-cursor".to_string());
            Ok(variables.clone().into())
        }

        fn next_variable(&mut self, cursor: &mut VecDeque<String>) -> Result<Option<String>, ()> {
            Ok(cursor.pop_front())
        }

        fn differentiate(&mut self, polynomial: &String, variable: &String) -> Result<String, ()> {
            self.events
                .push(format!("differentiate:{polynomial}:{variable}"));
            Ok(format!("d:{polynomial}:{variable}"))
        }

        fn build_gradient(&mut self, derivatives: Vec<String>) -> Result<Vec<String>, ()> {
            self.events.push("build-gradient".to_string());
            Ok(derivatives)
        }

        fn gradient_cursor(&mut self, gradient: &Vec<String>) -> Result<VecDeque<String>, ()> {
            self.events.push("gradient-cursor".to_string());
            Ok(gradient.clone().into())
        }

        fn next_gradient_item(
            &mut self,
            cursor: &mut VecDeque<String>,
        ) -> Result<Option<String>, ()> {
            Ok(cursor.pop_front())
        }

        fn new_row(&mut self) -> Result<Vec<String>, ()> {
            self.events.push("new-row".to_string());
            Ok(Vec::new())
        }

        fn append_to_row(&mut self, row: &mut Vec<String>, derivative: String) -> Result<(), ()> {
            row.push(derivative);
            Ok(())
        }

        fn build_hessian(&mut self, rows: Vec<Vec<String>>) -> Result<Vec<Vec<String>>, ()> {
            self.events.push("build-hessian".to_string());
            Ok(rows)
        }
    }

    #[test]
    fn gradient_preserves_variable_order() {
        let variables = vec!["x".to_string(), "y".to_string()];
        let mut runtime = Runtime::default();

        let result = compute_gradient(&"p".to_string(), &variables, &mut runtime).unwrap();

        assert_eq!(result, vec!["d:p:x", "d:p:y"]);
        assert_eq!(
            runtime.events,
            vec![
                "variables-cursor",
                "differentiate:p:x",
                "differentiate:p:y",
                "build-gradient",
            ]
        );
    }

    #[test]
    fn hessian_reopens_the_same_variable_stream_for_every_row() {
        let variables = vec!["x".to_string(), "y".to_string()];
        let mut runtime = Runtime::default();

        let result = compute_hessian(
            &vec!["d:p:x".to_string(), "d:p:y".to_string()],
            &variables,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(
            result,
            vec![
                vec!["d:d:p:x:x", "d:d:p:x:y"],
                vec!["d:d:p:y:x", "d:d:p:y:y"],
            ]
        );
        assert_eq!(
            runtime.events,
            vec![
                "gradient-cursor",
                "new-row",
                "variables-cursor",
                "differentiate:d:p:x:x",
                "differentiate:d:p:x:y",
                "new-row",
                "variables-cursor",
                "differentiate:d:p:y:x",
                "differentiate:d:p:y:y",
                "build-hessian",
            ]
        );
    }

    #[test]
    fn differentiation_failure_stops_before_remaining_variables_and_factories() {
        struct FailingRuntime(Runtime);

        impl DifferentiationOpsHostRuntime for FailingRuntime {
            type Polynomial = String;
            type Variables = Vec<String>;
            type Variable = String;
            type Derivative = String;
            type Gradient = Vec<String>;
            type Row = Vec<String>;
            type Hessian = Vec<Vec<String>>;
            type VariableCursor = VecDeque<String>;
            type GradientCursor = VecDeque<String>;
            type Error = String;

            fn variable_cursor(
                &mut self,
                variables: &Vec<String>,
            ) -> Result<VecDeque<String>, String> {
                Ok(variables.clone().into())
            }

            fn next_variable(
                &mut self,
                cursor: &mut VecDeque<String>,
            ) -> Result<Option<String>, String> {
                Ok(cursor.pop_front())
            }

            fn differentiate(
                &mut self,
                polynomial: &String,
                variable: &String,
            ) -> Result<String, String> {
                self.0
                    .events
                    .push(format!("differentiate:{polynomial}:{variable}"));
                if variable == "y" {
                    Err("failed".to_string())
                } else {
                    Ok(format!("d:{polynomial}:{variable}"))
                }
            }

            fn build_gradient(&mut self, _: Vec<String>) -> Result<Vec<String>, String> {
                self.0.events.push("unexpected-build".to_string());
                Ok(Vec::new())
            }

            fn gradient_cursor(&mut self, _: &Vec<String>) -> Result<VecDeque<String>, String> {
                Ok(VecDeque::new())
            }

            fn next_gradient_item(
                &mut self,
                _: &mut VecDeque<String>,
            ) -> Result<Option<String>, String> {
                Ok(None)
            }

            fn new_row(&mut self) -> Result<Vec<String>, String> {
                Ok(Vec::new())
            }

            fn append_to_row(&mut self, _: &mut Vec<String>, _: String) -> Result<(), String> {
                Ok(())
            }

            fn build_hessian(&mut self, _: Vec<Vec<String>>) -> Result<Vec<Vec<String>>, String> {
                Ok(Vec::new())
            }
        }

        let variables = vec!["x".to_string(), "y".to_string(), "z".to_string()];
        let runtime = Runtime::default();
        let mut runtime = FailingRuntime(runtime);

        let result = compute_gradient(&"p".to_string(), &variables, &mut runtime);

        assert_eq!(
            result,
            Err(DifferentiationOpsError::Host("failed".to_string()))
        );
        assert_eq!(
            runtime.0.events,
            vec!["differentiate:p:x", "differentiate:p:y"]
        );
    }
}
