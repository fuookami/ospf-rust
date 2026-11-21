//! 宿主比例值运算。 / Host scale-value operations.
//!
//! Rust owns the two distinct scale formulas and branch order. The host supplies field
//! access and concrete numeric/object protocols without narrowing arbitrary values to `f64`.

/// 宿主比例值运算协议。 / Host protocol for scale-value operations.
pub trait HostScaleRuntime<T> {
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 读取宿主字段。 / Read a host field.
    fn field(&mut self, owner: &T, name: &str) -> Result<T, Self::Error>;

    /// 按宿主 `isinstance` 语义分类值。 / Classify a value through host `isinstance` semantics.
    fn is_instance(&mut self, value: &T, class: &T) -> Result<bool, Self::Error>;

    /// 执行宿主 `==`。 / Evaluate host `==`.
    fn equal(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 执行宿主 `!=`。 / Evaluate host `!=`.
    fn not_equal(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 按宿主真值协议判断值。 / Evaluate a value through the host truth protocol.
    fn truthy(&mut self, value: &T) -> Result<bool, Self::Error>;

    /// 执行宿主乘法。 / Evaluate host multiplication.
    fn multiply(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 执行宿主真除法。 / Evaluate host true division.
    fn divide(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 执行宿主 `hash`。 / Evaluate host `hash`.
    fn hash(&mut self, value: &T) -> Result<T, Self::Error>;

    /// 按宿主 `format(value, "")` 语义格式化值。 / Format through host `format(value, "")`.
    fn format(&mut self, value: &T) -> Result<String, Self::Error>;

    /// 创建宿主浮点零。 / Create a host floating zero.
    fn zero_f64(&mut self) -> Result<T, Self::Error>;

    /// 创建宿主浮点一。 / Create a host floating one.
    fn one_f64(&mut self) -> Result<T, Self::Error>;
}

/// 宿主相等比较结果。 / Host equality-comparison result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostScaleEquality<T> {
    /// 比较可执行并保留宿主结果。 / Comparison ran and retains the host result.
    Comparable(T),
    /// 类型不匹配，宿主应返回 `NotImplemented`。 / Type mismatch; the host returns `NotImplemented`.
    NotComparable,
}

/// 宿主不等比较结果。 / Host inequality-comparison result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostScaleInequality<T> {
    /// 比较可执行并保留宿主结果。 / Comparison ran and retains the host result.
    Comparable(T),
    /// 类型不匹配，宿主应返回 `NotImplemented`。 / Type mismatch; the host returns `NotImplemented`.
    NotComparable,
}

fn field<T, R>(owner: &T, name: &str, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    runtime.field(owner, name)
}

fn is_zero<T, R>(value: &T, runtime: &mut R) -> Result<bool, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let zero = runtime.zero_f64()?;
    let comparison = runtime.equal(value, &zero)?;
    runtime.truthy(&comparison)
}

/// 创建普通比例的单位值 `1.0`。 / Produce the ordinary-scale identity value `1.0`.
pub fn identity<T, R>(runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    runtime.one_f64()
}

/// 创建普通比例的零值 `0.0`。 / Produce the ordinary-scale zero value `0.0`.
pub fn zero<T, R>(runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    runtime.zero_f64()
}

/// 组合两个普通比例：`left.value * right.value`。
/// Compose two ordinary scales as `left.value * right.value`.
pub fn multiply<T, R>(left: &T, right: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let left_value = field(left, "value", runtime)?;
    let right_value = field(right, "value", runtime)?;
    runtime.multiply(&left_value, &right_value)
}

/// 普通比例除法；零除数返回正 `0.0`，且不读取被除数。
/// Divide ordinary scales; a zero divisor returns positive `0.0` without reading the dividend.
pub fn divide<T, R>(left: &T, right: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let divisor = field(right, "value", runtime)?;
    if is_zero(&divisor, runtime)? {
        return runtime.zero_f64();
    }
    let dividend = field(left, "value", runtime)?;
    runtime.divide(&dividend, &divisor)
}

/// 精确比较普通比例。 / Compare ordinary scales exactly.
pub fn exact_equality<T, R>(
    owner: &T,
    other: &T,
    class: &T,
    runtime: &mut R,
) -> Result<HostScaleEquality<T>, R::Error>
where
    R: HostScaleRuntime<T>,
{
    if !runtime.is_instance(other, class)? {
        return Ok(HostScaleEquality::NotComparable);
    }
    let left_value = field(owner, "value", runtime)?;
    let right_value = field(other, "value", runtime)?;
    Ok(HostScaleEquality::Comparable(
        runtime.equal(&left_value, &right_value)?,
    ))
}

/// 精确比较普通比例并执行宿主 `!=`。 / Compare ordinary scales exactly through host `!=`.
pub fn not_equal<T, R>(
    owner: &T,
    other: &T,
    class: &T,
    runtime: &mut R,
) -> Result<HostScaleInequality<T>, R::Error>
where
    R: HostScaleRuntime<T>,
{
    if !runtime.is_instance(other, class)? {
        return Ok(HostScaleInequality::NotComparable);
    }
    let left_value = field(owner, "value", runtime)?;
    let right_value = field(other, "value", runtime)?;
    Ok(HostScaleInequality::Comparable(
        runtime.not_equal(&left_value, &right_value)?,
    ))
}

/// 哈希普通比例的 `value`。 / Hash the ordinary scale's `value`.
pub fn hash<T, R>(owner: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let value = field(owner, "value", runtime)?;
    runtime.hash(&value)
}

/// 格式化普通比例为 `Scale(<value>)`。 / Format an ordinary scale as `Scale(<value>)`.
pub fn repr<T, R>(owner: &T, runtime: &mut R) -> Result<String, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let value = field(owner, "value", runtime)?;
    Ok(format!("Scale({})", runtime.format(&value)?))
}

/// 将普通比例应用到值：`value * scale.value`。 / Apply an ordinary scale as `value * scale.value`.
pub fn apply<T, R>(owner: &T, value: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let scale = field(owner, "value", runtime)?;
    runtime.multiply(value, &scale)
}

/// 计算普通比例的逆；零返回正 `0.0`。 / Invert an ordinary scale; zero returns positive `0.0`.
pub fn inverse<T, R>(owner: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let value = field(owner, "value", runtime)?;
    if is_zero(&value, runtime)? {
        return runtime.zero_f64();
    }
    let one = runtime.one_f64()?;
    runtime.divide(&one, &value)
}

/// 将缩放因子应用到值：`value * scale.factor`。 / Apply a factor scale as `value * scale.factor`.
pub fn factor_apply<T, R>(owner: &T, value: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let factor = field(owner, "factor", runtime)?;
    runtime.multiply(value, &factor)
}

/// 计算缩放因子的逆：`1.0 / factor`，保留宿主零除错误。
/// Invert a factor scale as `1.0 / factor`, preserving the host zero-division error.
pub fn factor_inverse<T, R>(owner: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostScaleRuntime<T>,
{
    let factor = field(owner, "factor", runtime)?;
    let one = runtime.one_f64()?;
    runtime.divide(&one, &factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Value(i32);

    impl HostScaleRuntime<Value> for Runtime {
        type Error = &'static str;

        fn field(&mut self, owner: &Value, name: &str) -> Result<Value, Self::Error> {
            self.events.push(format!("field:{name}"));
            Ok(*owner)
        }

        fn is_instance(&mut self, _value: &Value, _class: &Value) -> Result<bool, Self::Error> {
            Ok(true)
        }

        fn equal(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.events.push("eq".to_string());
            Ok(Value(i32::from(left.0 == right.0)))
        }

        fn not_equal(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.events.push("ne".to_string());
            Ok(Value(i32::from(left.0 != right.0)))
        }

        fn truthy(&mut self, value: &Value) -> Result<bool, Self::Error> {
            self.events.push("bool".to_string());
            Ok(value.0 != 0)
        }

        fn multiply(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.events.push("mul".to_string());
            Ok(Value(left.0 * right.0))
        }

        fn divide(&mut self, left: &Value, right: &Value) -> Result<Value, Self::Error> {
            self.events.push("div".to_string());
            Ok(Value(left.0 / right.0))
        }

        fn hash(&mut self, value: &Value) -> Result<Value, Self::Error> {
            self.events.push("hash".to_string());
            Ok(*value)
        }

        fn format(&mut self, value: &Value) -> Result<String, Self::Error> {
            self.events.push("format".to_string());
            Ok(value.0.to_string())
        }

        fn zero_f64(&mut self) -> Result<Value, Self::Error> {
            self.events.push("zero".to_string());
            Ok(Value(0))
        }

        fn one_f64(&mut self) -> Result<Value, Self::Error> {
            self.events.push("one".to_string());
            Ok(Value(1))
        }
    }

    #[test]
    fn ordinary_division_short_circuits_before_the_dividend() {
        let mut runtime = Runtime::default();
        assert_eq!(divide(&Value(5), &Value(0), &mut runtime), Ok(Value(0)));
        assert_eq!(
            runtime.events,
            ["field:value", "zero", "eq", "bool", "zero"]
        );
    }

    #[test]
    fn ordinary_inverse_short_circuits_zero() {
        let mut runtime = Runtime::default();
        assert_eq!(inverse(&Value(0), &mut runtime), Ok(Value(0)));
        assert_eq!(
            runtime.events,
            ["field:value", "zero", "eq", "bool", "zero"]
        );
    }

    #[test]
    fn ordinary_apply_reads_the_scale_before_multiplying() {
        let mut runtime = Runtime::default();
        assert_eq!(apply(&Value(3), &Value(4), &mut runtime), Ok(Value(12)));
        assert_eq!(runtime.events, ["field:value", "mul"]);
    }

    #[test]
    fn factor_inverse_preserves_host_division() {
        let mut runtime = Runtime::default();
        assert_eq!(factor_inverse(&Value(4), &mut runtime), Ok(Value(0)));
        assert_eq!(runtime.events, ["field:factor", "one", "div"]);
    }
}
