//! Python 兼容的 einsum 计算 lane 规划。
//! Python-compatible einsum compute-lane planning.

/// NumPy dtype 类别的中性描述。
/// Host-neutral description of a NumPy dtype category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EinsumDtypeClass {
    /// Boolean storage.
    Bool,
    /// Unsigned integer storage.
    Unsigned,
    /// Signed integer storage.
    Signed,
    /// Floating-point storage.
    Float,
    /// Complex floating-point storage.
    Complex,
    /// Storage outside the standard einsum numeric lanes.
    Unsupported,
}

/// 选择计算 lane 所需的 dtype 描述。
/// Dtype description required to select a compute lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EinsumDtype {
    /// NumPy dtype category.
    pub class: EinsumDtypeClass,
    /// Storage width in bytes.
    pub itemsize: usize,
}

impl EinsumDtype {
    /// Create a dtype description.
    /// 创建 dtype 描述。
    pub const fn new(class: EinsumDtypeClass, itemsize: usize) -> Self {
        Self { class, itemsize }
    }
}

/// einsum 标准数值计算 lane。
/// Standard numeric compute lane for einsum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EinsumComputeLane {
    /// Unsigned lane used by bool and unsigned integer inputs.
    UInt64,
    /// Signed integer lane.
    Int64,
    /// Half-precision sum-of-products lane with NumPy-compatible staging.
    Float16,
    /// Single-precision floating-point lane.
    Float32,
    /// Double-precision floating-point lane.
    Float64,
    /// Single-precision complex lane.
    Complex64,
    /// Double-precision complex lane.
    Complex128,
}

impl EinsumComputeLane {
    /// Stable lane name used by Python dispatch.
    /// Python 分派使用的稳定 lane 名称。
    pub const fn name(self) -> &'static str {
        match self {
            Self::UInt64 => "uint64",
            Self::Int64 => "int64",
            Self::Float16 => "float16",
            Self::Float32 => "float32",
            Self::Float64 => "float64",
            Self::Complex64 => "complex64",
            Self::Complex128 => "complex128",
        }
    }

    /// NumPy compute dtype name used during storage normalization.
    /// 存储规范化使用的 NumPy 计算 dtype 名称。
    pub const fn compute_dtype_name(self) -> &'static str {
        self.name()
    }
}

/// Select the existing Python-compatible compute lane for a promoted dtype.
/// 为提升后的 dtype 选择既有 Python 兼容计算 lane。
///
/// Signed and unsigned widths deliberately collapse to their 64-bit compute
/// lanes. Boolean inputs use the unsigned lane, and only the standard
/// float16/float32/float64 and complex64/complex128 families are supported.
/// 有符号和无符号宽度刻意收敛到 64 位计算 lane；布尔使用无符号 lane，
/// 浮点只支持标准 float16/float32/float64，复数只支持 complex64/complex128。
pub fn compute_lane(dtype: EinsumDtype) -> Option<EinsumComputeLane> {
    match (dtype.class, dtype.itemsize) {
        (EinsumDtypeClass::Bool | EinsumDtypeClass::Unsigned, _) => Some(EinsumComputeLane::UInt64),
        (EinsumDtypeClass::Signed, _) => Some(EinsumComputeLane::Int64),
        (EinsumDtypeClass::Float, 2 | 4) => Some(EinsumComputeLane::Float32),
        (EinsumDtypeClass::Float, 8) => Some(EinsumComputeLane::Float64),
        (EinsumDtypeClass::Complex, 8) => Some(EinsumComputeLane::Complex64),
        (EinsumDtypeClass::Complex, 16) => Some(EinsumComputeLane::Complex128),
        (EinsumDtypeClass::Unsupported, _)
        | (EinsumDtypeClass::Float | EinsumDtypeClass::Complex, _) => None,
    }
}

/// Select the sum-of-products lane used by NumPy `einsum`.
/// 选择 NumPy `einsum` 使用的求和积 lane。
///
/// NumPy `einsum` performs float16 products and inner-loop accumulation in
/// `f32`, then writes through a float16 output at the kernel or iterator step
/// defined by the selected sum-of-products routine. Other dtype classes retain
/// the general lane.
/// NumPy `einsum` 以 `f32` 计算 float16 乘积和内层累加，再按所选求和积内核
/// 或迭代器步骤写回 float16；其他 dtype 类别沿用通用 lane。
pub fn compute_sumprod_lane(dtype: EinsumDtype) -> Option<EinsumComputeLane> {
    if dtype == EinsumDtype::new(EinsumDtypeClass::Float, 2) {
        Some(EinsumComputeLane::Float16)
    } else {
        compute_lane(dtype)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EinsumComputeLane, EinsumDtype, EinsumDtypeClass, compute_lane, compute_sumprod_lane,
    };

    fn dtype(class: EinsumDtypeClass, itemsize: usize) -> EinsumDtype {
        EinsumDtype::new(class, itemsize)
    }

    #[test]
    fn boolean_and_unsigned_inputs_share_the_uint64_lane() {
        for itemsize in [1, 2, 4, 8] {
            assert_eq!(
                compute_lane(dtype(EinsumDtypeClass::Unsigned, itemsize)),
                Some(EinsumComputeLane::UInt64)
            );
        }
        assert_eq!(
            compute_lane(dtype(EinsumDtypeClass::Bool, 1)),
            Some(EinsumComputeLane::UInt64)
        );
    }

    #[test]
    fn signed_integer_widths_share_the_int64_lane() {
        for itemsize in [1, 2, 4, 8] {
            assert_eq!(
                compute_lane(dtype(EinsumDtypeClass::Signed, itemsize)),
                Some(EinsumComputeLane::Int64)
            );
        }
    }

    #[test]
    fn standard_float_and_complex_widths_keep_their_precision() {
        assert_eq!(
            compute_lane(dtype(EinsumDtypeClass::Float, 2)),
            Some(EinsumComputeLane::Float32)
        );
        assert_eq!(
            compute_lane(dtype(EinsumDtypeClass::Float, 4)),
            Some(EinsumComputeLane::Float32)
        );
        assert_eq!(
            compute_lane(dtype(EinsumDtypeClass::Float, 8)),
            Some(EinsumComputeLane::Float64)
        );
        assert_eq!(
            compute_lane(dtype(EinsumDtypeClass::Complex, 8)),
            Some(EinsumComputeLane::Complex64)
        );
        assert_eq!(
            compute_lane(dtype(EinsumDtypeClass::Complex, 16)),
            Some(EinsumComputeLane::Complex128)
        );
    }

    #[test]
    fn float16_sum_of_products_uses_the_rounding_lane() {
        assert_eq!(
            compute_sumprod_lane(dtype(EinsumDtypeClass::Float, 2)),
            Some(EinsumComputeLane::Float16)
        );
        assert_eq!(
            compute_sumprod_lane(dtype(EinsumDtypeClass::Float, 4)),
            Some(EinsumComputeLane::Float32)
        );
    }

    #[test]
    fn extended_and_unknown_numeric_widths_are_outside_the_standard_lane() {
        assert_eq!(compute_lane(dtype(EinsumDtypeClass::Float, 16)), None);
        assert_eq!(compute_lane(dtype(EinsumDtypeClass::Complex, 32)), None);
        assert_eq!(compute_lane(dtype(EinsumDtypeClass::Unsupported, 8)), None);
    }
}
