//! 公共有理数的宿主协议控制流 / Host-protocol control flow for public rationals.
//!
//! 本模块定义运算顺序、短路和比较决策，宿主继续提供字段、数值槽和构造协议。
//! This module defines operation order, short-circuiting and comparison decisions while
//! hosts continue to provide fields, numeric slots and construction protocols.

/// 公共有理数相等结果 / Public-rational equality outcome.
#[derive(Debug, PartialEq, Eq)]
pub enum BareRationalEquality<O> {
    /// 对方不是公共有理数 / The other value is not a public rational.
    NotComparable,
    /// 保留宿主比较结果 / Retain the host comparison result.
    Comparable(O),
}

/// 公共有理数全序结果 / Public-rational total-order result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BareRationalOrdering {
    /// 小于 / Less than.
    Less,
    /// 等于 / Equal.
    Equal,
    /// 大于 / Greater than.
    Greater,
}

/// 公共有理数宿主协议 / Public-rational host protocol.
pub trait BareRationalProtocol {
    /// 宿主对象 / Host object.
    type Object;
    /// 协议错误 / Protocol error.
    type Error;

    /// 获取当前公开类 / Obtain the current public class.
    fn rational_class(&mut self) -> Result<Self::Object, Self::Error>;
    /// 判断对象实例 / Test object instance.
    fn is_instance(
        &mut self,
        value: &Self::Object,
        class: &Self::Object,
    ) -> Result<bool, Self::Error>;
    /// 读取字段 / Read a field.
    fn member(&mut self, value: &Self::Object, name: &str) -> Result<Self::Object, Self::Error>;
    /// 执行相等槽 / Execute an equality slot.
    fn equal(
        &mut self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 直接调用左操作数的 `__eq__` / Call the left operand's `__eq__` directly.
    fn call_equal(
        &mut self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 执行真值协议 / Execute the truth protocol.
    fn truthy(&mut self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 执行一元负号 / Execute unary negation.
    fn negate(&mut self, value: &Self::Object) -> Result<Self::Object, Self::Error>;
    /// 执行加法 / Execute addition.
    fn add(
        &mut self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 执行真除法 / Execute true division.
    fn divide(
        &mut self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 直接调用左操作数的 `__lt__` / Call the left operand's `__lt__` directly.
    fn call_less(
        &mut self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 执行小于比较并求真值 / Execute less-than comparison and obtain its truth.
    fn less_than(&mut self, left: &Self::Object, right: &Self::Object)
    -> Result<bool, Self::Error>;
    /// 执行大于比较并求真值 / Execute greater-than comparison and obtain its truth.
    fn greater_than(
        &mut self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<bool, Self::Error>;
}

/// 保留 `self + (-other)` 的宿主派发顺序 / Preserve host dispatch order for `self + (-other)`.
pub fn bare_rational_subtract_with<P>(
    protocol: &mut P,
    owner: &P::Object,
    other: &P::Object,
) -> Result<P::Object, P::Error>
where
    P: BareRationalProtocol,
{
    let negated = protocol.negate(other)?;
    protocol.add(owner, &negated)
}

/// 按公开字段顺序执行类型检查和短路相等 / Perform type checking and short-circuit equality in public-field order.
pub fn bare_rational_equal_with<P>(
    protocol: &mut P,
    owner: &P::Object,
    other: &P::Object,
) -> Result<BareRationalEquality<P::Object>, P::Error>
where
    P: BareRationalProtocol,
{
    let class = protocol.rational_class()?;
    if !protocol.is_instance(other, &class)? {
        return Ok(BareRationalEquality::NotComparable);
    }
    let owner_numerator = protocol.member(owner, "numerator")?;
    let other_numerator = protocol.member(other, "numerator")?;
    let numerator_equal = protocol.equal(&owner_numerator, &other_numerator)?;
    if !protocol.truthy(&numerator_equal)? {
        return Ok(BareRationalEquality::Comparable(numerator_equal));
    }
    let owner_denominator = protocol.member(owner, "denominator")?;
    let other_denominator = protocol.member(other, "denominator")?;
    let denominator_equal = protocol.equal(&owner_denominator, &other_denominator)?;
    Ok(BareRationalEquality::Comparable(denominator_equal))
}

/// 执行 `not other.__lt__(owner)` / Execute `not other.__lt__(owner)`.
pub fn bare_rational_less_equal_with<P>(
    protocol: &mut P,
    owner: &P::Object,
    other: &P::Object,
) -> Result<bool, P::Error>
where
    P: BareRationalProtocol,
{
    let value = protocol.call_less(other, owner)?;
    Ok(!protocol.truthy(&value)?)
}

/// 保留 `not self.__eq__(other)` 的宿主派发顺序 / Preserve host dispatch order for `not self.__eq__(other)`.
pub fn bare_rational_not_equal_with<P>(
    protocol: &mut P,
    owner: &P::Object,
    other: &P::Object,
) -> Result<BareRationalEquality<bool>, P::Error>
where
    P: BareRationalProtocol,
{
    let class = protocol.rational_class()?;
    if !protocol.is_instance(other, &class)? {
        return Ok(BareRationalEquality::NotComparable);
    }
    let value = protocol.call_equal(owner, other)?;
    Ok(BareRationalEquality::Comparable(!protocol.truthy(&value)?))
}

/// 执行 `other.__lt__(owner)` / Execute `other.__lt__(owner)`.
pub fn bare_rational_greater_than_with<P>(
    protocol: &mut P,
    owner: &P::Object,
    other: &P::Object,
) -> Result<P::Object, P::Error>
where
    P: BareRationalProtocol,
{
    protocol.call_less(other, owner)
}

/// 执行 `not owner.__lt__(other)` / Execute `not owner.__lt__(other)`.
pub fn bare_rational_greater_equal_with<P>(
    protocol: &mut P,
    owner: &P::Object,
    other: &P::Object,
) -> Result<bool, P::Error>
where
    P: BareRationalProtocol,
{
    let value = protocol.call_less(owner, other)?;
    Ok(!protocol.truthy(&value)?)
}

/// 执行公开 `<`、`>` 短路顺序并返回全序 / Execute public `<` and `>` short-circuit order and return total order.
pub fn bare_rational_order_with<P>(
    protocol: &mut P,
    owner: &P::Object,
    other: &P::Object,
) -> Result<BareRationalOrdering, P::Error>
where
    P: BareRationalProtocol,
{
    if protocol.less_than(owner, other)? {
        return Ok(BareRationalOrdering::Less);
    }
    if protocol.greater_than(owner, other)? {
        return Ok(BareRationalOrdering::Greater);
    }
    Ok(BareRationalOrdering::Equal)
}

/// 执行公开整数比值的真除法 / Execute true division of the public integer ratio.
pub fn bare_rational_float_with<P>(
    protocol: &mut P,
    owner: &P::Object,
) -> Result<P::Object, P::Error>
where
    P: BareRationalProtocol,
{
    let numerator = protocol.member(owner, "numerator")?;
    let denominator = protocol.member(owner, "denominator")?;
    protocol.divide(&numerator, &denominator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
        numerator_equal: bool,
    }

    impl BareRationalProtocol for Runtime {
        type Object = i32;
        type Error = ();

        fn rational_class(&mut self) -> Result<Self::Object, Self::Error> {
            self.events.push("class".into());
            Ok(0)
        }

        fn is_instance(
            &mut self,
            value: &Self::Object,
            class: &Self::Object,
        ) -> Result<bool, Self::Error> {
            self.events.push(format!("instance:{value}:{class}"));
            Ok(*value >= 0)
        }

        fn member(
            &mut self,
            value: &Self::Object,
            name: &str,
        ) -> Result<Self::Object, Self::Error> {
            self.events.push(format!("member:{value}:{name}"));
            Ok(match name {
                "numerator" => *value,
                "denominator" => *value + 1,
                _ => return Err(()),
            })
        }

        fn equal(
            &mut self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.events.push(format!("equal:{left}:{right}"));
            Ok(i32::from(if self.events.len() % 2 == 0 {
                left == right
            } else {
                self.numerator_equal
            }))
        }

        fn call_equal(
            &mut self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.events.push(format!("call_equal:{left}:{right}"));
            Ok(i32::from(left == right))
        }

        fn truthy(&mut self, value: &Self::Object) -> Result<bool, Self::Error> {
            self.events.push(format!("truth:{value}"));
            Ok(*value != 0)
        }

        fn negate(&mut self, value: &Self::Object) -> Result<Self::Object, Self::Error> {
            self.events.push(format!("negate:{value}"));
            Ok(-value)
        }

        fn add(
            &mut self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.events.push(format!("add:{left}:{right}"));
            Ok(left + right)
        }

        fn divide(
            &mut self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.events.push(format!("divide:{left}:{right}"));
            Ok(left / right)
        }

        fn call_less(
            &mut self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<Self::Object, Self::Error> {
            self.events.push(format!("call_less:{left}:{right}"));
            Ok(i32::from(left < right))
        }

        fn less_than(
            &mut self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<bool, Self::Error> {
            self.events.push(format!("less_than:{left}:{right}"));
            Ok(left < right)
        }

        fn greater_than(
            &mut self,
            left: &Self::Object,
            right: &Self::Object,
        ) -> Result<bool, Self::Error> {
            self.events.push(format!("greater_than:{left}:{right}"));
            Ok(left > right)
        }
    }

    #[test]
    fn subtraction_retains_negate_then_add_dispatch() {
        let mut runtime = Runtime::default();
        assert_eq!(bare_rational_subtract_with(&mut runtime, &7, &3), Ok(4));
        assert_eq!(runtime.events, ["negate:3", "add:7:-3"]);
    }

    #[test]
    fn equality_checks_instance_before_fields_and_short_circuits() {
        let mut runtime = Runtime::default();
        assert_eq!(
            bare_rational_equal_with(&mut runtime, &1, &-1),
            Ok(BareRationalEquality::NotComparable)
        );
        assert_eq!(runtime.events, ["class", "instance:-1:0"]);

        runtime.events.clear();
        runtime.numerator_equal = false;
        let value = bare_rational_equal_with(&mut runtime, &2, &3);
        assert!(matches!(value, Ok(BareRationalEquality::Comparable(0))));
        assert_eq!(
            runtime.events,
            [
                "class",
                "instance:3:0",
                "member:2:numerator",
                "member:3:numerator",
                "equal:2:3",
                "truth:0",
            ]
        );
    }

    #[test]
    fn derived_comparisons_retain_direct_less_dispatch_and_negation() {
        let mut runtime = Runtime::default();
        assert_eq!(
            bare_rational_less_equal_with(&mut runtime, &3, &2),
            Ok(false)
        );
        assert_eq!(bare_rational_greater_than_with(&mut runtime, &3, &2), Ok(1));
        assert_eq!(
            bare_rational_greater_equal_with(&mut runtime, &3, &3),
            Ok(true)
        );
        assert_eq!(
            runtime.events,
            [
                "call_less:2:3",
                "truth:1",
                "call_less:2:3",
                "call_less:3:3",
                "truth:0",
            ]
        );
    }

    #[test]
    fn inequality_retains_owner_equal_dispatch() {
        let mut runtime = Runtime::default();
        assert_eq!(
            bare_rational_not_equal_with(&mut runtime, &3, &3),
            Ok(BareRationalEquality::Comparable(false))
        );
        assert_eq!(
            runtime.events,
            ["class", "instance:3:0", "call_equal:3:3", "truth:1",]
        );
    }

    #[test]
    fn total_order_short_circuits_greater_after_less() {
        let mut runtime = Runtime::default();
        assert_eq!(
            bare_rational_order_with(&mut runtime, &1, &2),
            Ok(BareRationalOrdering::Less)
        );
        assert_eq!(runtime.events, ["less_than:1:2"]);

        runtime.events.clear();
        assert_eq!(
            bare_rational_order_with(&mut runtime, &3, &2),
            Ok(BareRationalOrdering::Greater)
        );
        assert_eq!(runtime.events, ["less_than:3:2", "greater_than:3:2"]);
    }

    #[test]
    fn float_export_divides_fields_in_public_order() {
        let mut runtime = Runtime::default();
        assert_eq!(bare_rational_float_with(&mut runtime, &6), Ok(0));
        assert_eq!(
            runtime.events,
            ["member:6:numerator", "member:6:denominator", "divide:6:7"]
        );
    }
}
