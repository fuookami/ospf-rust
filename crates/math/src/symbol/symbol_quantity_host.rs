//! 宿主符号物理量运算协议。
//! Host symbol-quantity operation protocol.
//!
//! Rust 决定运算类型、左符号复用和宿主回调顺序；具体数值协议由宿主执行。
//! Rust decides the operation, left-symbol reuse, and host callback order; the host
//! executes the concrete numeric protocol.

/// 既有 Python `SymbolQuantityOps` 支持的运算。
/// Operation supported by the established Python `SymbolQuantityOps`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolQuantityOperation {
    /// 两个符号物理量相加 / Add two symbol quantities
    Add,
    /// 两个符号物理量相减 / Subtract two symbol quantities
    Subtract,
    /// 缩放一个符号物理量 / Scale one symbol quantity
    Scale,
}

/// 运算后的宿主符号与数量。
/// Resulting host symbol and quantity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolQuantityResult<Symbol, Quantity> {
    /// 复用的左侧符号 / Reused left-hand symbol
    pub symbol: Symbol,
    /// 宿主数值协议产生的新数量 / New quantity produced by the host numeric protocol
    pub quantity: Quantity,
}

/// 符号物理量运算所需的宿主对象与数值协议。
/// Host object and numeric protocols required by symbol-quantity operations.
pub trait SymbolQuantityRuntime<Left, Right, Symbol, Quantity> {
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 读取符号物理量的符号。
    /// Read the symbol from a symbol quantity.
    fn symbol(&mut self, value: &Left) -> Result<Symbol, Self::Error>;

    /// 读取符号物理量的数量。
    /// Read the quantity from a symbol quantity.
    fn quantity(&mut self, value: &Left) -> Result<Quantity, Self::Error>;

    /// 读取右侧符号物理量的数量。
    /// Read the quantity from the right-hand symbol quantity.
    fn right_quantity(&mut self, value: &Right) -> Result<Quantity, Self::Error>;

    /// 通过宿主加法协议计算数量。
    /// Compute quantities through the host addition protocol.
    fn add_quantities(
        &mut self,
        left: &Quantity,
        right: &Quantity,
    ) -> Result<Quantity, Self::Error>;

    /// 通过宿主减法协议计算数量。
    /// Compute quantities through the host subtraction protocol.
    fn subtract_quantities(
        &mut self,
        left: &Quantity,
        right: &Quantity,
    ) -> Result<Quantity, Self::Error>;

    /// 通过宿主乘法协议缩放数量。
    /// Scale a quantity through the host multiplication protocol.
    fn scale_quantity(
        &mut self,
        quantity: &Quantity,
        factor: &Right,
    ) -> Result<Quantity, Self::Error>;
}

/// 按既有 `SymbolQuantityOps` 语义执行一次运算。
/// Execute one operation using the established `SymbolQuantityOps` semantics.
///
/// 加法与减法依次读取左侧符号、左侧数量和右侧数量；缩放依次读取左侧符号、
/// 左侧数量，再把因子交给宿主乘法协议。成功结果始终复用左侧符号。
/// Addition and subtraction read the left symbol, left quantity, and right quantity
/// in that order. Scaling reads the left symbol and quantity, then passes the factor
/// to the host multiplication protocol. Successful results always reuse the left
/// symbol.
pub fn apply_symbol_quantity_operation<Left, Right, Symbol, Quantity, Runtime>(
    operation: SymbolQuantityOperation,
    left: &Left,
    right: &Right,
    runtime: &mut Runtime,
) -> Result<SymbolQuantityResult<Symbol, Quantity>, Runtime::Error>
where
    Runtime: SymbolQuantityRuntime<Left, Right, Symbol, Quantity>,
{
    let symbol = runtime.symbol(left)?;
    let left_quantity = runtime.quantity(left)?;
    let quantity = match operation {
        SymbolQuantityOperation::Add => {
            let right_quantity = runtime.right_quantity(right)?;
            runtime.add_quantities(&left_quantity, &right_quantity)?
        }
        SymbolQuantityOperation::Subtract => {
            let right_quantity = runtime.right_quantity(right)?;
            runtime.subtract_quantities(&left_quantity, &right_quantity)?
        }
        SymbolQuantityOperation::Scale => runtime.scale_quantity(&left_quantity, right)?,
    };
    Ok(SymbolQuantityResult { symbol, quantity })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    struct Entry<'a> {
        symbol: &'a str,
        quantity: i32,
    }

    #[derive(Default)]
    struct Runtime {
        calls: Vec<String>,
    }

    impl<'a> SymbolQuantityRuntime<Entry<'a>, Entry<'a>, String, i32> for Runtime {
        type Error = ();

        fn symbol(&mut self, value: &Entry<'a>) -> Result<String, Self::Error> {
            self.calls.push(format!("symbol:{}", value.symbol));
            Ok(value.symbol.to_string())
        }

        fn quantity(&mut self, value: &Entry<'a>) -> Result<i32, Self::Error> {
            self.calls.push(format!("quantity:{}", value.quantity));
            Ok(value.quantity)
        }

        fn right_quantity(&mut self, value: &Entry<'a>) -> Result<i32, Self::Error> {
            self.calls
                .push(format!("right_quantity:{}", value.quantity));
            Ok(value.quantity)
        }

        fn add_quantities(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            self.calls.push("add".to_string());
            Ok(left + right)
        }

        fn subtract_quantities(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            self.calls.push("subtract".to_string());
            Ok(left - right)
        }

        fn scale_quantity(
            &mut self,
            quantity: &i32,
            factor: &Entry<'a>,
        ) -> Result<i32, Self::Error> {
            self.calls.push("scale".to_string());
            Ok(quantity * factor.quantity)
        }
    }

    #[test]
    fn add_reuses_left_symbol_and_preserves_protocol_order() {
        let left = Entry {
            symbol: "x",
            quantity: 7,
        };
        let right = Entry {
            symbol: "y",
            quantity: 3,
        };
        let mut runtime = Runtime::default();

        let result = apply_symbol_quantity_operation(
            SymbolQuantityOperation::Add,
            &left,
            &right,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(
            result,
            SymbolQuantityResult {
                symbol: "x".to_string(),
                quantity: 10,
            }
        );
        assert_eq!(
            runtime.calls,
            ["symbol:x", "quantity:7", "right_quantity:3", "add"]
        );
    }

    #[test]
    fn subtract_reuses_left_symbol_and_preserves_protocol_order() {
        let left = Entry {
            symbol: "x",
            quantity: 7,
        };
        let right = Entry {
            symbol: "y",
            quantity: 3,
        };
        let mut runtime = Runtime::default();

        let result = apply_symbol_quantity_operation(
            SymbolQuantityOperation::Subtract,
            &left,
            &right,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(
            result,
            SymbolQuantityResult {
                symbol: "x".to_string(),
                quantity: 4,
            }
        );
        assert_eq!(
            runtime.calls,
            ["symbol:x", "quantity:7", "right_quantity:3", "subtract"]
        );
    }

    #[test]
    fn scale_reuses_left_symbol_and_does_not_read_a_right_symbol() {
        let left = Entry {
            symbol: "x",
            quantity: 7,
        };
        let factor = Entry {
            symbol: "ignored",
            quantity: 3,
        };
        let mut runtime = Runtime::default();

        let result = apply_symbol_quantity_operation(
            SymbolQuantityOperation::Scale,
            &left,
            &factor,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(
            result,
            SymbolQuantityResult {
                symbol: "x".to_string(),
                quantity: 21,
            }
        );
        assert_eq!(runtime.calls, ["symbol:x", "quantity:7", "scale"]);
    }
}
