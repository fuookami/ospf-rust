//! 常见爱因斯坦运算实现
//! Common Einstein operations implementation
//!
//! 提供矩阵乘法、点积、迹等常见运算的便捷函数。
//! Provides convenience functions for common operations like matrix multiplication, dot product, and trace.

use super::dynamic::einsum_pair;
use super::einsum_trait::EinsumError;
use super::indices::{I, IL, IL2, IndexLabel, IndexList, J, K};
use super::tensor_expr::TensorExpr;
use crate::{
    AbstractShape, AccessOrder, DynShape, MultiArray, MultiArrayBuilder, fast_sum::pairwise_sum,
};
use num_traits::Zero;
use std::any::TypeId;
use std::ops::{Add, AddAssign, Mul};

/// 逐元素二元运算 / Element-wise binary operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElementwiseBinaryOp {
    /// 加法 / Addition.
    Add,
    /// 乘法 / Multiplication.
    Mul,
}

/// 逐元素操作数错误 / Element-wise operand error.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ElementwiseOperandError {
    /// 输入元素数不一致 / Operand element counts differ.
    LengthMismatch {
        /// 左操作数元素数 / Left operand element count.
        left: usize,
        /// 右操作数元素数 / Right operand element count.
        right: usize,
    },
    /// 输入形状不能按 NumPy 尾轴规则广播 / Operand shapes cannot broadcast by trailing axes.
    IncompatibleShapes {
        /// 左操作数形状 / Left operand shape.
        left: Vec<usize>,
        /// 右操作数形状 / Right operand shape.
        right: Vec<usize>,
    },
    /// 输出形状的元素数超出 usize / Output element count exceeds usize.
    ShapeOverflow,
}

/// 对数组执行逐元素二元运算 / Apply an element-wise binary operation to arrays.
///
/// 该函数负责业务核心的逐元素遍历与运算；宿主边界负责广播、dtype 和异常协议。
/// This function owns element-wise traversal and arithmetic; the host boundary owns
/// broadcasting, dtype and exception protocols.
pub fn elementwise_binary<T, S1, S2>(
    left: &MultiArray<T, S1>,
    right: &MultiArray<T, S2>,
    operation: ElementwiseBinaryOp,
) -> Result<MultiArray<T, DynShape>, ElementwiseOperandError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Add<Output = T> + Mul<Output = T>,
{
    if left.len() != right.len() {
        return Err(ElementwiseOperandError::LengthMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    let shape = DynShape::new(
        (0..left.shape.dimension())
            .map(|axis| {
                left.shape
                    .len_of_dimension(axis)
                    .expect("Readable shape must expose every dimension / 可读形状必须暴露全部维度")
            })
            .collect(),
    );
    let values = (0..left.len())
        .map(|index| match operation {
            ElementwiseBinaryOp::Add => left[index].clone() + right[index].clone(),
            ElementwiseBinaryOp::Mul => left[index].clone() * right[index].clone(),
        })
        .collect();
    Ok(MultiArrayBuilder::from_list(shape, values))
}

/// 按 NumPy 尾轴规则广播并执行逐元素二元运算。
/// Broadcast by NumPy trailing-axis rules and apply an element-wise binary operation.
pub fn elementwise_broadcast_binary<T, S1, S2>(
    left: &MultiArray<T, S1>,
    right: &MultiArray<T, S2>,
    operation: ElementwiseBinaryOp,
) -> Result<MultiArray<T, DynShape>, ElementwiseOperandError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Add<Output = T> + Mul<Output = T>,
{
    let left_dims = (0..left.shape.dimension())
        .map(|axis| {
            left.shape
                .len_of_dimension(axis)
                .expect("Readable shape must expose every dimension / 可读形状必须暴露全部维度")
        })
        .collect::<Vec<_>>();
    let right_dims = (0..right.shape.dimension())
        .map(|axis| {
            right
                .shape
                .len_of_dimension(axis)
                .expect("Readable shape must expose every dimension / 可读形状必须暴露全部维度")
        })
        .collect::<Vec<_>>();
    let rank = left_dims.len().max(right_dims.len());
    let mut output_dims = Vec::with_capacity(rank);
    for axis in 0..rank {
        let left_axis = left_dims.len().checked_sub(rank - axis);
        let right_axis = right_dims.len().checked_sub(rank - axis);
        let left_dim = left_axis.map_or(1, |axis| left_dims[axis]);
        let right_dim = right_axis.map_or(1, |axis| right_dims[axis]);
        let output_dim = if left_dim == right_dim {
            left_dim
        } else if left_dim == 1 {
            right_dim
        } else if right_dim == 1 {
            left_dim
        } else {
            return Err(ElementwiseOperandError::IncompatibleShapes {
                left: left_dims,
                right: right_dims,
            });
        };
        output_dims.push(output_dim);
    }
    let output_size = output_dims
        .iter()
        .try_fold(1usize, |size, dimension| size.checked_mul(*dimension))
        .ok_or(ElementwiseOperandError::ShapeOverflow)?;
    let mut output_coordinates = vec![0usize; rank];
    let mut left_coordinates = left.shape.zero();
    let mut right_coordinates = right.shape.zero();
    let mut values = Vec::with_capacity(output_size);

    for output_index in 0..output_size {
        let mut remainder = output_index;
        for axis in (0..rank).rev() {
            output_coordinates[axis] = remainder % output_dims[axis];
            remainder /= output_dims[axis];
        }

        let left_offset = rank - left_dims.len();
        for (axis, dimension) in left_dims.iter().copied().enumerate() {
            left_coordinates[axis] = if dimension == 1 {
                0
            } else {
                output_coordinates[left_offset + axis]
            };
        }
        let right_offset = rank - right_dims.len();
        for (axis, dimension) in right_dims.iter().copied().enumerate() {
            right_coordinates[axis] = if dimension == 1 {
                0
            } else {
                output_coordinates[right_offset + axis]
            };
        }
        let left_index = left.shape.index_of(&left_coordinates).expect(
            "Broadcast coordinate must be valid for the left shape / 广播坐标必须对左形状有效",
        );
        let right_index = right.shape.index_of(&right_coordinates).expect(
            "Broadcast coordinate must be valid for the right shape / 广播坐标必须对右形状有效",
        );
        values.push(match operation {
            ElementwiseBinaryOp::Add => left[left_index].clone() + right[right_index].clone(),
            ElementwiseBinaryOp::Mul => left[left_index].clone() * right[right_index].clone(),
        });
    }

    Ok(MultiArrayBuilder::from_list(
        DynShape::new(output_dims),
        values,
    ))
}

fn dimensions<S: AbstractShape>(shape: &S) -> Result<Vec<usize>, EinsumError> {
    (0..shape.dimension())
        .map(|axis| {
            shape
                .len_of_dimension(axis)
                .map_err(|_| EinsumError::DimensionMismatch {
                    expected: shape.dimension(),
                    actual: axis,
                    message: "Unable to read an array dimension".to_string(),
                })
        })
        .collect()
}

fn value_at<'a, T, S>(
    array: &'a MultiArray<T, S>,
    coordinates: &[usize],
) -> Result<&'a T, EinsumError>
where
    S: AbstractShape,
{
    if coordinates.len() != array.shape.dimension() {
        return Err(EinsumError::DimensionMismatch {
            expected: array.shape.dimension(),
            actual: coordinates.len(),
            message: "Coordinate rank does not match array rank".to_string(),
        });
    }
    let mut vector = array.shape.zero();
    for (axis, coordinate) in coordinates.iter().copied().enumerate() {
        vector[axis] = coordinate;
    }
    let index = array
        .shape
        .index_of(&vector)
        .map_err(|_| EinsumError::UnsupportedOperation {
            message: "Array coordinate is outside its logical shape".to_string(),
        })?;
    Ok(&array[index])
}

fn broadcast_dimension(left: usize, right: usize, axis: usize) -> Result<usize, EinsumError> {
    if left == right {
        Ok(left)
    } else if left == 1 {
        Ok(right)
    } else if right == 1 {
        Ok(left)
    } else {
        Err(EinsumError::IncompatibleShapes {
            shape1: vec![left],
            shape2: vec![right],
            message: format!("Matrix batch dimensions do not broadcast at axis {axis}"),
        })
    }
}

fn bit_cast<T, U>(value: T) -> U {
    assert_eq!(
        std::mem::size_of::<T>(),
        std::mem::size_of::<U>(),
        "bit cast requires equally sized types / 位转换要求类型大小一致"
    );
    // Safety: `TypeId` selects each caller, and the assertion above checks the layout width.
    // 安全性：调用方由 `TypeId` 选择，且上方断言校验了布局宽度。
    unsafe { std::mem::transmute_copy(&value) }
}

fn numpy_dot_sum<T, F, G>(length: usize, mut left: F, mut right: G) -> Result<T, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + 'static,
    F: FnMut(usize) -> Result<T, EinsumError>,
    G: FnMut(usize) -> Result<T, EinsumError>,
{
    if TypeId::of::<T>() == TypeId::of::<f32>() {
        const LANES: usize = 32;
        const VECTORS: usize = 4;
        const WIDTH: usize = 8;

        let complete = length - length % LANES;
        let mut accumulators = [[0.0_f32; WIDTH]; VECTORS];
        for base in (0..complete).step_by(LANES) {
            for vector in 0..VECTORS {
                for lane in 0..WIDTH {
                    let index = base + vector * WIDTH + lane;
                    let lhs: f32 = bit_cast(left(index)?);
                    let rhs: f32 = bit_cast(right(index)?);
                    accumulators[vector][lane] = lhs.mul_add(rhs, accumulators[vector][lane]);
                }
            }
        }

        let mut sum = 0.0_f64;
        if complete != 0 {
            let mut vectors = [[0.0_f32; WIDTH / 2]; VECTORS];
            for vector in 0..VECTORS {
                for lane in 0..WIDTH / 2 {
                    vectors[vector][lane] =
                        accumulators[vector][lane] + accumulators[vector][lane + WIDTH / 2];
                }
            }
            for lane in 0..WIDTH / 2 {
                vectors[0][lane] += vectors[1][lane];
                vectors[2][lane] += vectors[3][lane];
                vectors[0][lane] += vectors[2][lane];
            }
            let pair0 = vectors[0][0] + vectors[0][1];
            let pair1 = vectors[0][2] + vectors[0][3];
            sum += f64::from(pair0 + pair1);
        }
        for index in complete..length {
            let lhs: f32 = bit_cast(left(index)?);
            let rhs: f32 = bit_cast(right(index)?);
            sum += f64::from(lhs * rhs);
        }
        return Ok(bit_cast(sum as f32));
    }

    if TypeId::of::<T>() == TypeId::of::<f64>() {
        const LANES: usize = 16;
        const VECTORS: usize = 4;
        const WIDTH: usize = 4;

        let complete = length - length % LANES;
        let mut accumulators = [[0.0_f64; WIDTH]; VECTORS];
        for base in (0..complete).step_by(LANES) {
            for vector in 0..VECTORS {
                for lane in 0..WIDTH {
                    let index = base + vector * WIDTH + lane;
                    let lhs: f64 = bit_cast(left(index)?);
                    let rhs: f64 = bit_cast(right(index)?);
                    accumulators[vector][lane] = lhs.mul_add(rhs, accumulators[vector][lane]);
                }
            }
        }

        let mut sum = 0.0_f64;
        if complete != 0 {
            let mut vectors = [[0.0_f64; WIDTH / 2]; VECTORS];
            for vector in 0..VECTORS {
                for lane in 0..WIDTH / 2 {
                    vectors[vector][lane] =
                        accumulators[vector][lane] + accumulators[vector][lane + WIDTH / 2];
                }
            }
            for lane in 0..WIDTH / 2 {
                vectors[0][lane] += vectors[1][lane];
                vectors[2][lane] += vectors[3][lane];
                vectors[0][lane] += vectors[2][lane];
            }
            sum = vectors[0][0] + vectors[0][1];
        }
        for index in complete..length {
            let lhs: f64 = bit_cast(left(index)?);
            let rhs: f64 = bit_cast(right(index)?);
            sum += lhs * rhs;
        }
        return Ok(bit_cast(sum));
    }

    let mut sum = T::zero();
    for index in 0..length {
        sum = sum + left(index)? * right(index)?;
    }
    Ok(sum)
}

fn numpy_gemm_sum<T, F, G>(length: usize, mut left: F, mut right: G) -> Result<T, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + 'static,
    F: FnMut(usize) -> Result<T, EinsumError>,
    G: FnMut(usize) -> Result<T, EinsumError>,
{
    if TypeId::of::<T>() == TypeId::of::<f32>() {
        let mut sum = 0.0_f32;
        for index in 0..length {
            let lhs: f32 = bit_cast(left(index)?);
            let rhs: f32 = bit_cast(right(index)?);
            sum = lhs.mul_add(rhs, sum);
        }
        return Ok(bit_cast(sum));
    }
    if TypeId::of::<T>() == TypeId::of::<f64>() {
        let mut sum = 0.0_f64;
        for index in 0..length {
            let lhs: f64 = bit_cast(left(index)?);
            let rhs: f64 = bit_cast(right(index)?);
            sum = lhs.mul_add(rhs, sum);
        }
        return Ok(bit_cast(sum));
    }

    let mut sum = T::zero();
    for index in 0..length {
        sum = sum + left(index)? * right(index)?;
    }
    Ok(sum)
}

/// 矩阵乘积后端 / Matrix-product backend
///
/// 后端接收按行优先连续排列的 `rows × contraction`、`contraction × columns`
/// 和 `rows × columns` 缓冲。形状、广播、逻辑坐标与结果发布仍由上游矩阵乘法统一处理；
/// 后端只决定单批矩阵乘积的数值执行顺序。
/// A backend receives row-major contiguous `rows × contraction`,
/// `contraction × columns`, and `rows × columns` buffers. Shape validation, broadcasting,
/// logical-coordinate reads, and result publication remain centralized in the upstream matrix
/// multiplication; the backend only selects the numerical order for one matrix-product batch.
pub trait MatmulBackend<T> {
    /// 执行一个批次的矩阵乘积 / Execute one matrix-product batch
    fn matrix_product(
        &mut self,
        rows: usize,
        columns: usize,
        contraction: usize,
        left: &[T],
        right: &[T],
        output: &mut [T],
    ) -> Result<(), EinsumError>;

    /// 执行带步长的一维点积 / Execute a strided one-dimensional dot product
    ///
    /// NumPy 在任一操作数高于二维时逐输出调用其 dtype 的 `dot` 内核，而不是把前置轴
    /// 展平成 GEMM。该入口保留左右步长，使宿主后端可以复现其真实累加顺序。
    /// When either operand has more than two dimensions, NumPy calls its dtype dot kernel for
    /// every output instead of flattening leading axes into GEMM. This entry preserves both
    /// strides so a host backend can reproduce the actual accumulation order.
    fn vector_dot(
        &mut self,
        length: usize,
        left: &[T],
        left_offset: usize,
        left_stride: usize,
        right: &[T],
        right_offset: usize,
        right_stride: usize,
    ) -> Result<T, EinsumError>;
}

/// 可移植的默认矩阵乘积后端 / Portable default matrix-product backend
///
/// 该后端保留纯 Rust API 在无宿主数值运行时下的确定性行为。Python 绑定可提供与
/// NumPy 运行时相同的 BLAS 后端，而无需在边界层复制形状或广播算法。
/// This backend preserves the pure-Rust API's deterministic behavior without a host numerical
/// runtime. Python bindings can supply the BLAS backend used by their NumPy runtime without
/// duplicating shape or broadcasting logic in the boundary.
#[derive(Clone, Copy, Debug, Default)]
pub struct PortableMatmulBackend;

impl<T> MatmulBackend<T> for PortableMatmulBackend
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + 'static,
{
    fn matrix_product(
        &mut self,
        rows: usize,
        columns: usize,
        contraction: usize,
        left: &[T],
        right: &[T],
        output: &mut [T],
    ) -> Result<(), EinsumError> {
        let left_length =
            rows.checked_mul(contraction)
                .ok_or_else(|| EinsumError::UnsupportedOperation {
                    message: "Matrix-product left length overflows / 矩阵乘积左缓冲长度溢出"
                        .to_string(),
                })?;
        let right_length =
            contraction
                .checked_mul(columns)
                .ok_or_else(|| EinsumError::UnsupportedOperation {
                    message: "Matrix-product right length overflows / 矩阵乘积右缓冲长度溢出"
                        .to_string(),
                })?;
        let output_length =
            rows.checked_mul(columns)
                .ok_or_else(|| EinsumError::UnsupportedOperation {
                    message: "Matrix-product output length overflows / 矩阵乘积输出长度溢出"
                        .to_string(),
                })?;
        if left.len() != left_length || right.len() != right_length || output.len() != output_length
        {
            return Err(EinsumError::DimensionMismatch {
                expected: output_length,
                actual: output.len(),
                message:
                    "Matrix-product backend buffers do not match their logical shapes / 矩阵乘积后端缓冲与逻辑形状不一致"
                        .to_string(),
            });
        }

        let use_dot = rows == 1 && columns == 1;
        for row in 0..rows {
            for column in 0..columns {
                let product = if use_dot {
                    numpy_dot_sum(
                        contraction,
                        |index| Ok(left[row * contraction + index].clone()),
                        |index| Ok(right[index * columns + column].clone()),
                    )?
                } else {
                    numpy_gemm_sum(
                        contraction,
                        |index| Ok(left[row * contraction + index].clone()),
                        |index| Ok(right[index * columns + column].clone()),
                    )?
                };
                output[row * columns + column] = product;
            }
        }
        Ok(())
    }

    fn vector_dot(
        &mut self,
        length: usize,
        left: &[T],
        left_offset: usize,
        left_stride: usize,
        right: &[T],
        right_offset: usize,
        right_stride: usize,
    ) -> Result<T, EinsumError> {
        if length == 0 {
            return Ok(T::zero());
        }
        let left_last = left_offset
            .checked_add((length - 1).checked_mul(left_stride).ok_or_else(|| {
                EinsumError::UnsupportedOperation {
                    message: "Left dot index overflows / 左点积索引溢出".to_string(),
                }
            })?)
            .ok_or_else(|| EinsumError::UnsupportedOperation {
                message: "Left dot offset overflows / 左点积偏移溢出".to_string(),
            })?;
        let right_last = right_offset
            .checked_add((length - 1).checked_mul(right_stride).ok_or_else(|| {
                EinsumError::UnsupportedOperation {
                    message: "Right dot index overflows / 右点积索引溢出".to_string(),
                }
            })?)
            .ok_or_else(|| EinsumError::UnsupportedOperation {
                message: "Right dot offset overflows / 右点积偏移溢出".to_string(),
            })?;
        if left_last >= left.len() || right_last >= right.len() {
            return Err(EinsumError::DimensionMismatch {
                expected: length,
                actual: left.len().min(right.len()),
                message:
                    "Strided dot buffers do not contain every element / 步长点积缓冲未包含全部元素"
                        .to_string(),
            });
        }
        numpy_dot_sum(
            length,
            |index| Ok(left[left_offset + index * left_stride].clone()),
            |index| Ok(right[right_offset + index * right_stride].clone()),
        )
    }
}

fn float_matmul<T, S1, S2, B>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
    a_shape: &[usize],
    b_shape: &[usize],
    broadcast: &[usize],
    left_is_vector: bool,
    right_is_vector: bool,
    a_rows: usize,
    b_cols: usize,
    backend: &mut B,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
    B: MatmulBackend<T> + ?Sized,
{
    let a_dim = a_shape.len();
    let b_dim = b_shape.len();
    let a_batch = if left_is_vector {
        &a_shape[..0]
    } else {
        &a_shape[..a_dim - 2]
    };
    let b_batch = if right_is_vector {
        &b_shape[..0]
    } else {
        &b_shape[..b_dim - 2]
    };
    let a_batch_offset = broadcast.len() - a_batch.len();
    let b_batch_offset = broadcast.len() - b_batch.len();
    let contraction_length = a_shape[a_dim - 1];
    let b_contraction_axis = b_dim.saturating_sub(2);
    let mut result_shape = broadcast.to_vec();
    if !left_is_vector {
        result_shape.push(a_rows);
    }
    if !right_is_vector {
        result_shape.push(b_cols);
    }
    let result_size = result_shape.iter().try_fold(1usize, |size, &dimension| {
        size.checked_mul(dimension)
            .ok_or_else(|| EinsumError::UnsupportedOperation {
                message: "Matrix multiplication result shape overflows / 矩阵乘法结果形状溢出"
                    .to_string(),
            })
    })?;
    let mut result = MultiArray::<T, DynShape>::new_with(DynShape::new(result_shape), T::zero());
    if result.len() != result_size {
        return Err(EinsumError::UnsupportedOperation {
            message: "Matrix multiplication allocation does not match its logical shape / 矩阵乘法分配长度与逻辑形状不一致".to_string(),
        });
    }

    let batch_size = broadcast.iter().try_fold(1usize, |size, &dimension| {
        size.checked_mul(dimension)
            .ok_or_else(|| EinsumError::UnsupportedOperation {
                message: "Matrix multiplication batch size overflows / 矩阵乘法批大小溢出"
                    .to_string(),
            })
    })?;
    let matrix_size =
        a_rows
            .checked_mul(b_cols)
            .ok_or_else(|| EinsumError::UnsupportedOperation {
                message: "Matrix multiplication matrix size overflows / 矩阵乘法单批大小溢出"
                    .to_string(),
            })?;
    if batch_size.checked_mul(matrix_size) != Some(result_size) {
        return Err(EinsumError::UnsupportedOperation {
            message:
                "Matrix multiplication batch and matrix sizes do not match the result / 矩阵乘法批大小与结果不一致"
                    .to_string(),
        });
    }

    let mut left_values = vec![T::zero(); a_rows * contraction_length];
    let mut right_values = vec![T::zero(); contraction_length * b_cols];
    let mut output_values = vec![T::zero(); matrix_size];
    let mut batch_coordinates = vec![0usize; broadcast.len()];
    let mut a_coordinates = vec![0usize; a_dim];
    let mut b_coordinates = vec![0usize; b_dim];

    for batch_linear in 0..batch_size {
        let mut remainder = batch_linear;
        for axis in (0..broadcast.len()).rev() {
            batch_coordinates[axis] = remainder % broadcast[axis];
            remainder /= broadcast[axis];
        }
        for axis in 0..a_batch.len() {
            let source = a_batch_offset + axis;
            a_coordinates[axis] = if a_batch[axis] == 1 {
                0
            } else {
                batch_coordinates[source]
            };
        }
        for axis in 0..b_batch.len() {
            let source = b_batch_offset + axis;
            b_coordinates[axis] = if b_batch[axis] == 1 {
                0
            } else {
                batch_coordinates[source]
            };
        }

        for row in 0..a_rows {
            if !left_is_vector {
                a_coordinates[a_dim - 2] = row;
            }
            for contraction in 0..contraction_length {
                a_coordinates[a_dim - 1] = contraction;
                left_values[row * contraction_length + contraction] =
                    value_at(a, &a_coordinates)?.clone();
            }
        }
        for contraction in 0..contraction_length {
            b_coordinates[b_contraction_axis] = contraction;
            for column in 0..b_cols {
                if !right_is_vector {
                    b_coordinates[b_dim - 1] = column;
                }
                right_values[contraction * b_cols + column] = value_at(b, &b_coordinates)?.clone();
            }
        }

        backend.matrix_product(
            a_rows,
            b_cols,
            contraction_length,
            &left_values,
            &right_values,
            &mut output_values,
        )?;
        let output_start = batch_linear * matrix_size;
        for (offset, value) in output_values.iter().cloned().enumerate() {
            result[output_start + offset] = value;
        }
    }
    Ok(result)
}

fn float_dot<T, S1, S2, B>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
    a_shape: &[usize],
    b_shape: &[usize],
    backend: &mut B,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + 'static,
    B: MatmulBackend<T> + ?Sized,
{
    let a_dim = a_shape.len();
    let b_dim = b_shape.len();
    let contraction_axis = b_dim.saturating_sub(2);
    let contraction_length = a_shape[a_dim - 1];
    let mut result_shape = a_shape[..a_dim - 1].to_vec();
    result_shape.extend_from_slice(&b_shape[..contraction_axis]);
    if b_dim >= 2 {
        result_shape.push(b_shape[b_dim - 1]);
    }
    let result_size = result_shape.iter().try_fold(1usize, |size, &dimension| {
        size.checked_mul(dimension)
            .ok_or_else(|| EinsumError::UnsupportedOperation {
                message: "Dot result shape overflows / 点积结果形状溢出".to_string(),
            })
    })?;
    let mut result = MultiArray::<T, DynShape>::new_with(DynShape::new(result_shape), T::zero());
    if result.len() != result_size {
        return Err(EinsumError::UnsupportedOperation {
            message:
                "Dot allocation does not match its logical shape / 点积分配长度与逻辑形状不一致"
                    .to_string(),
        });
    }

    let a_prefix = &a_shape[..a_dim - 1];
    let b_prefix = &b_shape[..contraction_axis];
    let rows = a_prefix.iter().try_fold(1usize, |size, &dimension| {
        size.checked_mul(dimension)
            .ok_or_else(|| EinsumError::UnsupportedOperation {
                message: "Dot row count overflows / 点积行数溢出".to_string(),
            })
    })?;
    let b_prefix_columns = b_prefix.iter().try_fold(1usize, |size, &dimension| {
        size.checked_mul(dimension)
            .ok_or_else(|| EinsumError::UnsupportedOperation {
                message: "Dot column count overflows / 点积列数溢出".to_string(),
            })
    })?;
    let trailing_columns = if b_dim >= 2 { b_shape[b_dim - 1] } else { 1 };
    let columns = b_prefix_columns
        .checked_mul(trailing_columns)
        .ok_or_else(|| EinsumError::UnsupportedOperation {
            message: "Dot matrix dimensions overflow / 点积矩阵维度溢出".to_string(),
        })?;
    if rows.checked_mul(columns) != Some(result_size) {
        return Err(EinsumError::UnsupportedOperation {
            message: "Dot matrix dimensions do not match the result / 点积矩阵维度与结果不一致"
                .to_string(),
        });
    }

    let mut left_values = vec![T::zero(); rows * contraction_length];
    let mut right_values = vec![T::zero(); contraction_length * columns];
    let mut output_values = vec![T::zero(); result_size];
    let mut prefix_coordinates = vec![0usize; a_prefix.len().max(b_prefix.len())];
    let mut a_coordinates = vec![0usize; a_dim];
    let mut b_coordinates = vec![0usize; b_dim];
    for row in 0..rows {
        let mut remainder = row;
        for axis in (0..a_prefix.len()).rev() {
            prefix_coordinates[axis] = remainder % a_prefix[axis];
            remainder /= a_prefix[axis];
        }
        a_coordinates[..a_prefix.len()].copy_from_slice(&prefix_coordinates[..a_prefix.len()]);
        for contraction in 0..contraction_length {
            a_coordinates[a_dim - 1] = contraction;
            left_values[row * contraction_length + contraction] =
                value_at(a, &a_coordinates)?.clone();
        }
    }

    for column in 0..columns {
        let trailing = column % trailing_columns;
        let mut remainder = column / trailing_columns;
        for axis in (0..b_prefix.len()).rev() {
            prefix_coordinates[axis] = remainder % b_prefix[axis];
            remainder /= b_prefix[axis];
        }
        b_coordinates[..b_prefix.len()].copy_from_slice(&prefix_coordinates[..b_prefix.len()]);
        if b_dim >= 2 {
            b_coordinates[b_dim - 1] = trailing;
        }
        for contraction in 0..contraction_length {
            b_coordinates[contraction_axis] = contraction;
            right_values[contraction * columns + column] = value_at(b, &b_coordinates)?.clone();
        }
    }

    if a_dim <= 2 && b_dim <= 2 {
        backend.matrix_product(
            rows,
            columns,
            contraction_length,
            &left_values,
            &right_values,
            &mut output_values,
        )?;
    } else {
        for row in 0..rows {
            for column in 0..columns {
                output_values[row * columns + column] = backend.vector_dot(
                    contraction_length,
                    &left_values,
                    row * contraction_length,
                    1,
                    &right_values,
                    column,
                    columns,
                )?;
            }
        }
    }
    for (index, value) in output_values.into_iter().enumerate() {
        result[index] = value;
    }
    Ok(result)
}

// ============================================================================
// 矩阵乘法 / Matrix Multiplication
// ============================================================================

/// 矩阵乘法
/// Matrix multiplication
///
/// 计算 `C = A @ B`，其中 A 的形状为 `[m, k]`，B 的形状为 `[k, n]`，
/// 结果 C 的形状为 `[m, n]`。
/// Computes `C = A @ B`, where A has shape `[m, k]`, B has shape `[k, n]`,
/// and result C has shape `[m, n]`.
///
/// # 参数 / Arguments
///
/// - `a`: 左矩阵，形状 `[m, k]`
/// - `b`: 右矩阵，形状 `[k, n]`
///
/// # 返回 / Returns
///
/// 结果矩阵，形状 `[m, n]`
/// Result matrix with shape `[m, n]`
pub fn matmul_with_backend<T, S1, S2, B>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
    backend: &mut B,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
    B: MatmulBackend<T> + ?Sized,
{
    let a_shape = dimensions(&a.shape)?;
    let b_shape = dimensions(&b.shape)?;
    let a_dim = a_shape.len();
    let b_dim = b_shape.len();

    if a_dim == 0 || b_dim == 0 {
        return Err(EinsumError::DimensionMismatch {
            expected: 1,
            actual: 0,
            message: "Matrix multiplication requires at least one dimension per operand"
                .to_string(),
        });
    }

    let left_is_vector = a_dim == 1;
    let right_is_vector = b_dim == 1;
    let a_rows = if left_is_vector {
        1
    } else {
        a_shape[a_dim - 2]
    };
    let a_cols = a_shape[a_dim - 1];
    let b_rows = b_shape[b_dim.saturating_sub(2)];
    let b_cols = if right_is_vector {
        1
    } else {
        b_shape[b_dim - 1]
    };
    if a_cols != b_rows {
        return Err(EinsumError::IncompatibleShapes {
            shape1: a_shape,
            shape2: b_shape,
            message: format!(
                "Matrix dimensions don't align: {}x{} and {}x{}",
                a_rows, a_cols, b_rows, b_cols
            ),
        });
    }

    let a_batch = if left_is_vector {
        &a_shape[..0]
    } else {
        &a_shape[..a_dim - 2]
    };
    let b_batch = if right_is_vector {
        &b_shape[..0]
    } else {
        &b_shape[..b_dim - 2]
    };
    let broadcast_rank = a_batch.len().max(b_batch.len());
    let mut broadcast = Vec::with_capacity(broadcast_rank);
    for axis in 0..broadcast_rank {
        let a_axis = a_batch.len().checked_sub(broadcast_rank - axis);
        let b_axis = b_batch.len().checked_sub(broadcast_rank - axis);
        broadcast.push(broadcast_dimension(
            a_axis.map_or(1, |axis| a_batch[axis]),
            b_axis.map_or(1, |axis| b_batch[axis]),
            axis,
        )?);
    }

    if TypeId::of::<T>() == TypeId::of::<f32>() || TypeId::of::<T>() == TypeId::of::<f64>() {
        return float_matmul(
            a,
            b,
            &a_shape,
            &b_shape,
            &broadcast,
            left_is_vector,
            right_is_vector,
            a_rows,
            b_cols,
            backend,
        );
    }

    let contraction_label = broadcast.len();
    let row_label = contraction_label + 1;
    let column_label = contraction_label + 2;

    let a_batch_offset = broadcast.len() - a_batch.len();
    let mut a_labels = (0..a_batch.len())
        .map(|axis| a_batch_offset + axis)
        .collect::<Vec<_>>();
    if !left_is_vector {
        a_labels.push(row_label);
    }
    a_labels.push(contraction_label);

    let b_batch_offset = broadcast.len() - b_batch.len();
    let mut b_labels = (0..b_batch.len())
        .map(|axis| b_batch_offset + axis)
        .collect::<Vec<_>>();
    b_labels.push(contraction_label);
    if !right_is_vector {
        b_labels.push(column_label);
    }

    let mut output_labels = (0..broadcast.len()).collect::<Vec<_>>();
    if !left_is_vector {
        output_labels.push(row_label);
    }
    if !right_is_vector {
        output_labels.push(column_label);
    }

    einsum_pair(a, b, &a_labels, &b_labels, &output_labels)
}

/// 使用默认可移植后端执行矩阵乘法 / Multiply matrices with the portable default backend
pub fn matmul<T, S1, S2>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
{
    matmul_with_backend(a, b, &mut PortableMatmulBackend)
}

// ============================================================================
// 点积 / Dot Product
// ============================================================================

/// 数组点积
/// Array dot product
///
/// 对齐 `numpy.dot` 的秩域：标量逐元素相乘；一维右操作数缩并左数组最后一轴；
/// 高维右操作数缩并左数组最后一轴与右数组倒数第二轴。
/// Matches the `numpy.dot` rank domain: scalars multiply, a 1-D right operand contracts the last left
/// axis, and a higher-rank right operand contracts the last left axis with the second-to-last right axis.
///
/// # 参数 / Arguments
///
/// - `a`: 第一个向量
/// - `b`: 第二个向量
///
/// # 返回 / Returns
///
/// 点积结果；标量结果为 0 维数组
/// Dot result; scalar results use a zero-dimensional array
pub fn dot_with_backend<T, S1, S2, B>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
    backend: &mut B,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
    B: MatmulBackend<T> + ?Sized,
{
    let a_shape = dimensions(&a.shape)?;
    let b_shape = dimensions(&b.shape)?;
    if a_shape.is_empty() || b_shape.is_empty() {
        let result_shape = if a_shape.is_empty() {
            b_shape.clone()
        } else {
            a_shape.clone()
        };
        let mut result =
            MultiArray::<T, DynShape>::new_with(DynShape::new(result_shape.clone()), T::zero());
        for linear in 0..result.len() {
            let coordinates =
                result
                    .shape
                    .vector_of(linear)
                    .map_err(|_| EinsumError::UnsupportedOperation {
                        message: "Unable to enumerate dot result coordinates".to_string(),
                    })?;
            let (value, scalar) = if a_shape.is_empty() {
                (value_at(b, &coordinates)?.clone(), &a[0])
            } else {
                (value_at(a, &coordinates)?.clone(), &b[0])
            };
            result[linear] = scalar.clone() * value;
        }
        return Ok(result);
    }

    let a_dim = a_shape.len();
    let b_dim = b_shape.len();
    let contraction_axis = b_dim.saturating_sub(2);
    let a_length = a_shape[a_dim - 1];
    let b_length = b_shape[contraction_axis];
    if a_length != b_length {
        return Err(EinsumError::IncompatibleShapes {
            shape1: a_shape,
            shape2: b_shape,
            message: "Dot contraction dimensions don't match".to_string(),
        });
    }

    if TypeId::of::<T>() == TypeId::of::<f32>() || TypeId::of::<T>() == TypeId::of::<f64>() {
        return float_dot(a, b, &a_shape, &b_shape, backend);
    }

    let a_prefix_len = a_dim - 1;
    let b_prefix_len = contraction_axis;
    let contraction_label = 0usize;
    let mut a_labels = (1..=a_prefix_len).collect::<Vec<_>>();
    a_labels.push(contraction_label);

    let b_prefix_start = a_dim;
    let mut b_labels = (b_prefix_start..b_prefix_start + b_prefix_len).collect::<Vec<_>>();
    b_labels.push(contraction_label);
    let trailing_label = b_prefix_start + b_prefix_len;
    if b_dim >= 2 {
        b_labels.push(trailing_label);
    }

    let mut output_labels = (1..=a_prefix_len).collect::<Vec<_>>();
    output_labels.extend(b_prefix_start..b_prefix_start + b_prefix_len);
    if b_dim >= 2 {
        output_labels.push(trailing_label);
    }

    einsum_pair(a, b, &a_labels, &b_labels, &output_labels)
}

/// 使用默认可移植后端执行数组点积 / Execute array dot with the portable default backend
pub fn dot<T, S1, S2>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
{
    dot_with_backend(a, b, &mut PortableMatmulBackend)
}

/// Contract trailing axes of `a` with leading axes of `b`.
/// 将 `a` 的尾部轴与 `b` 的前置轴逐项缩并。
///
/// This follows the same matrix preparation used by `numpy.tensordot`: free
/// axes stay in their original order, contracted axes are moved to the
/// trailing side of `a` and the leading side of `b`, and the final matrix
/// product uses the supplied backend. Uniformly permuting contraction axes on
/// both sides leaves the result unchanged while preserving the host API's
/// established reduction order.
/// 本函数采用与 `numpy.tensordot` 相同的矩阵准备过程：自由轴保持原顺序，
/// 缩并轴移到 `a` 的尾部与 `b` 的前置部，最终矩阵乘法使用调用方后端。
/// 在两侧同步重排缩并轴不会改变结果，同时保留宿主 API 已确认的归约顺序。
pub fn tensordot_with_backend<T, S1, S2, B>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
    axes: usize,
    backend: &mut B,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
    B: MatmulBackend<T> + ?Sized,
{
    let left_shape = dimensions(&a.shape)?;
    let right_shape = dimensions(&b.shape)?;
    let left_rank = left_shape.len();
    let right_rank = right_shape.len();
    let maximum_axes = left_rank.min(right_rank);
    if axes > maximum_axes {
        return Err(EinsumError::DimensionMismatch {
            expected: maximum_axes,
            actual: axes,
            message: format!(
                "tensordot axes {axes} exceeds the maximum {maximum_axes} / tensordot 轴数超出上限"
            ),
        });
    }

    let left_axes = (left_rank - axes..left_rank).collect::<Vec<_>>();
    let right_axes = (0..axes).collect::<Vec<_>>();
    for (&left_axis, &right_axis) in left_axes.iter().zip(&right_axes) {
        if left_shape[left_axis] != right_shape[right_axis] {
            return Err(EinsumError::IncompatibleShapes {
                shape1: left_shape,
                shape2: right_shape,
                message: "shape-mismatch for sum".to_string(),
            });
        }
    }

    let left_free_axes = (0..left_rank)
        .filter(|axis| !left_axes.contains(axis))
        .collect::<Vec<_>>();
    let right_free_axes = (0..right_rank)
        .filter(|axis| !right_axes.contains(axis))
        .collect::<Vec<_>>();
    let left_rows = left_free_axes
        .iter()
        .try_fold(1usize, |size, &axis| size.checked_mul(left_shape[axis]))
        .ok_or_else(|| EinsumError::UnsupportedOperation {
            message: "tensordot left shape overflows / tensordot 左形状溢出".to_string(),
        })?;
    let contraction = left_axes
        .iter()
        .try_fold(1usize, |size, &axis| size.checked_mul(left_shape[axis]))
        .ok_or_else(|| EinsumError::UnsupportedOperation {
            message: "tensordot contraction overflows / tensordot 缩并形状溢出".to_string(),
        })?;
    let right_columns = right_free_axes
        .iter()
        .try_fold(1usize, |size, &axis| size.checked_mul(right_shape[axis]))
        .ok_or_else(|| EinsumError::UnsupportedOperation {
            message: "tensordot right shape overflows / tensordot 右形状溢出".to_string(),
        })?;

    let mut left_values = vec![T::zero(); left_rows * contraction];
    let mut right_values = vec![T::zero(); contraction * right_columns];
    let mut left_coordinates = vec![0usize; left_rank];
    let mut right_coordinates = vec![0usize; right_rank];
    let mut block_coordinates = vec![0usize; left_free_axes.len().max(right_free_axes.len())];
    for row in 0..left_rows {
        let mut remainder = row;
        for (&axis, dimension) in left_free_axes
            .iter()
            .zip(left_free_axes.iter().map(|&axis| left_shape[axis]))
            .rev()
        {
            block_coordinates[axis] = remainder % dimension;
            remainder /= dimension;
        }
        for (position, &axis) in left_free_axes.iter().enumerate() {
            left_coordinates[axis] = block_coordinates[position];
        }
        for contraction_index in 0..contraction {
            let mut remainder = contraction_index;
            for position in (0..left_axes.len()).rev() {
                let axis = left_axes[position];
                let dimension = left_shape[axis];
                left_coordinates[axis] = remainder % dimension;
                remainder /= dimension;
            }
            left_values[row * contraction + contraction_index] =
                value_at(a, &left_coordinates)?.clone();
        }
    }
    for column in 0..right_columns {
        let mut remainder = column;
        for position in (0..right_free_axes.len()).rev() {
            let axis = right_free_axes[position];
            let dimension = right_shape[axis];
            block_coordinates[position] = remainder % dimension;
            remainder /= dimension;
        }
        for (position, &axis) in right_free_axes.iter().enumerate() {
            right_coordinates[axis] = block_coordinates[position];
        }
        for contraction_index in 0..contraction {
            let mut remainder = contraction_index;
            for position in (0..right_axes.len()).rev() {
                let axis = right_axes[position];
                let dimension = right_shape[axis];
                right_coordinates[axis] = remainder % dimension;
                remainder /= dimension;
            }
            right_values[contraction_index * right_columns + column] =
                value_at(b, &right_coordinates)?.clone();
        }
    }

    let left_matrix: MultiArray<T, DynShape> =
        MultiArrayBuilder::from_list(DynShape::new(vec![left_rows, contraction]), left_values);
    let right_matrix: MultiArray<T, DynShape> = MultiArrayBuilder::from_list(
        DynShape::new(vec![contraction, right_columns]),
        right_values,
    );
    let product = dot_with_backend(&left_matrix, &right_matrix, backend)?;
    let mut output_shape = left_free_axes
        .iter()
        .map(|&axis| left_shape[axis])
        .collect::<Vec<_>>();
    output_shape.extend(right_free_axes.iter().map(|&axis| right_shape[axis]));
    Ok(MultiArrayBuilder::from_list(
        DynShape::new(output_shape),
        product.flatten(AccessOrder::RowMajor),
    ))
}

/// Execute tensor contraction with the portable numeric backend.
/// 使用可移植数值后端执行张量缩并。
pub fn tensordot<T, S1, S2>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
    axes: usize,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
{
    tensordot_with_backend(a, b, axes, &mut PortableMatmulBackend)
}

// ============================================================================
// 迹 / Trace
// ============================================================================

/// 矩阵迹
/// Matrix trace
///
/// 返回二维矩阵主对角线元素之和。矩形矩阵使用较短维度，与 `numpy.trace` 的默认
/// `offset=0` 一致。
/// Returns the sum of the main diagonal of a 2D matrix. Rectangular matrices use the shorter
/// dimension, matching the default `offset=0` behavior of `numpy.trace`.
///
/// # 参数 / Arguments
///
/// - `a`: 二维矩阵
///
/// # 返回 / Returns
///
pub fn trace<T, S>(a: &MultiArray<T, S>) -> Result<T, EinsumError>
where
    S: AbstractShape,
    T: Clone + Zero + Add<Output = T>,
{
    let values = trace_array_with_offset(a, 0)?;
    if values.shape.dimension() != 0 {
        return Err(EinsumError::UnsupportedOperation {
            message: "Scalar trace is only defined for two-dimensional matrices".to_string(),
        });
    }
    Ok(values[0].clone())
}

/// 带偏移的矩阵迹
/// Offset matrix trace
///
/// 正值选择主对角线上方，负值选择下方；超出矩阵范围时返回加法零元。
/// Positive offsets select above the main diagonal, negative offsets select below it, and an offset
/// outside the matrix returns the additive identity.
pub fn trace_with_offset<T, S>(a: &MultiArray<T, S>, offset: isize) -> Result<T, EinsumError>
where
    S: AbstractShape,
    T: Clone + Zero + Add<Output = T>,
{
    let values = trace_array_with_offset(a, offset)?;
    if values.shape.dimension() != 0 {
        return Err(EinsumError::UnsupportedOperation {
            message: "Scalar trace is only defined for two-dimensional matrices".to_string(),
        });
    }
    Ok(values[0].clone())
}

/// NumPy 秩域的矩阵迹 / NumPy-rank matrix trace
///
/// 对末两轴逐元素读取对角线，并保留所有前置轴。二维输入返回 0 维数组；
/// 高维输入返回由前置轴组成的结果数组。
/// Reads the diagonal from the final two axes and retains every leading axis. Two-dimensional
/// inputs return a zero-dimensional array; higher-rank inputs return an array shaped by the
/// leading axes.
pub fn trace_array<T, S>(a: &MultiArray<T, S>) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S: AbstractShape,
    T: Clone + Zero + Add<Output = T>,
{
    trace_array_with_offset(a, 0)
}

/// Extract NumPy's default diagonal over the first two axes.
/// 提取 NumPy 默认的首两轴对角线。
///
/// Axes zero and one form the matrix dimensions and use the shorter one,
/// matching `numpy.diagonal(a)` without an offset. Remaining axes stay in their
/// original order and the diagonal index is appended last.
/// 第零、第一轴构成矩阵维度并采用较短维度，等价于未指定 offset 的
/// `numpy.diagonal(a)`。其余轴保持原顺序，对角线索引追加在最后。
pub fn diagonal_array<T, S>(a: &MultiArray<T, S>) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S: AbstractShape,
    T: Clone + Zero,
{
    let shape = dimensions(&a.shape)?;
    if shape.len() < 2 {
        return Err(EinsumError::UnsupportedOperation {
            message: "Diagonal extraction requires at least two dimensions".to_string(),
        });
    }

    let diagonal_count = shape[0].min(shape[1]);
    let mut output_shape = shape[2..].to_vec();
    output_shape.push(diagonal_count);
    let mut values = MultiArray::<T, DynShape>::new_with(DynShape::new(output_shape), T::zero());

    for output in 0..values.len() {
        let output_coordinates =
            values
                .shape
                .vector_of(output)
                .map_err(|_| EinsumError::UnsupportedOperation {
                    message: "Unable to enumerate diagonal result coordinates".to_string(),
                })?;
        let trailing_rank = shape.len() - 2;
        let step = output_coordinates[trailing_rank];
        let mut input_coordinates = vec![step, step];
        input_coordinates.extend_from_slice(&output_coordinates[..trailing_rank]);
        values[output] = value_at(a, &input_coordinates)?.clone();
    }
    Ok(values)
}

/// 带偏移的 NumPy 秩域矩阵迹 / Offset NumPy-rank matrix trace
///
/// 正方/矩形矩阵使用较短维度的默认对角线；offset 正值选择主对角线上方，
/// 负值选择下方，超出范围时返回加法零元。
/// Square and rectangular matrices use the shorter dimension for the default diagonal. A positive
/// offset selects above the main diagonal, a negative offset below it, and an out-of-range offset
/// returns the additive identity.
pub fn trace_array_with_offset<T, S>(
    a: &MultiArray<T, S>,
    offset: isize,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S: AbstractShape,
    T: Clone + Zero + Add<Output = T>,
{
    let shape = dimensions(&a.shape)?;
    if shape.len() < 2 {
        return Err(EinsumError::UnsupportedOperation {
            message: "Trace requires at least two dimensions".to_string(),
        });
    }

    let rows = shape[shape.len() - 2];
    let columns = shape[shape.len() - 1];
    let row_start = offset.saturating_neg().max(0) as usize;
    let column_start = offset.max(0) as usize;
    let count = rows
        .saturating_sub(row_start)
        .min(columns.saturating_sub(column_start));

    let leading_shape = shape[..shape.len() - 2].to_vec();
    let mut values =
        MultiArray::<T, DynShape>::new_with(DynShape::new(leading_shape.clone()), T::zero());
    for output in 0..values.len() {
        let leading =
            values
                .shape
                .vector_of(output)
                .map_err(|_| EinsumError::UnsupportedOperation {
                    message: "Unable to enumerate trace result coordinates".to_string(),
                })?;
        let mut diagonal = Vec::with_capacity(count);
        for step in 0..count {
            let mut coordinates = leading.clone();
            coordinates.push(row_start + step);
            coordinates.push(column_start + step);
            diagonal.push(value_at(a, &coordinates)?.clone());
        }
        values[output] = pairwise_sum(&diagonal);
    }
    Ok(values)
}

// ============================================================================
// 外积 / Outer Product
// ============================================================================

/// 向量外积
/// Vector outer product
///
/// 计算两个向量的外积，生成矩阵。
/// Computes the outer product of two vectors, producing a matrix.
///
/// # 参数 / Arguments
///
/// - `a`: 第一个向量
/// - `b`: 第二个向量
///
/// # 返回 / Returns
///
/// 外积矩阵
/// Outer product matrix
pub fn outer<T, S1, S2>(
    a: &MultiArray<T, S1>,
    b: &MultiArray<T, S2>,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign,
{
    // 验证维度
    // Validate dimensions
    let a_dim = a.shape.dimension();
    let b_dim = b.shape.dimension();

    if a_dim != 1 || b_dim != 1 {
        return Err(EinsumError::DimensionMismatch {
            expected: 1,
            actual: a_dim.max(b_dim),
            message: "Outer product requires 1D vectors".to_string(),
        });
    }

    let a_len = a.len();
    let b_len = b.len();

    // 创建结果矩阵
    // Create result matrix
    let result_shape = DynShape::new(vec![a_len, b_len]);
    let mut result = MultiArray::<T, DynShape>::new_with(result_shape, T::zero());

    // 计算外积
    // Calculate outer product
    for i in 0..a_len {
        for j in 0..b_len {
            let idx = i * b_len + j;
            if idx < result.len() {
                result[idx] = a[i].clone() * b[j].clone();
            }
        }
    }

    Ok(result)
}

// ============================================================================
// 转置 / Transpose
// ============================================================================

/// 矩阵转置
/// Matrix transpose
///
/// 返回矩阵的转置。
/// Returns the transpose of a matrix.
///
/// # 参数 / Arguments
///
/// - `a`: 输入矩阵
///
/// # 返回 / Returns
///
/// 转置矩阵
/// Transposed matrix
pub fn transpose<T, S>(a: &MultiArray<T, S>) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S: AbstractShape,
    T: Clone,
{
    let shape: Vec<usize> = (0..a.shape.dimension())
        .filter_map(|i| a.shape.len_of_dimension(i).ok())
        .collect();

    if shape.len() != 2 {
        return Err(EinsumError::UnsupportedOperation {
            message: "Transpose only defined for 2D matrices".to_string(),
        });
    }

    let transposed_shape = DynShape::new(vec![shape[1], shape[0]]);
    let mut result = MultiArray::<T, DynShape>::new_with(transposed_shape, a[0].clone());

    for i in 0..shape[0] {
        for j in 0..shape[1] {
            let src_idx = i * shape[1] + j;
            let dst_idx = j * shape[0] + i;
            if src_idx < a.len() && dst_idx < result.len() {
                result[dst_idx] = a[src_idx].clone();
            }
        }
    }

    Ok(result)
}

// ============================================================================
// 张量缩并 / Tensor Contraction
// ============================================================================

/// 沿指定轴的张量缩并
/// Tensor contraction along specified axes
///
/// # 参数 / Arguments
///
/// - `a`: 第一个张量
/// - `axis_a`: 第一个张量的缩并轴
/// - `b`: 第二个张量
/// - `axis_b`: 第二个张量的缩并轴
///
/// # 返回 / Returns
///
/// 缩并结果
/// Contraction result
///
/// # 语义 / Semantics
///
/// 沿 `axis_a`／`axis_b` 求和，输出形状是两侧各自去掉该轴后按顺序拼接；两轴长度必须相等。
/// 这是真正的张量缩并，二维情形等价于矩阵乘，一维情形等价于点积。
///
/// Sum over `axis_a`／`axis_b`: the output shape concatenates the remaining axes of each side in order, and the
/// two contracted axes must have equal length. This is a real tensor contraction, equal to matrix multiplication
/// in the 2D case and to a dot product in the 1D case.
pub fn contract<T, S1, S2>(
    a: &MultiArray<T, S1>,
    axis_a: usize,
    b: &MultiArray<T, S2>,
    axis_b: usize,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    S1: AbstractShape,
    S2: AbstractShape,
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign,
{
    let a_shape: Vec<usize> = (0..a.shape.dimension())
        .filter_map(|i| a.shape.len_of_dimension(i).ok())
        .collect();
    let b_shape: Vec<usize> = (0..b.shape.dimension())
        .filter_map(|i| b.shape.len_of_dimension(i).ok())
        .collect();

    if axis_a >= a_shape.len() || axis_b >= b_shape.len() {
        return Err(EinsumError::DimensionMismatch {
            expected: axis_a.max(axis_b),
            actual: a_shape.len().max(b_shape.len()).saturating_sub(1),
            message: "Axis index out of bounds".to_string(),
        });
    }

    if a_shape[axis_a] != b_shape[axis_b] {
        return Err(EinsumError::IncompatibleShapes {
            shape1: a_shape,
            shape2: b_shape,
            message: "Contraction axis dimensions don't match".to_string(),
        });
    }

    // 计算输出形状
    // Calculate output shape
    let mut out_shape: Vec<usize> = Vec::new();
    for (i, &dim) in a_shape.iter().enumerate() {
        if i != axis_a {
            out_shape.push(dim);
        }
    }
    for (i, &dim) in b_shape.iter().enumerate() {
        if i != axis_b {
            out_shape.push(dim);
        }
    }

    let out_dyn_shape = DynShape::new(out_shape.clone());
    let mut result = MultiArray::<T, DynShape>::new_with(out_dyn_shape, T::zero());
    // 复用本模块已有的通用 einsum 执行器：用共享标签把缩并轴对齐，其余轴按原顺序输出。
    // Reuse this module's existing generic einsum engine: align the contracted axes with a shared label and keep
    // every other axis in its original order.
    let lhs_ids: Vec<usize> = (0..a_shape.len())
        .map(|axis| if axis == axis_a { 0 } else { axis + 1 })
        .collect();
    let rhs_ids: Vec<usize> = (0..b_shape.len())
        .map(|axis| {
            if axis == axis_b {
                0
            } else {
                a_shape.len() + 1 + axis
            }
        })
        .collect();
    let out_ids: Vec<usize> = a_shape
        .iter()
        .enumerate()
        .filter(|(axis, _)| *axis != axis_a)
        .map(|(axis, _)| lhs_ids[axis])
        .chain(
            b_shape
                .iter()
                .enumerate()
                .filter(|(axis, _)| *axis != axis_b)
                .map(|(axis, _)| rhs_ids[axis]),
        )
        .collect();
    crate::einsum::einsum_trait::perform_einsum(
        a,
        &lhs_ids,
        &a_shape,
        b,
        &rhs_ids,
        &b_shape,
        &mut result,
        &out_ids,
        &[0],
    )?;

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::einsum::einsum;
    use crate::{AccessOrder, ColumnMajor, MultiArrayBuilder, Shape};

    /// 缩并必须与独立参照一致：二维等价矩阵乘、一维等价点积、三维按定义手算。
    /// Contraction must match independent references: matrix multiplication in 2D, a dot product in 1D and a
    /// hand-computed definition in 3D.
    #[test]
    fn test_contract_matches_independent_references() {
        let a: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([2, 3]), |i, _| i as f64 + 1.0);
        let b: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([3, 2]), |i, _| i as f64 + 7.0);
        let contracted = contract(&a, 1, &b, 0).unwrap();
        assert_eq!(shape_of(&contracted), vec![2, 2]);
        assert_eq!(values(&contracted), values(&matmul(&a, &b).unwrap()));
        // 一维缩并等于点积 / A 1D contraction equals the dot product.
        let u: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::new_by(Shape::new([3]), |i, _| i as f64 + 1.0);
        let v: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::new_by(Shape::new([3]), |i, _| i as f64 + 4.0);
        assert_eq!(
            values(&contract(&u, 0, &v, 0).unwrap())[0],
            values(&dot(&u, &v).unwrap())[0]
        );
        // 三维：A[i,k,j] · B[j,l] → C[i,k,l] / 3D: A[i,k,j] · B[j,l] → C[i,k,l].
        let cube: MultiArray<f64, Shape<3>> =
            MultiArrayBuilder::new_by(Shape::new([2, 2, 2]), |i, _| i as f64 + 1.0);
        let plane: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([2, 2]), |i, _| i as f64 + 10.0);
        let result = contract(&cube, 2, &plane, 0).unwrap();
        assert_eq!(shape_of(&result), vec![2, 2, 2]);
        // 手算：下标记 (i,k,l)，C = Σ_j A[i,k,j]·B[j,l]。
        // Hand-computed: with indices (i,k,l), C = Σ_j A[i,k,j]·B[j,l].
        for i in 0..2 {
            for k in 0..2 {
                for l in 0..2 {
                    let expected = (0..2)
                        .map(|j| values(&cube)[i * 4 + k * 2 + j] * values(&plane)[j * 2 + l])
                        .sum::<f64>();
                    let actual = values(&result)[i * 4 + k * 2 + l];
                    assert!(
                        (actual - expected).abs() < 1e-12,
                        "C({i},{k},{l}) = {actual} != {expected}"
                    );
                }
            }
        }
        // 轴长不等与越界必须报错，不返回垃圾 / Mismatched or out-of-range axes must fail instead of returning garbage.
        assert!(contract(&a, 0, &b, 0).is_err());
        assert!(contract(&a, 5, &b, 0).is_err());
    }

    fn values<S: AbstractShape>(array: &MultiArray<f64, S>) -> Vec<f64> {
        array.flatten(AccessOrder::RowMajor)
    }

    fn shape_of<S: AbstractShape>(array: &MultiArray<f64, S>) -> Vec<usize> {
        (0..array.shape.dimension())
            .filter_map(|axis| array.shape.len_of_dimension(axis).ok())
            .collect()
    }

    #[test]
    fn test_matmul() {
        // 创建 2x3 矩阵
        // Create 2x3 matrix
        let a: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([2, 3]), |i, _| i as f64);

        // 创建 3x2 矩阵
        // Create 3x2 matrix
        let b: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([3, 2]), |i, _| (i + 1) as f64);

        // 矩阵乘法
        // Matrix multiplication
        let c = matmul(&a, &b).unwrap();

        // 结果形状应为 2x2
        // Result shape should be 2x2
        assert_eq!(c.shape.dimension(), 2);
    }

    #[test]
    fn test_dot() {
        let a: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::new_by(Shape::new([3]), |i, _| (i + 1) as f64);
        let b: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::new_by(Shape::new([3]), |i, _| (i + 1) as f64);

        // 点积：1*1 + 2*2 + 3*3 = 14
        // Dot product: 1*1 + 2*2 + 3*3 = 14
        let result = dot(&a, &b).unwrap();
        assert!((values(&result)[0] - 14.0).abs() < 1e-10);
    }

    fn deterministic_numpy_values(seed: u64, size: usize) -> Vec<f64> {
        let mut state = seed;
        let scale = ((1_u64 << 53) - 1) as f64;
        (0..size)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let unit = (state >> 11) as f64 / scale;
                unit * 4.0 - 2.0
            })
            .collect()
    }

    #[test]
    fn dot_and_one_by_one_matmul_use_numpy_openblas_dot_bits() {
        let float64_left = deterministic_numpy_values(1, 16);
        let float64_right = deterministic_numpy_values(100_001, 16);
        let left64: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::from_list(Shape::new([1, 16]), float64_left.clone());
        let right64: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::from_list(Shape::new([16, 1]), float64_right.clone());
        let vector64: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::from_list(Shape::new([16]), float64_left);
        let factor64: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::from_list(Shape::new([16]), float64_right);
        assert_eq!(
            dot(&vector64, &factor64).unwrap()[0].to_bits(),
            0xbfdb_77cc_fa0c_ba30
        );
        assert_eq!(
            matmul(&left64, &right64).unwrap()[0].to_bits(),
            0xbfdb_77cc_fa0c_ba30
        );

        let float32_left = deterministic_numpy_values(2, 8)
            .into_iter()
            .map(|value| value as f32)
            .collect::<Vec<_>>();
        let float32_right = deterministic_numpy_values(100_002, 8)
            .into_iter()
            .map(|value| value as f32)
            .collect::<Vec<_>>();
        let left32: MultiArray<f32, Shape<2>> =
            MultiArrayBuilder::from_list(Shape::new([1, 8]), float32_left.clone());
        let right32: MultiArray<f32, Shape<2>> =
            MultiArrayBuilder::from_list(Shape::new([8, 1]), float32_right.clone());
        let vector32: MultiArray<f32, Shape<1>> =
            MultiArrayBuilder::from_list(Shape::new([8]), float32_left);
        let factor32: MultiArray<f32, Shape<1>> =
            MultiArrayBuilder::from_list(Shape::new([8]), float32_right);
        assert_eq!(dot(&vector32, &factor32).unwrap()[0].to_bits(), 0x409b_700e);
        assert_eq!(matmul(&left32, &right32).unwrap()[0].to_bits(), 0x409b_700e);
        assert_eq!(
            einsum(&[vector32, factor32], &[&[0], &[0]], &[]).unwrap()[0].to_bits(),
            0x409b_700d
        );
    }

    #[test]
    fn dot_and_one_by_one_matmul_match_openblas_kernel_boundaries() {
        for (length, expected) in [(31, 0xc085_db72), (32, 0xc0cf_cab9), (33, 0xc0ed_bba0)] {
            let left = deterministic_numpy_values(7, length)
                .into_iter()
                .map(|value| value as f32)
                .collect::<Vec<_>>();
            let right = deterministic_numpy_values(100_007, length)
                .into_iter()
                .map(|value| value as f32)
                .collect::<Vec<_>>();
            let vector: MultiArray<f32, DynShape> =
                MultiArrayBuilder::from_list(DynShape::new(vec![length]), left.clone());
            let factor: MultiArray<f32, DynShape> =
                MultiArrayBuilder::from_list(DynShape::new(vec![length]), right.clone());
            let row: MultiArray<f32, DynShape> =
                MultiArrayBuilder::from_list(DynShape::new(vec![1, length]), left);
            let column: MultiArray<f32, DynShape> =
                MultiArrayBuilder::from_list(DynShape::new(vec![length, 1]), right);
            assert_eq!(dot(&vector, &factor).unwrap()[0].to_bits(), expected);
            assert_eq!(matmul(&row, &column).unwrap()[0].to_bits(), expected);
        }

        for (length, expected) in [
            (15, 0x4004_9254_c7ea_2646),
            (16, 0x4003_c7a5_3043_e5ac),
            (17, 0x3fb9_aa5b_92aa_b080),
        ] {
            let left = deterministic_numpy_values(8, length);
            let right = deterministic_numpy_values(100_008, length);
            let vector: MultiArray<f64, DynShape> =
                MultiArrayBuilder::from_list(DynShape::new(vec![length]), left.clone());
            let factor: MultiArray<f64, DynShape> =
                MultiArrayBuilder::from_list(DynShape::new(vec![length]), right.clone());
            let row: MultiArray<f64, DynShape> =
                MultiArrayBuilder::from_list(DynShape::new(vec![1, length]), left);
            let column: MultiArray<f64, DynShape> =
                MultiArrayBuilder::from_list(DynShape::new(vec![length, 1]), right);
            assert_eq!(dot(&vector, &factor).unwrap()[0].to_bits(), expected);
            assert_eq!(matmul(&row, &column).unwrap()[0].to_bits(), expected);
        }
    }

    #[test]
    fn matmul_matches_numpy_vector_and_batch_rank_domain() {
        let vector: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::new_by(Shape::new([3]), |i, _| (i + 1) as f64);
        let matrix: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([3, 2]), |i, _| (i + 4) as f64);

        let vector_vector = matmul(&vector, &vector).unwrap();
        assert_eq!(shape_of(&vector_vector), Vec::<usize>::new());
        assert_eq!(values(&vector_vector), vec![14.0]);

        let vector_matrix = matmul(&vector, &matrix).unwrap();
        assert_eq!(shape_of(&vector_matrix), vec![2]);
        assert_eq!(values(&vector_matrix), vec![40.0, 46.0]);

        let row_vector: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([2, 3]), |i, _| (i + 1) as f64);
        let matrix_vector = matmul(&row_vector, &vector).unwrap();
        assert_eq!(shape_of(&matrix_vector), vec![2]);
        assert_eq!(values(&matrix_vector), vec![14.0, 32.0]);

        let batches: MultiArray<f64, Shape<3>> =
            MultiArrayBuilder::new_by(Shape::new([2, 2, 3]), |i, _| (i + 1) as f64);
        let stacks: MultiArray<f64, Shape<3>> =
            MultiArrayBuilder::new_by(Shape::new([2, 3, 2]), |i, _| (i + 1) as f64);
        let batch_result = matmul(&batches, &stacks).unwrap();
        assert_eq!(shape_of(&batch_result), vec![2, 2, 2]);
        assert_eq!(
            values(&batch_result),
            vec![22.0, 28.0, 49.0, 64.0, 220.0, 244.0, 301.0, 334.0]
        );

        let broadcast: MultiArray<f64, Shape<3>> =
            MultiArrayBuilder::new_by(Shape::new([1, 2, 2]), |i, _| (i + 1) as f64);
        let broadcast_result = matmul(&stacks, &broadcast).unwrap();
        assert_eq!(shape_of(&broadcast_result), vec![2, 3, 2]);
    }

    #[test]
    fn dot_matches_numpy_scalar_vector_matrix_and_tensor_rank_domain() {
        let scalar: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(Vec::<usize>::new()), |_, _| 2.0);
        let vector: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(vec![3]), |i, _| (i + 1) as f64);
        let vector_vector = dot(&vector, &vector).unwrap();
        assert_eq!(shape_of(&vector_vector), Vec::<usize>::new());
        assert_eq!(values(&vector_vector), vec![14.0]);
        let scaled = dot(&scalar, &vector).unwrap();
        assert_eq!(shape_of(&scaled), vec![3]);
        assert_eq!(values(&scaled), vec![2.0, 4.0, 6.0]);

        let matrix: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(vec![3, 2]), |i, _| (i + 4) as f64);
        let vector_matrix = dot(&vector, &matrix).unwrap();
        assert_eq!(shape_of(&vector_matrix), vec![2]);
        assert_eq!(values(&vector_matrix), vec![40.0, 46.0]);

        let row_matrix: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(vec![2, 3]), |i, _| (i + 1) as f64);
        let matrix_matrix = dot(&row_matrix, &matrix).unwrap();
        assert_eq!(shape_of(&matrix_matrix), vec![2, 2]);
        assert_eq!(values(&matrix_matrix), vec![40.0, 46.0, 94.0, 109.0]);

        let tensor: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(vec![2, 2, 3]), |i, _| (i + 1) as f64);
        let tensor_matrix = dot(&tensor, &matrix).unwrap();
        assert_eq!(shape_of(&tensor_matrix), vec![2, 2, 2]);
    }

    #[test]
    fn dot_and_matmul_preserve_zero_length_dimensions() {
        let empty_vector: MultiArray<f64, DynShape> =
            MultiArrayBuilder::from_list(DynShape::new(vec![0]), Vec::new());
        assert_eq!(
            values(&dot(&empty_vector, &empty_vector).unwrap()),
            vec![0.0]
        );
        assert_eq!(
            values(&matmul(&empty_vector, &empty_vector).unwrap()),
            vec![0.0]
        );

        let empty_rows: MultiArray<f64, DynShape> =
            MultiArrayBuilder::from_list(DynShape::new(vec![0, 3]), Vec::new());
        let empty_columns: MultiArray<f64, DynShape> =
            MultiArrayBuilder::from_list(DynShape::new(vec![3, 4]), vec![1.0; 12]);
        let row_product = matmul(&empty_rows, &empty_columns).unwrap();
        assert_eq!(shape_of(&row_product), vec![0, 4]);
        assert!(values(&row_product).is_empty());

        let zero_contraction_left: MultiArray<f64, DynShape> =
            MultiArrayBuilder::from_list(DynShape::new(vec![2, 0]), Vec::new());
        let zero_contraction_right: MultiArray<f64, DynShape> =
            MultiArrayBuilder::from_list(DynShape::new(vec![0, 3]), Vec::new());
        let zero_contraction = matmul(&zero_contraction_left, &zero_contraction_right).unwrap();
        assert_eq!(shape_of(&zero_contraction), vec![2, 3]);
        assert_eq!(values(&zero_contraction), vec![0.0; 6]);
    }

    #[test]
    fn contractions_reject_zero_rank_matmul_and_mismatched_axes() {
        let scalar: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(Vec::<usize>::new()), |_, _| 1.0);
        let vector: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(vec![3]), |i, _| (i + 1) as f64);
        let incompatible: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(vec![2]), |i, _| (i + 1) as f64);
        assert!(matmul(&scalar, &vector).is_err());
        assert!(dot(&vector, &incompatible).is_err());

        let left: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(vec![2, 2, 3]), |i, _| (i + 1) as f64);
        let right: MultiArray<f64, DynShape> =
            MultiArrayBuilder::new_by(DynShape::new(vec![3, 3, 2]), |i, _| (i + 1) as f64);
        assert!(matmul(&left, &right).is_err());
    }

    #[test]
    fn contractions_use_logical_coordinates_for_column_major_inputs() {
        let left: MultiArray<f64, Shape<2, ColumnMajor>> =
            MultiArrayBuilder::new_by(Shape::new_with_order([2, 3], ColumnMajor), |_, i| {
                (10 * i[0] + i[1]) as f64
            });
        let right: MultiArray<f64, Shape<2, ColumnMajor>> =
            MultiArrayBuilder::new_by(Shape::new_with_order([3, 2], ColumnMajor), |_, i| {
                (10 * i[0] + i[1]) as f64
            });
        let product = matmul(&left, &right).unwrap();
        assert_eq!(values(&product), vec![50.0, 53.0, 350.0, 383.0]);
        assert_eq!(trace(&left).unwrap(), 11.0);
    }

    #[test]
    fn tensordot_uses_numpy_trailing_and_leading_axis_contracts() {
        let left: MultiArray<f64, DynShape> = MultiArrayBuilder::from_list(
            DynShape::new(vec![2, 3, 4]),
            (1..=24).map(f64::from).collect(),
        );
        let right: MultiArray<f64, DynShape> = MultiArrayBuilder::from_list(
            DynShape::new(vec![4, 3, 2]),
            (1..=24).map(f64::from).collect(),
        );

        let one_axis = tensordot(&left, &right, 1).unwrap();
        assert_eq!(shape_of(&one_axis), vec![2, 3, 3, 2]);
        assert_eq!(one_axis[0], 130.0);
        assert_eq!(one_axis[one_axis.len() - 1], 1_380.0);

        let right_for_two_axes: MultiArray<f64, DynShape> = MultiArrayBuilder::from_list(
            DynShape::new(vec![3, 4, 2]),
            (1..=24).map(f64::from).collect(),
        );
        let two_axes = tensordot(&left, &right_for_two_axes, 2).unwrap();
        assert_eq!(shape_of(&two_axes), vec![2, 2]);
        assert_eq!(values(&two_axes), vec![1_222.0, 1_300.0, 2_950.0, 3_172.0]);

        let outer = tensordot(&left, &right, 0).unwrap();
        assert_eq!(shape_of(&outer), vec![2, 3, 4, 4, 3, 2]);
        assert_eq!(outer[0], 1.0);
        assert_eq!(outer[outer.len() - 1], 576.0);

        assert!(tensordot(&left, &right, 4).is_err());
    }

    #[test]
    fn trace_accepts_rectangles_offsets_and_empty_diagonals() {
        let matrix: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([3, 5]), |_, i| (10 * i[0] + i[1]) as f64);
        assert_eq!(trace(&matrix).unwrap(), 33.0);
        assert_eq!(trace_with_offset(&matrix, 1).unwrap(), 36.0);
        assert_eq!(trace_with_offset(&matrix, -1).unwrap(), 31.0);
        assert_eq!(trace_with_offset(&matrix, 5).unwrap(), 0.0);
        assert_eq!(trace_with_offset(&matrix, -5).unwrap(), 0.0);
    }

    #[test]
    fn diagonal_array_matches_numpy_default_axes_and_uses_the_shorter_side() {
        let tensor: MultiArray<f64, Shape<3>> =
            MultiArrayBuilder::new_by(Shape::new([2, 3, 5]), |_, i| {
                (100 * i[0] + 10 * i[1] + i[2]) as f64
            });
        let diagonal = super::diagonal_array(&tensor).unwrap();
        assert_eq!(shape_of(&diagonal), vec![5, 2]);
        assert_eq!(
            values(&diagonal),
            vec![0.0, 110.0, 1.0, 111.0, 2.0, 112.0, 3.0, 113.0, 4.0, 114.0]
        );

        let empty: MultiArray<f64, DynShape> =
            MultiArrayBuilder::from_list(DynShape::new(vec![2, 0, 4]), Vec::new());
        assert_eq!(
            shape_of(&super::diagonal_array(&empty).unwrap()),
            vec![4, 0]
        );

        let vector: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::from_list(Shape::new([3]), vec![1.0, 2.0, 3.0]);
        assert!(super::diagonal_array(&vector).is_err());
    }

    fn deterministic_pairwise_values(size: usize) -> Vec<f64> {
        let mut state = 0x1234_5678_9abc_def0_u64;
        let scale = ((1_u64 << 53) - 1) as f64;
        (0..size)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let unit = (state >> 11) as f64 / scale;
                unit * 2e16 - 1e16
            })
            .collect()
    }

    fn diagonal_array<T: Clone + Zero>(size: usize, diagonal: &[T]) -> MultiArray<T, DynShape> {
        let mut data = vec![T::zero(); size * size];
        for (index, value) in diagonal.iter().cloned().enumerate() {
            data[index * size + index] = value;
        }
        MultiArrayBuilder::from_list(DynShape::new(vec![size, size]), data)
    }

    #[test]
    fn trace_matches_numpy_pairwise_bits() {
        let float64_values = deterministic_pairwise_values(1024);
        let float64 = diagonal_array(1024, &float64_values);
        assert_eq!(
            trace_array(&float64).unwrap()[0].to_bits(),
            14_078_706_741_993_300_359
        );

        let float32_values: Vec<f32> = deterministic_pairwise_values(1024)
            .into_iter()
            .map(|value| value as f32)
            .collect();
        let float32 = diagonal_array(1024, &float32_values);
        assert_eq!(trace_array(&float32).unwrap()[0].to_bits(), 3_675_056_519);

        let signed_zero = diagonal_array(1, &[-0.0_f64]);
        assert_eq!(
            trace_array(&signed_zero).unwrap()[0].to_bits(),
            (-0.0_f64).to_bits()
        );
    }

    #[test]
    fn test_trace() {
        // 创建 3x3 单位矩阵
        // Create 3x3 identity matrix
        let a: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(
                Shape::new([3, 3]),
                |i, _| {
                    if i % 4 == 0 { 1.0 } else { 0.0 }
                },
            );

        // 迹 = 3
        // Trace = 3
        let result = trace(&a).unwrap();
        assert!((result - 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_outer() {
        let a: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::new_by(Shape::new([2]), |i, _| (i + 1) as f64);
        let b: MultiArray<f64, Shape<1>> =
            MultiArrayBuilder::new_by(Shape::new([3]), |i, _| (i + 1) as f64);

        // 外积结果形状应为 2x3
        // Outer product result shape should be 2x3
        let result = outer(&a, &b).unwrap();
        assert_eq!(result.shape.dimension(), 2);
    }

    #[test]
    fn test_transpose() {
        let a: MultiArray<f64, Shape<2>> =
            MultiArrayBuilder::new_by(Shape::new([2, 3]), |i, _| i as f64);

        let result = transpose(&a).unwrap();

        // 转置后形状应为 3x2
        // Shape after transpose should be 3x2
        assert_eq!(result.shape.len_of_dimension(0).unwrap(), 3);
        assert_eq!(result.shape.len_of_dimension(1).unwrap(), 2);
    }
}
