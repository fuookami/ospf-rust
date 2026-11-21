//! 宿主容差值运算。 / Host toleranced-value operations.
//!
//! Rust owns the formulas, evaluation order and short-circuit decisions. The host supplies
//! field access and concrete arithmetic/comparison protocols, preserving arbitrary host values.

/// 宿主容差值运算协议。 / Host protocol for toleranced-value operations.
pub trait HostTolerancedRuntime<T> {
    /// 宿主协议错误。 / Host protocol error.
    type Error;

    /// 读取宿主字段。 / Read a host field.
    fn field(&mut self, owner: &T, name: &str) -> Result<T, Self::Error>;

    /// 按宿主 `isinstance` 语义分类值。 / Classify a value through host `isinstance` semantics.
    fn is_instance(&mut self, value: &T, class: &T) -> Result<bool, Self::Error>;

    /// 执行宿主 `<`。 / Evaluate host `<`.
    fn less_than(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 执行宿主 `<=`。 / Evaluate host `<=`.
    fn less_equal(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 执行宿主 `==`。 / Evaluate host `==`.
    fn equal(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 按宿主真值协议判断值。 / Evaluate a value through the host truth protocol.
    fn truthy(&mut self, value: &T) -> Result<bool, Self::Error>;

    /// 执行宿主 `left + right`。 / Evaluate host `left + right`.
    fn add(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 执行宿主 `left - right`。 / Evaluate host `left - right`.
    fn subtract(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 执行宿主 `left * right`。 / Evaluate host `left * right`.
    fn multiply(&mut self, left: &T, right: &T) -> Result<T, Self::Error>;

    /// 执行宿主 `abs(value)`。 / Evaluate host `abs(value)`.
    fn absolute(&mut self, value: &T) -> Result<T, Self::Error>;

    /// 读取宿主 `lower_bound` 属性。 / Read the host `lower_bound` property.
    fn lower_bound(&mut self, owner: &T) -> Result<T, Self::Error>;

    /// 读取宿主 `upper_bound` 属性。 / Read the host `upper_bound` property.
    fn upper_bound(&mut self, owner: &T) -> Result<T, Self::Error>;

    /// 动态调用宿主相等协议。 / Dynamically invoke the host equality protocol.
    fn call_equal(&mut self, owner: &T, other: &T) -> Result<T, Self::Error>;

    /// 创建负容差比较使用的宿主整数零。 / Create the host integer zero used for negative-tolerance comparison.
    fn zero(&mut self) -> Result<T, Self::Error>;

    /// 创建替换负容差使用的宿主浮点零。 / Create the host floating zero used to replace a negative tolerance.
    fn normalized_zero(&mut self) -> Result<T, Self::Error>;
}

/// 相等比较结果。 / Equality-comparison result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostTolerancedEquality<T> {
    /// 比较可执行，保留第二步或第一步的宿主结果。 / Comparable, retaining the host result.
    Comparable(T),
    /// 类型不匹配，宿主应返回 `NotImplemented`。 / Type mismatch; the host returns `NotImplemented`.
    NotComparable,
}

/// 不等比较结果。 / Inequality-comparison result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostTolerancedInequality {
    /// 可比较的布尔结果。 / Comparable boolean result.
    Comparable(bool),
    /// 类型不匹配，宿主应返回 `NotImplemented`。 / Type mismatch; the host returns `NotImplemented`.
    NotComparable,
}

/// 容差值运算产生的两个字段。 / The two fields produced by a toleranced-value operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostTolerancedValues<T> {
    pub value: T,
    pub tolerance: T,
}

fn value<T, R>(owner: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    runtime.field(owner, "value")
}

fn tolerance<T, R>(owner: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    runtime.field(owner, "tolerance")
}

/// 将负容差截断为零；返回零值表示应替换，返回 `None` 表示保留原值。
/// Clamp a negative tolerance to zero; `Some(zero)` replaces the value and `None` preserves it.
pub fn normalize_tolerance<T, R>(raw: &T, runtime: &mut R) -> Result<Option<T>, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    let zero = runtime.zero()?;
    let negative = runtime.less_than(raw, &zero)?;
    if runtime.truthy(&negative)? {
        Ok(Some(runtime.normalized_zero()?))
    } else {
        Ok(None)
    }
}

/// 计算下界 `value - tolerance`。 / Compute the lower bound `value - tolerance`.
pub fn lower_bound<T, R>(owner: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    let value = value(owner, runtime)?;
    let tolerance = tolerance(owner, runtime)?;
    runtime.subtract(&value, &tolerance)
}

/// 计算上界 `value + tolerance`。 / Compute the upper bound `value + tolerance`.
pub fn upper_bound<T, R>(owner: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    let value = value(owner, runtime)?;
    let tolerance = tolerance(owner, runtime)?;
    runtime.add(&value, &tolerance)
}

/// 判断候选值是否落在闭容差区间内。 / Check whether a candidate is in the closed tolerance interval.
pub fn contains<T, R>(owner: &T, candidate: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    let value = value(owner, runtime)?;
    let difference = runtime.subtract(candidate, &value)?;
    let absolute = runtime.absolute(&difference)?;
    let tolerance = tolerance(owner, runtime)?;
    runtime.less_equal(&absolute, &tolerance)
}

/// 判断两个闭容差区间是否重叠，并保留 Python `and` 短路。 / Check overlap while preserving Python `and` short-circuiting.
pub fn overlaps<T, R>(left: &T, right: &T, runtime: &mut R) -> Result<T, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    let left_lower = runtime.lower_bound(left)?;
    let right_upper = runtime.upper_bound(right)?;
    let first = runtime.less_equal(&left_lower, &right_upper)?;
    if !runtime.truthy(&first)? {
        return Ok(first);
    }

    let right_lower = runtime.lower_bound(right)?;
    let left_upper = runtime.upper_bound(left)?;
    runtime.less_equal(&right_lower, &left_upper)
}

fn equality<T, R>(
    owner: &T,
    other: &T,
    class: &T,
    runtime: &mut R,
) -> Result<HostTolerancedEquality<T>, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    if !runtime.is_instance(other, class)? {
        return Ok(HostTolerancedEquality::NotComparable);
    }

    let left_value = value(owner, runtime)?;
    let right_value = value(other, runtime)?;
    let value_equal = runtime.equal(&left_value, &right_value)?;
    if !runtime.truthy(&value_equal)? {
        return Ok(HostTolerancedEquality::Comparable(value_equal));
    }

    let left_tolerance = tolerance(owner, runtime)?;
    let right_tolerance = tolerance(other, runtime)?;
    Ok(HostTolerancedEquality::Comparable(
        runtime.equal(&left_tolerance, &right_tolerance)?,
    ))
}

/// 精确比较两个容差值。 / Compare two toleranced values exactly.
pub fn exact_equality<T, R>(
    owner: &T,
    other: &T,
    class: &T,
    runtime: &mut R,
) -> Result<HostTolerancedEquality<T>, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    equality(owner, other, class, runtime)
}

/// 精确比较并取反。 / Compare exactly and negate through the host truth protocol.
pub fn not_equal<T, R>(
    owner: &T,
    other: &T,
    class: &T,
    runtime: &mut R,
) -> Result<HostTolerancedInequality, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    if !runtime.is_instance(other, class)? {
        return Ok(HostTolerancedInequality::NotComparable);
    }
    let value = runtime.call_equal(owner, other)?;
    Ok(HostTolerancedInequality::Comparable(
        !runtime.truthy(&value)?,
    ))
}

/// 按绝对值传播容差执行加法。 / Add values and propagate tolerance magnitudes.
pub fn add<T, R>(owner: &T, other: &T, runtime: &mut R) -> Result<HostTolerancedValues<T>, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    let left_value = value(owner, runtime)?;
    let right_value = value(other, runtime)?;
    let result_value = runtime.add(&left_value, &right_value)?;
    let left_tolerance = tolerance(owner, runtime)?;
    let right_tolerance = tolerance(other, runtime)?;
    let result_tolerance = runtime.add(&left_tolerance, &right_tolerance)?;
    Ok(HostTolerancedValues {
        value: result_value,
        tolerance: result_tolerance,
    })
}

/// 执行标量乘法并按 `abs(scalar)` 传播容差。 / Multiply by a scalar and propagate `abs(scalar)` tolerance.
pub fn scalar_multiply<T, R>(
    owner: &T,
    scalar: &T,
    runtime: &mut R,
) -> Result<HostTolerancedValues<T>, R::Error>
where
    R: HostTolerancedRuntime<T>,
{
    let raw_value = value(owner, runtime)?;
    let result_value = runtime.multiply(&raw_value, scalar)?;
    let raw_tolerance = tolerance(owner, runtime)?;
    let absolute_scalar = runtime.absolute(scalar)?;
    let result_tolerance = runtime.multiply(&raw_tolerance, &absolute_scalar)?;
    Ok(HostTolerancedValues {
        value: result_value,
        tolerance: result_tolerance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Runtime {
        events: Vec<String>,
        fields: [i32; 4],
    }

    impl HostTolerancedRuntime<i32> for Runtime {
        type Error = &'static str;

        fn field(&mut self, owner: &i32, name: &str) -> Result<i32, Self::Error> {
            self.events.push(format!("field:{owner}:{name}"));
            let index = usize::try_from(*owner).map_err(|_| "invalid owner")?;
            match name {
                "value" => Ok(self.fields[index]),
                "tolerance" => Ok(self.fields[index + 1]),
                _ => Err("invalid field"),
            }
        }

        fn is_instance(&mut self, value: &i32, _class: &i32) -> Result<bool, Self::Error> {
            self.events.push(format!("isinstance:{value}"));
            Ok(*value == 0 || *value == 2)
        }

        fn less_than(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            self.events.push("lt".to_string());
            Ok(i32::from(*left < *right))
        }

        fn less_equal(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            self.events.push("le".to_string());
            Ok(i32::from(*left <= *right))
        }

        fn equal(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            self.events.push("eq".to_string());
            Ok(i32::from(*left == *right))
        }

        fn truthy(&mut self, value: &i32) -> Result<bool, Self::Error> {
            self.events.push(format!("bool:{value}"));
            Ok(*value != 0)
        }

        fn add(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            self.events.push("add".to_string());
            Ok(left + right)
        }

        fn subtract(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            self.events.push("sub".to_string());
            Ok(left - right)
        }

        fn multiply(&mut self, left: &i32, right: &i32) -> Result<i32, Self::Error> {
            self.events.push("mul".to_string());
            Ok(left * right)
        }

        fn absolute(&mut self, value: &i32) -> Result<i32, Self::Error> {
            self.events.push("abs".to_string());
            Ok(value.abs())
        }

        fn lower_bound(&mut self, owner: &i32) -> Result<i32, Self::Error> {
            self.events.push(format!("lower_bound:{owner}"));
            let index = usize::try_from(*owner).map_err(|_| "invalid owner")?;
            Ok(self.fields[index] - self.fields[index + 1])
        }

        fn upper_bound(&mut self, owner: &i32) -> Result<i32, Self::Error> {
            self.events.push(format!("upper_bound:{owner}"));
            let index = usize::try_from(*owner).map_err(|_| "invalid owner")?;
            Ok(self.fields[index] + self.fields[index + 1])
        }

        fn call_equal(&mut self, owner: &i32, other: &i32) -> Result<i32, Self::Error> {
            self.events.push(format!("call_equal:{owner}:{other}"));
            let left = usize::try_from(*owner).map_err(|_| "invalid owner")?;
            let right = usize::try_from(*other).map_err(|_| "invalid other")?;
            Ok(i32::from(
                self.fields[left] == self.fields[right]
                    && self.fields[left + 1] == self.fields[right + 1],
            ))
        }

        fn zero(&mut self) -> Result<i32, Self::Error> {
            self.events.push("zero".to_string());
            Ok(0)
        }

        fn normalized_zero(&mut self) -> Result<i32, Self::Error> {
            self.events.push("normalized_zero".to_string());
            Ok(0)
        }
    }

    #[test]
    fn negative_tolerance_is_clamped_with_host_truth() {
        let mut runtime = Runtime::default();
        assert_eq!(normalize_tolerance(&-3, &mut runtime), Ok(Some(0)));
        assert_eq!(runtime.events, ["zero", "lt", "bool:1", "normalized_zero"]);
    }

    #[test]
    fn overlap_stops_before_the_second_comparison() {
        let mut runtime = Runtime {
            fields: [20, 1, 2, 1],
            ..Runtime::default()
        };
        assert_eq!(overlaps(&0, &2, &mut runtime), Ok(0));
        assert_eq!(
            runtime.events,
            ["lower_bound:0", "upper_bound:2", "le", "bool:0"]
        );
    }

    #[test]
    fn equality_short_circuits_before_tolerance_fields() {
        let mut runtime = Runtime {
            fields: [1, 9, 2, 10],
            ..Runtime::default()
        };
        let result = exact_equality(&0, &2, &0, &mut runtime).unwrap();
        assert_eq!(result, HostTolerancedEquality::Comparable(0));
        assert_eq!(
            runtime.events,
            [
                "isinstance:2",
                "field:0:value",
                "field:2:value",
                "eq",
                "bool:0",
            ]
        );
    }

    #[test]
    fn scalar_multiplication_uses_absolute_scalar() {
        let mut runtime = Runtime {
            fields: [10, 2, 0, 0],
            ..Runtime::default()
        };
        let result = scalar_multiply(&0, &-3, &mut runtime).unwrap();
        assert_eq!(
            result,
            HostTolerancedValues {
                value: -30,
                tolerance: 6,
            }
        );
        assert_eq!(
            runtime.events,
            ["field:0:value", "mul", "field:0:tolerance", "abs", "mul",]
        );
    }
}
