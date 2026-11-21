//! 任务编译资源汇总与 Python 数值协议 / Task-compilation resource totals and Python numeric protocols.

use super::lookup::LookupBackend;
pub(crate) use ospf_rust_framework::python_sum::PythonSum as SumState;
use ospf_rust_framework::python_sum::PythonSumBackend;

/// 待汇总的资源字段 / Resource field to total.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AmountField {
    /// 资源负载 / Resource load.
    Load,
    /// 资源容量 / Resource capacity.
    Capacity,
}

/// 调用边界提供对象访问及非内建数值协议。 /
/// The calling boundary supplies object access and non-builtin numeric protocols.
pub trait ResourceSumBackend: LookupBackend {
    /// 读取资源键，严格模式不提供缺省值。 / Read the resource key; strict mode has no default.
    fn resource(&self, item: &Self::Item, strict: bool) -> Result<Self::Value, Self::Error>;
    /// 读取负载或容量，严格模式不提供缺省值。 / Read load or capacity; strict mode has no default.
    fn amount(
        &self,
        item: &Self::Item,
        field: AmountField,
        strict: bool,
    ) -> Result<Self::Value, Self::Error>;
    /// 精确内建整数且适合平台 C long 时返回其值。 / Return an exact builtin integer fitting C long.
    fn exact_integer(&self, value: &Self::Value) -> Result<Option<isize>, Self::Error>;
    /// 任意整数实例适合平台 C long 时返回其值。 / Return an integer instance fitting C long.
    fn integer_for_float(&self, value: &Self::Value) -> Result<Option<isize>, Self::Error>;
    /// 宿主是否使用 3.14 起的混合数值求和。 / Whether the host uses 3.14 mixed-numeric summation.
    fn modern_sum(&self) -> bool;
    /// 将整数实例转换为浮点数，溢出时返回宿主错误。 / Convert integer instances to float with host overflow errors.
    fn integer_as_float(&self, value: &Self::Value) -> Result<Option<f64>, Self::Error>;
    /// 精确内建浮点数 / Exact builtin float.
    fn exact_float(&self, value: &Self::Value) -> Result<Option<f64>, Self::Error>;
    /// 浮点数实例用于复数求和。 / Float instances for complex summation.
    fn float_for_complex(&self, value: &Self::Value) -> Result<Option<f64>, Self::Error>;
    /// 精确内建复数 / Exact builtin complex number.
    fn exact_complex(&self, value: &Self::Value) -> Result<Option<(f64, f64)>, Self::Error>;
    /// 包装整数 / Wrap an integer.
    fn integer(&self, value: isize) -> Result<Self::Value, Self::Error>;
    /// 包装浮点数 / Wrap a float.
    fn float(&self, value: f64) -> Result<Self::Value, Self::Error>;
    /// 包装复数 / Wrap a complex number.
    fn complex(&self, real: f64, imag: f64) -> Result<Self::Value, Self::Error>;
    /// 调用方加法协议 / Caller addition protocol.
    fn add(&self, left: &Self::Value, right: &Self::Value) -> Result<Self::Value, Self::Error>;
}

/// 将资源汇总数值协议适配到通用 Python 求和器。 / Adapt resource numeric protocols to the shared Python summation state.
pub struct ResourceSumAdapter<'a, B: ResourceSumBackend>(pub &'a B);

impl<B: ResourceSumBackend> PythonSumBackend<B::Value, B::Error> for ResourceSumAdapter<'_, B> {
    fn exact_integer(&self, value: &B::Value) -> Result<Option<isize>, B::Error> {
        self.0.exact_integer(value)
    }
    fn integer_for_float(&self, value: &B::Value) -> Result<Option<isize>, B::Error> {
        self.0.integer_for_float(value)
    }
    fn integer_as_float(&self, value: &B::Value) -> Result<Option<f64>, B::Error> {
        self.0.integer_as_float(value)
    }
    fn exact_float(&self, value: &B::Value) -> Result<Option<f64>, B::Error> {
        self.0.exact_float(value)
    }
    fn float_for_complex(&self, value: &B::Value) -> Result<Option<f64>, B::Error> {
        self.0.float_for_complex(value)
    }
    fn exact_complex(&self, value: &B::Value) -> Result<Option<(f64, f64)>, B::Error> {
        self.0.exact_complex(value)
    }
    fn integer(&self, value: isize) -> Result<B::Value, B::Error> {
        self.0.integer(value)
    }
    fn float(&self, value: f64) -> Result<B::Value, B::Error> {
        self.0.float(value)
    }
    fn complex(&self, real: f64, imag: f64) -> Result<B::Value, B::Error> {
        self.0.complex(real, imag)
    }
    fn add(&self, left: &B::Value, right: &B::Value) -> Result<B::Value, B::Error> {
        self.0.add(left, right)
    }
}

/// 惰性筛选并按宿主版本的数值协议汇总资源记录。 /
/// Lazily filter and total resource records with the host version's numeric semantics.
pub fn sum_resource<B: ResourceSumBackend>(
    backend: &B,
    items: &B::Sequence,
    resource: &B::Value,
    field: AmountField,
    strict: bool,
) -> Result<B::Value, B::Error> {
    let mut state = SumState::new();
    let modern = backend.modern_sum();
    let mut previous = None;
    for item in backend.items(items)? {
        let item = previous.insert(item.map_err(|error| backend.generator_body_error(error))?);
        let matched = (|| {
            let actual = backend.resource(item, strict)?;
            let comparison = backend.equal(&actual, resource)?;
            drop(actual);
            backend.truth(&comparison)
        })()
        .map_err(|error| backend.generator_body_error(error))?;
        if matched {
            let amount = backend
                .amount(item, field, strict)
                .map_err(|error| backend.generator_body_error(error))?;
            state = state.add(&ResourceSumAdapter(backend), &amount, modern)?;
        }
    }
    state.finish(&ResourceSumAdapter(backend))
}

/// 剩余容量使用的调用边界 / Calling boundary for remaining capacity.
pub trait RemainingBackend: ResourceSumBackend {
    /// 原上下文 / Original context.
    type Context;

    /// 保留原调用方的零值对象 / Preserve the caller's zero object.
    fn zero(&self) -> Result<Self::Value, Self::Error>;
    /// 在读取精确容量之后读取负载。 / Read loads after the exact capacity.
    fn loads(&self, context: &Self::Context) -> Result<Self::Sequence, Self::Error>;
    /// 调用上下文公开总容量方法。 / Call the context's public capacity total.
    fn total_capacity(
        &self,
        context: &Self::Context,
        resource: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 调用上下文公开总负载方法。 / Call the context's public load total.
    fn total_load(
        &self,
        context: &Self::Context,
        resource: &Self::Value,
    ) -> Result<Self::Value, Self::Error>;
    /// 调用方减法协议 / Caller subtraction protocol.
    fn subtract(&self, left: &Self::Value, right: &Self::Value)
    -> Result<Self::Value, Self::Error>;
    /// 调用方大于比较 / Caller greater-than comparison.
    fn greater(
        &self,
        left: &Self::Value,
        right: &Self::Value,
    ) -> Result<Self::Comparison, Self::Error>;
    /// 调用方浮点转换 / Caller float conversion.
    fn to_float(&self, value: &Self::Value) -> Result<Self::Value, Self::Error>;
}

/// 按原求值顺序计算剩余容量。 / Compute remaining capacity in the original evaluation order.
pub fn remaining<B: RemainingBackend>(
    backend: &B,
    context: &B::Context,
    exact_capacity: Option<&B::Item>,
    resource: &B::Value,
) -> Result<B::Value, B::Error> {
    if let Some(capacity) = exact_capacity {
        let capacity = backend.amount(capacity, AmountField::Capacity, true)?;
        let loads = backend.loads(context)?;
        let load = sum_resource(backend, &loads, resource, AmountField::Load, true)?;
        let difference = backend.subtract(&capacity, &load)?;
        let zero = backend.zero()?;
        let comparison = backend.greater(&difference, &zero)?;
        return if backend.truth(&comparison)? {
            backend.to_float(&difference)
        } else {
            backend.to_float(&zero)
        };
    }

    let capacity = backend.total_capacity(context, resource)?;
    let load = backend.total_load(context, resource)?;
    let zero = backend.zero()?;
    let capacity_is_zero = backend.equal(&capacity, &zero)?;
    if backend.truth(&capacity_is_zero)? {
        let load_is_zero = backend.equal(&load, &zero)?;
        if backend.truth(&load_is_zero)? {
            return Ok(zero);
        }
    }
    let difference = backend.subtract(&capacity, &load)?;
    let comparison = backend.greater(&difference, &zero)?;
    if backend.truth(&comparison)? {
        Ok(difference)
    } else {
        Ok(zero)
    }
}
