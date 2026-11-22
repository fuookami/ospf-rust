//! 单项式运算的宿主编排协议。
//! Host orchestration protocol for monomial arithmetic.
//!
//! Rust 负责操作数读取顺序、乘法顺序、幂次合并、缺项零值、幂次消元、零除数分支和
//! 失败短路；宿主只提供对象属性、映射复制/查询/写入/删除、迭代器、算术和比较协议。
//! Rust owns operand read order, multiplication order, power merging, missing-power
//! defaults, power cancellation, the zero-divisor branch, and failure short-circuiting.
//! The host only supplies attribute, mapping copy/query/write/delete, iterator, arithmetic,
//! and comparison protocols.

/// 单项式乘法的既有协议顺序。
/// Established protocol order for monomial multiplication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonomialMultiplicationOrder {
    /// 先乘系数，再合并幂次；`CanonicalMonomial.__mul__` 使用此顺序。
    /// Multiply coefficients first, then merge powers; used by
    /// `CanonicalMonomial.__mul__`.
    CoefficientFirst,
    /// 先合并幂次，再乘系数；`mul_monomials` 使用此顺序。
    /// Merge powers first, then multiply coefficients; used by `mul_monomials`.
    PowersFirst,
}

/// 单项式运算的宿主协议错误。
/// Host protocol error for monomial arithmetic.
#[derive(Debug)]
pub enum MonomialArithmeticError<E> {
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(E),
}

/// 单项式运算结果。
/// Result of a monomial operation.
#[derive(Clone, Debug, PartialEq)]
pub struct MonomialArithmeticResult<Coefficient, Powers> {
    /// 结果系数。
    /// Result coefficient.
    pub coefficient: Coefficient,
    /// 结果幂次映射。
    /// Result power mapping.
    pub powers: Powers,
}

/// 单项式乘法与除法所需的宿主协议。
/// Host protocol required for monomial multiplication and division.
///
/// Rust 决定协议准备、遍历和业务分支的先后顺序；宿主实现不得自行合并、消元或选择
/// 零除数结果。
/// Rust decides the order of protocol preparation, traversal, and business branches. Host
/// implementations must not merge powers, cancel powers, or choose the zero-divisor result
/// on their own.
pub trait MonomialArithmeticHostRuntime {
    /// 单项式句柄。
    /// Monomial handle.
    type Monomial;
    /// 系数句柄。
    /// Coefficient handle.
    type Coefficient;
    /// 幂次映射句柄。
    /// Power-mapping handle.
    type Powers;
    /// 符号句柄。
    /// Symbol handle.
    type Symbol;
    /// 幂次句柄。
    /// Power handle.
    type Power;
    /// 运算内共享的零值句柄。
    /// Zero handle shared within one operation.
    type Zero;
    /// 幂次项迭代器句柄。
    /// Power-entry cursor handle.
    type PowerCursor;
    /// 幂次项句柄。
    /// Power-entry handle.
    type PowerEntry;
    /// 已准备的幂次加法协议。
    /// Prepared power-addition protocol.
    type PowerAddition;
    /// 已准备的幂次减法协议。
    /// Prepared power-subtraction protocol.
    type PowerSubtraction;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 读取单项式系数。
    /// Read a monomial coefficient.
    fn monomial_coefficient(
        &mut self,
        monomial: &Self::Monomial,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 读取单项式幂次映射。
    /// Read a monomial power mapping.
    fn monomial_powers(&mut self, monomial: &Self::Monomial) -> Result<Self::Powers, Self::Error>;

    /// 通过宿主的既有构造协议复制幂次映射。
    /// Copy a power mapping through the host's established construction protocol.
    fn copy_powers(&mut self, powers: &Self::Powers) -> Result<Self::Powers, Self::Error>;

    /// 准备可复用的幂次加法协议。
    /// Prepare a reusable power-addition protocol.
    fn prepare_power_addition(&mut self) -> Result<Self::PowerAddition, Self::Error>;

    /// 通过已准备的协议相加幂次。
    /// Add powers through the prepared protocol.
    fn add_powers(
        &mut self,
        addition: &Self::PowerAddition,
        lhs: &Self::Power,
        rhs: &Self::Power,
    ) -> Result<Self::Power, Self::Error>;

    /// 准备可复用的幂次减法协议。
    /// Prepare a reusable power-subtraction protocol.
    fn prepare_power_subtraction(&mut self) -> Result<Self::PowerSubtraction, Self::Error>;

    /// 通过已准备的协议相减幂次。
    /// Subtract powers through the prepared protocol.
    fn subtract_powers(
        &mut self,
        subtraction: &Self::PowerSubtraction,
        lhs: &Self::Power,
        rhs: &Self::Power,
    ) -> Result<Self::Power, Self::Error>;

    /// 创建本次运算共享的零值。
    /// Create the zero value shared by one operation.
    fn zero(&mut self) -> Result<Self::Zero, Self::Error>;

    /// 将共享零值转换为缺省幂次。
    /// Convert the shared zero value to a missing-power default.
    fn power_from_zero(&mut self, zero: &Self::Zero) -> Result<Self::Power, Self::Error>;

    /// 将共享零值转换为零系数。
    /// Convert the shared zero value to a zero coefficient.
    fn coefficient_from_zero(
        &mut self,
        zero: &Self::Zero,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 打开幂次映射的 `items()` 顺序迭代器。
    /// Open the `items()` ordered cursor for a power mapping.
    fn power_item_cursor(
        &mut self,
        powers: &Self::Powers,
    ) -> Result<Self::PowerCursor, Self::Error>;

    /// 读取下一个幂次项。
    /// Read the next power entry.
    fn next_power_item(
        &mut self,
        cursor: &mut Self::PowerCursor,
    ) -> Result<Option<Self::PowerEntry>, Self::Error>;

    /// 将幂次项拆为符号与幂次。
    /// Split a power entry into its symbol and power.
    fn power_item_parts(
        &mut self,
        entry: Self::PowerEntry,
    ) -> Result<(Self::Symbol, Self::Power), Self::Error>;

    /// 查找映射中的幂次，保持缺失状态供 Rust 应用默认值。
    /// Look up a mapping power while preserving absence for Rust to apply the default.
    fn mapped_power(
        &mut self,
        powers: &Self::Powers,
        symbol: &Self::Symbol,
    ) -> Result<Option<Self::Power>, Self::Error>;

    /// 写入幂次。
    /// Write a power.
    fn set_power(
        &mut self,
        powers: &mut Self::Powers,
        symbol: &Self::Symbol,
        power: &Self::Power,
    ) -> Result<(), Self::Error>;

    /// 删除幂次。
    /// Delete a power.
    fn delete_power(
        &mut self,
        powers: &mut Self::Powers,
        symbol: &Self::Symbol,
    ) -> Result<(), Self::Error>;

    /// 通过宿主的既有相等协议判断幂次是否等于零。
    /// Determine whether a power equals zero through the host's established equality
    /// protocol.
    fn power_equals_zero(
        &mut self,
        power: &Self::Power,
        zero: &Self::Zero,
    ) -> Result<bool, Self::Error>;

    /// 通过宿主的既有乘法协议相乘系数。
    /// Multiply coefficients through the host's established multiplication protocol.
    fn multiply_coefficients(
        &mut self,
        lhs: &Self::Coefficient,
        rhs: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 通过宿主的既有相等协议判断系数是否等于零。
    /// Determine whether a coefficient equals zero through the host's established equality
    /// protocol.
    fn coefficient_equals_zero(
        &mut self,
        coefficient: &Self::Coefficient,
        zero: &Self::Zero,
    ) -> Result<bool, Self::Error>;

    /// 通过宿主的既有真除法协议相除系数。
    /// Divide coefficients through the host's established true-division protocol.
    fn divide_coefficients(
        &mut self,
        numerator: &Self::Coefficient,
        denominator: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;
}

type HostResult<R, T> =
    Result<T, MonomialArithmeticError<<R as MonomialArithmeticHostRuntime>::Error>>;

/// 按指定顺序相乘两个标准单项式。
/// Multiply two canonical monomials in the specified order.
pub fn multiply_monomials<R>(
    lhs: &R::Monomial,
    rhs: &R::Monomial,
    order: MonomialMultiplicationOrder,
    runtime: &mut R,
) -> HostResult<R, MonomialArithmeticResult<R::Coefficient, R::Powers>>
where
    R: MonomialArithmeticHostRuntime,
{
    let lhs_coefficient = runtime
        .monomial_coefficient(lhs)
        .map_err(MonomialArithmeticError::Host)?;
    let rhs_coefficient = runtime
        .monomial_coefficient(rhs)
        .map_err(MonomialArithmeticError::Host)?;
    let lhs_powers = runtime
        .monomial_powers(lhs)
        .map_err(MonomialArithmeticError::Host)?;
    let rhs_powers = runtime
        .monomial_powers(rhs)
        .map_err(MonomialArithmeticError::Host)?;

    match order {
        MonomialMultiplicationOrder::CoefficientFirst => {
            let coefficient = runtime
                .multiply_coefficients(&lhs_coefficient, &rhs_coefficient)
                .map_err(MonomialArithmeticError::Host)?;
            let powers = merge_powers(&lhs_powers, &rhs_powers, runtime)?;
            Ok(MonomialArithmeticResult {
                coefficient,
                powers,
            })
        }
        MonomialMultiplicationOrder::PowersFirst => {
            let powers = merge_powers(&lhs_powers, &rhs_powers, runtime)?;
            let coefficient = runtime
                .multiply_coefficients(&lhs_coefficient, &rhs_coefficient)
                .map_err(MonomialArithmeticError::Host)?;
            Ok(MonomialArithmeticResult {
                coefficient,
                powers,
            })
        }
    }
}

/// 按既有 Python 单项式语义相除两个标准单项式。
/// Divide two canonical monomials using the established Python monomial semantics.
///
/// 幂次处理始终在零除数判定之前完成；除数系数等于零时只跳过真除法并返回共享零值。
/// Power processing always completes before zero-divisor detection; an equal-zero divisor
/// skips true division and returns the shared zero.
pub fn divide_monomials<R>(
    lhs: &R::Monomial,
    rhs: &R::Monomial,
    runtime: &mut R,
) -> HostResult<R, MonomialArithmeticResult<R::Coefficient, R::Powers>>
where
    R: MonomialArithmeticHostRuntime,
{
    let lhs_coefficient = runtime
        .monomial_coefficient(lhs)
        .map_err(MonomialArithmeticError::Host)?;
    let rhs_coefficient = runtime
        .monomial_coefficient(rhs)
        .map_err(MonomialArithmeticError::Host)?;
    let lhs_powers = runtime
        .monomial_powers(lhs)
        .map_err(MonomialArithmeticError::Host)?;
    let rhs_powers = runtime
        .monomial_powers(rhs)
        .map_err(MonomialArithmeticError::Host)?;
    let (powers, zero) = subtract_powers(&lhs_powers, &rhs_powers, runtime)?;
    let coefficient = if runtime
        .coefficient_equals_zero(&rhs_coefficient, &zero)
        .map_err(MonomialArithmeticError::Host)?
    {
        runtime
            .coefficient_from_zero(&zero)
            .map_err(MonomialArithmeticError::Host)?
    } else {
        runtime
            .divide_coefficients(&lhs_coefficient, &rhs_coefficient)
            .map_err(MonomialArithmeticError::Host)?
    };
    Ok(MonomialArithmeticResult {
        coefficient,
        powers,
    })
}

fn merge_powers<R>(lhs: &R::Powers, rhs: &R::Powers, runtime: &mut R) -> HostResult<R, R::Powers>
where
    R: MonomialArithmeticHostRuntime,
{
    let mut result = runtime
        .copy_powers(lhs)
        .map_err(MonomialArithmeticError::Host)?;
    let addition = runtime
        .prepare_power_addition()
        .map_err(MonomialArithmeticError::Host)?;
    let zero = runtime.zero().map_err(MonomialArithmeticError::Host)?;
    let mut cursor = runtime
        .power_item_cursor(rhs)
        .map_err(MonomialArithmeticError::Host)?;
    while let Some(entry) = runtime
        .next_power_item(&mut cursor)
        .map_err(MonomialArithmeticError::Host)?
    {
        let (symbol, power) = runtime
            .power_item_parts(entry)
            .map_err(MonomialArithmeticError::Host)?;
        let current = match runtime
            .mapped_power(&result, &symbol)
            .map_err(MonomialArithmeticError::Host)?
        {
            Some(current) => current,
            None => runtime
                .power_from_zero(&zero)
                .map_err(MonomialArithmeticError::Host)?,
        };
        let combined = runtime
            .add_powers(&addition, &current, &power)
            .map_err(MonomialArithmeticError::Host)?;
        runtime
            .set_power(&mut result, &symbol, &combined)
            .map_err(MonomialArithmeticError::Host)?;
    }
    Ok(result)
}

fn subtract_powers<R>(
    lhs: &R::Powers,
    rhs: &R::Powers,
    runtime: &mut R,
) -> HostResult<R, (R::Powers, R::Zero)>
where
    R: MonomialArithmeticHostRuntime,
{
    let mut result = runtime
        .copy_powers(lhs)
        .map_err(MonomialArithmeticError::Host)?;
    let subtraction = runtime
        .prepare_power_subtraction()
        .map_err(MonomialArithmeticError::Host)?;
    let zero = runtime.zero().map_err(MonomialArithmeticError::Host)?;
    let mut cursor = runtime
        .power_item_cursor(rhs)
        .map_err(MonomialArithmeticError::Host)?;
    while let Some(entry) = runtime
        .next_power_item(&mut cursor)
        .map_err(MonomialArithmeticError::Host)?
    {
        let (symbol, power) = runtime
            .power_item_parts(entry)
            .map_err(MonomialArithmeticError::Host)?;
        let current = runtime
            .mapped_power(&result, &symbol)
            .map_err(MonomialArithmeticError::Host)?;
        let (current_power, power_exists) = match current {
            Some(current) => (current, true),
            None => (
                runtime
                    .power_from_zero(&zero)
                    .map_err(MonomialArithmeticError::Host)?,
                false,
            ),
        };
        let difference = runtime
            .subtract_powers(&subtraction, &current_power, &power)
            .map_err(MonomialArithmeticError::Host)?;
        if runtime
            .power_equals_zero(&difference, &zero)
            .map_err(MonomialArithmeticError::Host)?
        {
            if power_exists {
                runtime
                    .delete_power(&mut result, &symbol)
                    .map_err(MonomialArithmeticError::Host)?;
            }
        } else {
            runtime
                .set_power(&mut result, &symbol, &difference)
                .map_err(MonomialArithmeticError::Host)?;
        }
    }
    Ok((result, zero))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{
        MonomialArithmeticError, MonomialArithmeticHostRuntime, MonomialMultiplicationOrder,
        divide_monomials, multiply_monomials,
    };

    #[derive(Clone, Debug, PartialEq)]
    struct Monomial {
        name: &'static str,
        coefficient: f64,
        powers: Vec<(String, i32)>,
    }

    #[derive(Debug)]
    struct Cursor {
        entries: VecDeque<(String, i32)>,
    }

    #[derive(Debug, Default)]
    struct Runtime {
        events: Vec<String>,
        fail_coefficient: Option<&'static str>,
        fail_multiply: bool,
    }

    impl Runtime {
        fn event(&mut self, event: impl Into<String>) {
            self.events.push(event.into());
        }
    }

    impl MonomialArithmeticHostRuntime for Runtime {
        type Monomial = Monomial;
        type Coefficient = f64;
        type Powers = Vec<(String, i32)>;
        type Symbol = String;
        type Power = i32;
        type Zero = &'static str;
        type PowerCursor = Cursor;
        type PowerEntry = (String, i32);
        type PowerAddition = ();
        type PowerSubtraction = ();
        type Error = &'static str;

        fn monomial_coefficient(
            &mut self,
            monomial: &Self::Monomial,
        ) -> Result<Self::Coefficient, Self::Error> {
            self.event(format!("coefficient:{}", monomial.name));
            if self.fail_coefficient == Some(monomial.name) {
                return Err("coefficient failed");
            }
            Ok(monomial.coefficient)
        }

        fn monomial_powers(
            &mut self,
            monomial: &Self::Monomial,
        ) -> Result<Self::Powers, Self::Error> {
            self.event(format!("powers:{}", monomial.name));
            Ok(monomial.powers.clone())
        }

        fn copy_powers(&mut self, powers: &Self::Powers) -> Result<Self::Powers, Self::Error> {
            self.event("copy");
            Ok(powers.clone())
        }

        fn prepare_power_addition(&mut self) -> Result<Self::PowerAddition, Self::Error> {
            self.event("prepare-add");
            Ok(())
        }

        fn add_powers(
            &mut self,
            _addition: &Self::PowerAddition,
            lhs: &Self::Power,
            rhs: &Self::Power,
        ) -> Result<Self::Power, Self::Error> {
            self.event(format!("add:{lhs}:{rhs}"));
            Ok(lhs + rhs)
        }

        fn prepare_power_subtraction(&mut self) -> Result<Self::PowerSubtraction, Self::Error> {
            self.event("prepare-subtract");
            Ok(())
        }

        fn subtract_powers(
            &mut self,
            _subtraction: &Self::PowerSubtraction,
            lhs: &Self::Power,
            rhs: &Self::Power,
        ) -> Result<Self::Power, Self::Error> {
            self.event(format!("subtract:{lhs}:{rhs}"));
            Ok(lhs - rhs)
        }

        fn zero(&mut self) -> Result<Self::Zero, Self::Error> {
            self.event("zero");
            Ok("zero")
        }

        fn power_from_zero(&mut self, _zero: &Self::Zero) -> Result<Self::Power, Self::Error> {
            self.event("default-power");
            Ok(0)
        }

        fn coefficient_from_zero(
            &mut self,
            _zero: &Self::Zero,
        ) -> Result<Self::Coefficient, Self::Error> {
            self.event("zero-coefficient");
            Ok(0.0)
        }

        fn power_item_cursor(
            &mut self,
            powers: &Self::Powers,
        ) -> Result<Self::PowerCursor, Self::Error> {
            self.event("cursor");
            Ok(Cursor {
                entries: powers.iter().cloned().collect(),
            })
        }

        fn next_power_item(
            &mut self,
            cursor: &mut Self::PowerCursor,
        ) -> Result<Option<Self::PowerEntry>, Self::Error> {
            self.event("next");
            Ok(cursor.entries.pop_front())
        }

        fn power_item_parts(
            &mut self,
            entry: Self::PowerEntry,
        ) -> Result<(Self::Symbol, Self::Power), Self::Error> {
            self.event(format!("parts:{}:{}", entry.0, entry.1));
            Ok(entry)
        }

        fn mapped_power(
            &mut self,
            powers: &Self::Powers,
            symbol: &Self::Symbol,
        ) -> Result<Option<Self::Power>, Self::Error> {
            self.event(format!("get:{symbol}"));
            Ok(powers
                .iter()
                .find(|(candidate, _)| candidate == symbol)
                .map(|(_, power)| *power))
        }

        fn set_power(
            &mut self,
            powers: &mut Self::Powers,
            symbol: &Self::Symbol,
            power: &Self::Power,
        ) -> Result<(), Self::Error> {
            self.event(format!("set:{symbol}:{power}"));
            if let Some((_, current)) = powers.iter_mut().find(|(candidate, _)| candidate == symbol)
            {
                *current = *power;
            } else {
                powers.push((symbol.clone(), *power));
            }
            Ok(())
        }

        fn delete_power(
            &mut self,
            powers: &mut Self::Powers,
            symbol: &Self::Symbol,
        ) -> Result<(), Self::Error> {
            self.event(format!("delete:{symbol}"));
            powers.retain(|(candidate, _)| candidate != symbol);
            Ok(())
        }

        fn power_equals_zero(
            &mut self,
            power: &Self::Power,
            zero: &Self::Zero,
        ) -> Result<bool, Self::Error> {
            assert_eq!(*zero, "zero");
            self.event(format!("power-eq-zero:{power}"));
            Ok(*power == 0)
        }

        fn multiply_coefficients(
            &mut self,
            lhs: &Self::Coefficient,
            rhs: &Self::Coefficient,
        ) -> Result<Self::Coefficient, Self::Error> {
            self.event(format!("multiply:{lhs}:{rhs}"));
            if self.fail_multiply {
                return Err("multiply failed");
            }
            Ok(lhs * rhs)
        }

        fn coefficient_equals_zero(
            &mut self,
            coefficient: &Self::Coefficient,
            zero: &Self::Zero,
        ) -> Result<bool, Self::Error> {
            assert_eq!(*zero, "zero");
            self.event(format!("coefficient-eq-zero:{coefficient}"));
            Ok(*coefficient == 0.0)
        }

        fn divide_coefficients(
            &mut self,
            numerator: &Self::Coefficient,
            denominator: &Self::Coefficient,
        ) -> Result<Self::Coefficient, Self::Error> {
            self.event(format!("divide:{numerator}:{denominator}"));
            Ok(numerator / denominator)
        }
    }

    fn monomial(name: &'static str, coefficient: f64, powers: &[(&str, i32)]) -> Monomial {
        Monomial {
            name,
            coefficient,
            powers: powers
                .iter()
                .map(|(symbol, power)| ((*symbol).to_string(), *power))
                .collect(),
        }
    }

    #[test]
    fn coefficient_first_reads_all_parts_then_multiplies_before_merging() {
        let lhs = monomial("lhs", 2.0, &[("x", 2), ("y", 1)]);
        let rhs = monomial("rhs", 3.0, &[("y", 4), ("z", 5)]);
        let mut runtime = Runtime::default();

        let result = multiply_monomials(
            &lhs,
            &rhs,
            MonomialMultiplicationOrder::CoefficientFirst,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(result.coefficient, 6.0);
        assert_eq!(
            result.powers,
            vec![
                ("x".to_string(), 2),
                ("y".to_string(), 5),
                ("z".to_string(), 5),
            ]
        );
        assert_eq!(
            runtime.events,
            vec![
                "coefficient:lhs",
                "coefficient:rhs",
                "powers:lhs",
                "powers:rhs",
                "multiply:2:3",
                "copy",
                "prepare-add",
                "zero",
                "cursor",
                "next",
                "parts:y:4",
                "get:y",
                "add:1:4",
                "set:y:5",
                "next",
                "parts:z:5",
                "get:z",
                "default-power",
                "add:0:5",
                "set:z:5",
                "next",
            ]
        );
    }

    #[test]
    fn powers_first_merges_before_multiplying_coefficients() {
        let lhs = monomial("lhs", 2.0, &[("x", 2)]);
        let rhs = monomial("rhs", 3.0, &[("x", 1)]);
        let mut runtime = Runtime::default();

        let result = multiply_monomials(
            &lhs,
            &rhs,
            MonomialMultiplicationOrder::PowersFirst,
            &mut runtime,
        )
        .unwrap();

        assert_eq!(result.coefficient, 6.0);
        assert_eq!(result.powers, vec![("x".to_string(), 3)]);
        assert_eq!(
            runtime.events,
            vec![
                "coefficient:lhs",
                "coefficient:rhs",
                "powers:lhs",
                "powers:rhs",
                "copy",
                "prepare-add",
                "zero",
                "cursor",
                "next",
                "parts:x:1",
                "get:x",
                "add:2:1",
                "set:x:3",
                "next",
                "multiply:2:3",
            ]
        );
    }

    #[test]
    fn division_removes_existing_zero_power_and_skips_absent_zero_power() {
        let lhs = monomial("lhs", 6.0, &[("x", 2), ("y", 1)]);
        let rhs = monomial("rhs", 2.0, &[("x", 2), ("z", 0)]);
        let mut runtime = Runtime::default();

        let result = divide_monomials(&lhs, &rhs, &mut runtime).unwrap();

        assert_eq!(result.coefficient, 3.0);
        assert_eq!(result.powers, vec![("y".to_string(), 1)]);
        assert_eq!(
            runtime.events,
            vec![
                "coefficient:lhs",
                "coefficient:rhs",
                "powers:lhs",
                "powers:rhs",
                "copy",
                "prepare-subtract",
                "zero",
                "cursor",
                "next",
                "parts:x:2",
                "get:x",
                "subtract:2:2",
                "power-eq-zero:0",
                "delete:x",
                "next",
                "parts:z:0",
                "get:z",
                "default-power",
                "subtract:0:0",
                "power-eq-zero:0",
                "next",
                "coefficient-eq-zero:2",
                "divide:6:2",
            ]
        );
    }

    #[test]
    fn zero_divisor_skips_division_after_processing_powers() {
        let lhs = monomial("lhs", 6.0, &[("x", 2)]);
        let rhs = monomial("rhs", 0.0, &[("x", 1)]);
        let mut runtime = Runtime::default();

        let result = divide_monomials(&lhs, &rhs, &mut runtime).unwrap();

        assert_eq!(result.coefficient, 0.0);
        assert_eq!(result.powers, vec![("x".to_string(), 1)]);
        assert_eq!(
            runtime.events.last().map(String::as_str),
            Some("zero-coefficient")
        );
        assert!(runtime.events.iter().any(|event| event == "subtract:2:1"));
        assert!(
            !runtime
                .events
                .iter()
                .any(|event| event.starts_with("divide:"))
        );
    }

    #[test]
    fn protocol_failure_short_circuits_before_later_reads_or_merges() {
        let lhs = monomial("lhs", 1.0, &[("x", 1)]);
        let rhs = monomial("rhs", 2.0, &[("y", 1)]);
        let mut runtime = Runtime {
            fail_coefficient: Some("lhs"),
            ..Runtime::default()
        };

        let error = multiply_monomials(
            &lhs,
            &rhs,
            MonomialMultiplicationOrder::PowersFirst,
            &mut runtime,
        )
        .unwrap_err();

        assert!(matches!(
            error,
            MonomialArithmeticError::Host("coefficient failed")
        ));
        assert_eq!(runtime.events, vec!["coefficient:lhs"]);
    }
}
