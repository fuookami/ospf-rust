//! 动态多操作数爱因斯坦求和 / Dynamic multi-operand Einstein summation
//!
//! 以运行时标签、操作数列表和输出标签执行未优化的 NumPy 风格 `einsum`。
//! Evaluate unoptimized NumPy-style `einsum` from runtime labels, an operand list and output labels.

use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::ops::{Add, AddAssign, Mul};

use half::f16;
use num_traits::Zero;

use crate::{AbstractShape, DynShape, MultiArray};

use super::einsum_trait::EinsumError;

trait EinsumOperand<T> {
    fn shape_dimensions(&self) -> Result<Vec<usize>, EinsumError>;
    fn storage_len(&self) -> usize;
    fn dimension_len(&self, axis: usize) -> Option<usize>;
    fn dimension_offset(&self, axis: usize) -> Option<usize>;
    fn element(&self, index: usize) -> &T;
}

impl<T, S> EinsumOperand<T> for MultiArray<T, S>
where
    S: AbstractShape,
{
    fn shape_dimensions(&self) -> Result<Vec<usize>, EinsumError> {
        dimensions(&self.shape)
    }

    fn storage_len(&self) -> usize {
        self.len()
    }

    fn dimension_len(&self, axis: usize) -> Option<usize> {
        self.shape.len_of_dimension(axis).ok()
    }

    fn dimension_offset(&self, axis: usize) -> Option<usize> {
        self.shape.offset_of_dimension(axis).ok()
    }

    fn element(&self, index: usize) -> &T {
        &self[index]
    }
}

/// Infer NumPy's implicit output labels from operand labels.
/// 根据操作数标签推断 NumPy 的隐式输出标签。
pub fn inferred_output_labels(operand_labels: &[&[usize]]) -> Vec<usize> {
    let mut counts = HashMap::new();
    for &label in operand_labels.iter().flat_map(|labels| labels.iter()) {
        *counts.entry(label).or_insert(0usize) += 1;
    }
    let mut output = counts
        .into_iter()
        .filter_map(|(label, count)| (count == 1).then_some(label))
        .collect::<Vec<_>>();
    output.sort_unstable();
    output
}

/// 执行动态多操作数爱因斯坦求和 / Perform dynamic multi-operand Einstein summation
///
/// `operand_labels[i]` 必须与第 `i` 个操作数的秩一致。输出标签决定结果轴顺序，
/// 求和标签先按标签值排列，再根据有效 stride 排列迭代顺序。
/// `operand_labels[i]` must match the rank of operand `i`. Output labels determine result-axis
/// order; summation labels start in label order and are then ordered by effective iterator stride.
pub fn einsum<T, S>(
    operands: &[MultiArray<T, S>],
    operand_labels: &[&[usize]],
    output_labels: &[usize],
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
    S: AbstractShape,
{
    let operands = operands
        .iter()
        .map(|operand| operand as &dyn EinsumOperand<T>)
        .collect::<Vec<_>>();
    einsum_refs(&operands, operand_labels, output_labels)
}

pub(crate) fn einsum_pair<T, S1, S2>(
    left: &MultiArray<T, S1>,
    right: &MultiArray<T, S2>,
    left_labels: &[usize],
    right_labels: &[usize],
    output_labels: &[usize],
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
    S1: AbstractShape,
    S2: AbstractShape,
{
    let operands: [&dyn EinsumOperand<T>; 2] = [left, right];
    einsum_refs(&operands, &[left_labels, right_labels], output_labels)
}

fn einsum_refs<T>(
    operands: &[&dyn EinsumOperand<T>],
    operand_labels: &[&[usize]],
    output_labels: &[usize],
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
{
    if operands.is_empty() {
        return Err(unsupported(
            "Einsum requires at least one operand / 爱因斯坦求和至少需要一个操作数",
        ));
    }
    if operands.len() != operand_labels.len() {
        return Err(unsupported(format!(
            "Operand label count {} does not match operand count {} / 标签数量与操作数数量不一致",
            operand_labels.len(),
            operands.len()
        )));
    }

    let mut label_order = Vec::new();
    let mut label_dimensions = HashMap::new();
    let mut operand_shapes = Vec::with_capacity(operands.len());
    for (operand_index, (operand, labels)) in operands.iter().zip(operand_labels).enumerate() {
        let shape = operand.shape_dimensions()?;
        if labels.len() != shape.len() {
            return Err(EinsumError::DimensionMismatch {
                expected: shape.len(),
                actual: labels.len(),
                message: format!(
                    "Operand {operand_index} label rank does not match its shape / 操作数 {operand_index} 标签秩与形状不一致"
                ),
            });
        }
        let expected_len = checked_product(&shape).ok_or_else(|| {
            unsupported(format!(
                "Operand {operand_index} shape overflows native capacity / 操作数 {operand_index} 形状超出原生容量"
            ))
        })?;
        if expected_len != operand.storage_len() {
            return Err(unsupported(format!(
                "Operand {operand_index} storage length {} does not match shape size {expected_len} / 操作数存储长度与形状大小不一致",
                operand.storage_len()
            )));
        }

        let mut local_dimensions = HashMap::new();
        for (axis, &label) in labels.iter().enumerate() {
            let dimension = shape[axis];
            if let Some(&expected) = local_dimensions.get(&label) {
                if expected != dimension {
                    return Err(EinsumError::IncompatibleShapes {
                        shape1: shape.clone(),
                        shape2: shape.clone(),
                        message: format!(
                            "Repeated index {label} has dimensions {expected} and {dimension} / 重复标签 {label} 的维度不一致"
                        ),
                    });
                }
            } else {
                local_dimensions.insert(label, dimension);
            }
            match label_dimensions.entry(label) {
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(dimension);
                    label_order.push(label);
                }
                std::collections::hash_map::Entry::Occupied(mut entry) => {
                    let expected = *entry.get();
                    if expected == 1 {
                        entry.insert(dimension);
                    } else if dimension != 1 && expected != dimension {
                        return Err(EinsumError::IncompatibleShapes {
                            shape1: operand_shapes
                                .first()
                                .cloned()
                                .unwrap_or_else(|| shape.clone()),
                            shape2: shape.clone(),
                            message: format!(
                                "Collapsing index {label} has dimensions {expected} and {dimension} / 收缩标签 {label} 的维度不一致"
                            ),
                        });
                    }
                }
            }
        }
        operand_shapes.push(shape);
    }

    let mut output_seen = HashSet::with_capacity(output_labels.len());
    for &label in output_labels {
        if !output_seen.insert(label) {
            return Err(unsupported(format!(
                "Output label {label} appears more than once / 输出标签 {label} 重复出现"
            )));
        }
        if !label_dimensions.contains_key(&label) {
            return Err(unsupported(format!(
                "Output label {label} never appears in an input / 输出标签 {label} 未出现在输入中"
            )));
        }
    }

    let mut canonical_sum_labels: Vec<usize> = label_order
        .iter()
        .copied()
        .filter(|label| !output_seen.contains(label))
        .collect();
    // NumPy appends sorted reduction labels after the explicit output labels.
    // NumPy 会把按标签值排序后的求和标签追加到显式输出标签之后。
    canonical_sum_labels.sort_unstable();
    let label_positions: HashMap<usize, usize> = label_order
        .iter()
        .copied()
        .enumerate()
        .map(|(position, label)| (label, position))
        .collect();
    let output_shape: Vec<usize> = output_labels
        .iter()
        .map(|label| label_dimensions[label])
        .collect();

    let input_offsets: Vec<Vec<usize>> = (0..operands.len())
        .map(|operand_index| {
            (0..operand_labels[operand_index].len())
                .map(|axis| {
                    let label = operand_labels[operand_index][axis];
                    if operand_shapes[operand_index][axis] == 1
                        && label_dimensions[&label] != 1
                    {
                        return Ok(0);
                    }
                    operands[operand_index]
                        .dimension_offset(axis)
                        .ok_or_else(|| {
                            unsupported(format!(
                                "Unable to read operand {operand_index} axis {axis} / 无法读取操作数轴偏移"
                            ))
                        })
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;

    // NumPy sorts effective iterator strides before entering the reduction
    // kernel. Reuse that fastest-to-slowest order for Rust accumulation.
    // NumPy 会在进入归约内核前按有效迭代 stride 排序；Rust 累加沿用该从快到慢顺序。
    let (
        sum_labels,
        inner_reduction_labels,
        buffered_contiguous_reduction,
        broadcast_contiguous_operand,
        numpy_buffered_pair_layout,
    ) = ordered_reduction_labels(
        operands.len(),
        operand_labels,
        &input_offsets,
        &label_dimensions,
        output_labels,
        &canonical_sum_labels,
        &output_shape,
    )?;
    let buffered_contiguous_reduction = buffered_contiguous_reduction
        && (TypeId::of::<T>() == TypeId::of::<f16>()
            || TypeId::of::<T>() == TypeId::of::<f32>()
            || TypeId::of::<T>() == TypeId::of::<f64>());
    let sum_shape: Vec<usize> = sum_labels
        .iter()
        .map(|label| label_dimensions[label])
        .collect();
    let canonical_sum_shape: Vec<usize> = canonical_sum_labels
        .iter()
        .map(|label| label_dimensions[label])
        .collect();
    let output_size = checked_product(&output_shape).ok_or_else(|| {
        unsupported("Output shape overflows native capacity / 输出形状超出原生容量")
    })?;
    let sum_size = checked_product(&sum_shape).ok_or_else(|| {
        unsupported("Summation shape overflows native capacity / 求和形状超出原生容量")
    })?;

    let input_positions: Vec<Vec<usize>> = operand_labels
        .iter()
        .map(|labels| labels.iter().map(|label| label_positions[label]).collect())
        .collect();
    let mut result =
        MultiArray::<T, DynShape>::new_with(DynShape::new(output_shape.clone()), T::zero());
    if result.len() != output_size {
        return Err(unsupported(
            "Allocated result length does not match its logical shape / 结果分配长度与逻辑形状不一致",
        ));
    }

    let mut label_coordinates = vec![0usize; label_order.len()];
    let mut sum_coordinates = vec![0usize; sum_shape.len()];
    if let Some(layout) = numpy_buffered_pair_layout.as_ref().filter(|_| {
        TypeId::of::<T>() == TypeId::of::<f32>() || TypeId::of::<T>() == TypeId::of::<f64>()
    }) {
        return numpy_buffered_pair_einsum::<T>(operands, result, layout);
    }
    for output_linear in 0..output_size {
        fill_coordinates(
            output_linear,
            &output_shape,
            &mut label_coordinates,
            output_labels,
            &label_positions,
        )?;

        if sum_labels.is_empty() {
            result[output_linear] = if is_float16::<T>() {
                float_to_half(half_product_at(
                    operands,
                    &input_positions,
                    &input_offsets,
                    &label_coordinates,
                )?)
            } else {
                product_at(
                    operands,
                    &input_positions,
                    &input_offsets,
                    &label_coordinates,
                )?
            };
            continue;
        }

        if let Some(reduction) = broadcast_contiguous_operand.as_ref().filter(|_| {
            sum_size > 0
                && (TypeId::of::<T>() == TypeId::of::<f32>()
                    || TypeId::of::<T>() == TypeId::of::<f64>())
        }) {
            let varying = reduction.varying;
            let factor = 1 - varying;
            let inner_shape: Vec<usize> = reduction
                .inner_labels
                .iter()
                .map(|label| label_dimensions[label])
                .collect();
            let outer_labels: Vec<usize> = sum_labels
                .iter()
                .copied()
                .filter(|label| !reduction.inner_labels.contains(label))
                .collect();
            let outer_shape: Vec<usize> = outer_labels
                .iter()
                .map(|label| label_dimensions[label])
                .collect();
            let inner_size = checked_product(&inner_shape)
                .ok_or_else(|| unsupported("Inner summation shape overflows / 内层求和形状溢出"))?;
            let outer_size = checked_product(&outer_shape)
                .ok_or_else(|| unsupported("Outer summation shape overflows / 外层求和形状溢出"))?;
            let chunk_size = if reduction.buffered { 8192 } else { inner_size };
            let mut outer_coordinates = vec![0; outer_labels.len()];
            for outer_linear in 0..outer_size {
                fill_coordinates_with_positions(
                    outer_linear,
                    &outer_shape,
                    &mut outer_coordinates,
                    &outer_labels,
                    &label_positions,
                    &mut label_coordinates,
                )?;
                let mut start = 0;
                while start < inner_size {
                    let size = chunk_size.min(inner_size - start);
                    let sum = numpy_contiguous_sum_range::<T>(
                        start,
                        size,
                        std::slice::from_ref(&operands[varying]),
                        std::slice::from_ref(&input_positions[varying]),
                        std::slice::from_ref(&input_offsets[varying]),
                        &output_shape,
                        output_labels,
                        output_linear,
                        &inner_shape,
                        &reduction.inner_labels,
                        &label_positions,
                        &mut label_coordinates,
                        &mut sum_coordinates[..inner_shape.len()],
                        T::zero(),
                        true,
                    )?;
                    let value = product_at(
                        std::slice::from_ref(&operands[factor]),
                        std::slice::from_ref(&input_positions[factor]),
                        std::slice::from_ref(&input_offsets[factor]),
                        &label_coordinates,
                    )?;
                    result[output_linear] += value * sum;
                    start += size;
                }
            }
        } else if buffered_contiguous_reduction
            || supports_contiguous_suffix_reduction(
                operands,
                operand_labels,
                &input_offsets,
                &canonical_sum_labels,
                &canonical_sum_shape,
            )
        {
            result[output_linear] = numpy_contiguous_suffix_sum::<T>(
                operands,
                &input_positions,
                &input_offsets,
                &output_shape,
                output_labels,
                output_linear,
                &sum_shape,
                &sum_labels,
                &label_positions,
                &mut label_coordinates,
                &mut sum_coordinates,
                result[output_linear].clone(),
                true,
                buffered_contiguous_reduction,
            )?;
        } else if let Some((chunk_labels, use_numpy_simd)) = common_innermost_reduction_chunk(
            operands,
            operand_labels,
            &sum_labels,
            &label_dimensions,
        ) {
            result[output_linear] = numpy_chunked_sum::<T>(
                operands,
                &input_positions,
                &input_offsets,
                &output_shape,
                output_labels,
                output_linear,
                &sum_labels,
                &chunk_labels,
                &label_dimensions,
                &label_positions,
                &mut label_coordinates,
                &mut sum_coordinates,
                use_numpy_simd,
            )?;
        } else if let Some(chunk_labels) = &inner_reduction_labels {
            // A strided inner reduction produces one partial sum per outer
            // iterator chunk before adding it to the output.
            // 跨步内部归约会先对每个外层迭代块求部分和，再累加到输出。
            result[output_linear] = numpy_chunked_sum::<T>(
                operands,
                &input_positions,
                &input_offsets,
                &output_shape,
                output_labels,
                output_linear,
                &sum_labels,
                chunk_labels,
                &label_dimensions,
                &label_positions,
                &mut label_coordinates,
                &mut sum_coordinates,
                false,
            )?;
        } else {
            let mut accumulator = result[output_linear].clone();
            for sum_linear in 0..sum_size {
                fill_coordinates_with_positions(
                    sum_linear,
                    &sum_shape,
                    &mut sum_coordinates,
                    &sum_labels,
                    &label_positions,
                    &mut label_coordinates,
                )?;
                if is_float16::<T>() {
                    accumulator = float_to_half(
                        half_to_float(accumulator)
                            + half_product_at(
                                operands,
                                &input_positions,
                                &input_offsets,
                                &label_coordinates,
                            )?,
                    );
                } else {
                    accumulator += product_at(
                        operands,
                        &input_positions,
                        &input_offsets,
                        &label_coordinates,
                    )?;
                }
            }
            result[output_linear] = accumulator;
        }
    }

    Ok(result)
}

fn supports_contiguous_suffix_reduction<T>(
    operands: &[&dyn EinsumOperand<T>],
    operand_labels: &[&[usize]],
    input_offsets: &[Vec<usize>],
    sum_labels: &[usize],
    sum_shape: &[usize],
) -> bool {
    if operands.is_empty()
        || operands.len() != operand_labels.len()
        || sum_labels.is_empty()
        || sum_labels.len() != sum_shape.len()
    {
        return false;
    }
    operand_labels
        .iter()
        .enumerate()
        .all(|(operand_index, labels)| {
            if labels.len() < sum_labels.len()
                || &labels[labels.len() - sum_labels.len()..] != sum_labels
            {
                return false;
            }
            if !sum_labels.iter().all(|label| {
                labels
                    .iter()
                    .filter(|candidate| *candidate == label)
                    .count()
                    == 1
            }) {
                return false;
            }
            let first_sum_axis = labels.len() - sum_labels.len();
            labels[first_sum_axis..]
                .iter()
                .zip(sum_shape)
                .enumerate()
                .all(|(offset, (_label, dimension))| {
                    let axis = first_sum_axis + offset;
                    operands[operand_index]
                        .dimension_len(axis)
                        .is_some_and(|actual| actual == *dimension)
                })
                && input_offsets[operand_index][first_sum_axis..]
                    .windows(2)
                    .zip(&sum_shape[1..])
                    .all(|(offsets, inner_dimension)| {
                        offsets[1]
                            .checked_mul(*inner_dimension)
                            .is_some_and(|expected| expected == offsets[0])
                    })
                && input_offsets[operand_index][labels.len() - 1] == 1
        })
}

fn common_innermost_reduction_chunk<T>(
    operands: &[&dyn EinsumOperand<T>],
    operand_labels: &[&[usize]],
    sum_labels: &[usize],
    label_dimensions: &HashMap<usize, usize>,
) -> Option<(Vec<usize>, bool)>
where
    T: 'static,
{
    if let Some(mut chunk_labels) = repeated_sum_unique_suffix_chunk(operand_labels, sum_labels) {
        // NumPy uses its strided scalar reduction when a repeated-axis view is
        // buffered. Preserve that dispatch instead of applying the contiguous
        // SIMD reduction order to the same buffer.
        // 重复轴视图进入缓冲迭代后，NumPy 使用跨步标量归约；此处必须保留该
        // 分派，不能对同一缓冲套用连续内存的 SIMD 归约顺序。
        chunk_labels.reverse();
        return Some((chunk_labels, false));
    }

    let first_labels = *operand_labels.first()?;
    let last_operand_index = operand_labels.len().checked_sub(1)?;
    let last_labels = *operand_labels.get(last_operand_index)?;
    let first_innermost_label = *first_labels.iter().rev().find(|label| {
        label_dimensions
            .get(label)
            .is_some_and(|dimension| *dimension != 1)
    })?;
    let last_innermost_label = *last_labels.iter().rev().find(|label| {
        label_dimensions
            .get(label)
            .is_some_and(|dimension| *dimension != 1)
    })?;
    let selected_labels = if first_innermost_label == last_innermost_label {
        last_labels
    } else if operands.len() == 2
        && sum_labels.contains(&first_innermost_label)
        && sum_labels.contains(&last_innermost_label)
    {
        if TypeId::of::<T>() == TypeId::of::<f32>() {
            last_labels
        } else {
            first_labels
        }
    } else {
        return None;
    };
    let innermost_label = *selected_labels.iter().rev().find(|label| {
        label_dimensions
            .get(label)
            .is_some_and(|dimension| *dimension != 1)
    })?;
    if !sum_labels.contains(&innermost_label) || !label_dimensions.contains_key(&innermost_label) {
        return None;
    }

    let mut chunk_labels = vec![innermost_label];
    if operands
        .iter()
        .zip(operand_labels)
        .any(|(operand, labels)| {
            !chunk_is_physically_contiguous(*operand, labels, &chunk_labels, label_dimensions)
        })
    {
        return None;
    }
    let mut axis = selected_labels
        .iter()
        .rposition(|label| *label == innermost_label)?;
    while axis > 0 {
        let candidate = selected_labels[axis - 1];
        let next_axis = axis - 1;
        if !sum_labels.contains(&candidate) {
            if label_dimensions.get(&candidate).copied() == Some(1) {
                axis = next_axis;
                continue;
            }
            break;
        }
        if chunk_labels.contains(&candidate) {
            break;
        }

        let label_count = selected_labels
            .iter()
            .filter(|label| **label == candidate)
            .count();
        if label_count != 1 {
            break;
        }

        let mut extended = Vec::with_capacity(chunk_labels.len() + 1);
        extended.push(candidate);
        extended.extend_from_slice(&chunk_labels);
        let all_contiguous = operands
            .iter()
            .zip(operand_labels)
            .all(|(operand, labels)| {
                chunk_is_physically_contiguous(*operand, labels, &extended, label_dimensions)
            });
        if !all_contiguous {
            break;
        }

        chunk_labels = extended;
        axis = next_axis;
    }
    chunk_labels.reverse();
    Some((chunk_labels, true))
}

fn repeated_sum_unique_suffix_chunk(
    operand_labels: &[&[usize]],
    sum_labels: &[usize],
) -> Option<Vec<usize>> {
    if operand_labels.len() != 2 || sum_labels.is_empty() {
        return None;
    }

    let has_repeated_sum_label = operand_labels.iter().any(|labels| {
        sum_labels
            .iter()
            .any(|sum_label| labels.iter().filter(|label| *label == sum_label).count() > 1)
    });
    if !has_repeated_sum_label {
        return None;
    }

    let first_labels = *operand_labels.first()?;
    let prefix_len = first_labels
        .iter()
        .take_while(|label| !sum_labels.contains(label))
        .count();
    if prefix_len == first_labels.len()
        || !first_labels[prefix_len..]
            .iter()
            .all(|label| sum_labels.contains(label))
    {
        return None;
    }

    let mut unique_suffix = Vec::new();
    for label in first_labels[prefix_len..].iter().rev() {
        let appears_once = operand_labels.iter().all(|labels| {
            labels
                .iter()
                .filter(|candidate| *candidate == label)
                .count()
                == 1
        });
        if !appears_once {
            break;
        }
        unique_suffix.push(*label);
    }
    unique_suffix.reverse();
    (!unique_suffix.is_empty()).then_some(unique_suffix)
}

fn chunk_is_physically_contiguous<T>(
    operand: &dyn EinsumOperand<T>,
    labels: &[usize],
    chunk_labels: &[usize],
    label_dimensions: &HashMap<usize, usize>,
) -> bool {
    let mut positions = Vec::with_capacity(chunk_labels.len());
    for label in chunk_labels {
        let matching = labels
            .iter()
            .enumerate()
            .filter_map(|(axis, candidate)| (candidate == label).then_some(axis))
            .collect::<Vec<_>>();
        if matching.len() != 1 {
            return false;
        }
        if operand.dimension_len(matching[0]) != label_dimensions.get(label).copied() {
            // A broadcast axis has zero effective stride and cannot use the
            // contiguous pair kernel's accumulation order.
            // 广播轴的有效 stride 为零，不能套用连续双操作数内核的累加顺序。
            return false;
        }
        positions.push(matching[0]);
    }
    for pair in positions.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if left >= right {
            return false;
        }
        for axis in left + 1..right {
            if positions.contains(&axis) {
                continue;
            }
            let Some(dimension) = operand.dimension_len(axis) else {
                return false;
            };
            if dimension != 1 {
                return false;
            }
        }

        let mut factor = 1usize;
        for axis in left + 1..=right {
            let Some(dimension) = operand.dimension_len(axis) else {
                return false;
            };
            let Some(next) = factor.checked_mul(dimension) else {
                return false;
            };
            factor = next;
        }
        let Some(right_offset) = operand.dimension_offset(right) else {
            return false;
        };
        let Some(left_offset) = operand.dimension_offset(left) else {
            return false;
        };
        match right_offset.checked_mul(factor) {
            Some(expected) if expected == left_offset => {}
            _ => return false,
        }
    }
    if let Some(&last_axis) = positions.last() {
        let Some(last_dimension) = operand.dimension_len(last_axis) else {
            return false;
        };
        let Some(last_offset) = operand.dimension_offset(last_axis) else {
            return false;
        };
        if last_dimension > 1 && last_offset != 1 {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn numpy_chunked_sum<T>(
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    output_shape: &[usize],
    output_labels: &[usize],
    output_linear: usize,
    sum_labels: &[usize],
    chunk_labels: &[usize],
    label_dimensions: &HashMap<usize, usize>,
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
    use_numpy_simd: bool,
) -> Result<T, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
{
    let chunk_shape: Vec<usize> = chunk_labels
        .iter()
        .map(|label| label_dimensions[label])
        .collect();
    let outer_sum_labels: Vec<usize> = sum_labels
        .iter()
        .copied()
        .filter(|label| !chunk_labels.contains(label))
        .collect();
    let outer_sum_shape: Vec<usize> = outer_sum_labels
        .iter()
        .map(|label| label_dimensions[label])
        .collect();
    let outer_sum_size = checked_product(&outer_sum_shape).ok_or_else(|| {
        unsupported("Outer summation shape overflows native capacity / 外层求和形状超出原生容量")
    })?;
    let mut outer_coordinates = vec![0usize; outer_sum_labels.len()];

    fill_coordinates(
        output_linear,
        output_shape,
        label_coordinates,
        output_labels,
        label_positions,
    )?;

    let mut accumulator = T::zero();
    for outer_linear in 0..outer_sum_size {
        fill_coordinates_with_positions(
            outer_linear,
            &outer_sum_shape,
            &mut outer_coordinates,
            &outer_sum_labels,
            label_positions,
            label_coordinates,
        )?;
        let chunk_initial = if is_float16::<T>() {
            accumulator.clone()
        } else {
            T::zero()
        };
        let chunk_value = numpy_contiguous_suffix_sum::<T>(
            operands,
            input_positions,
            input_offsets,
            output_shape,
            output_labels,
            output_linear,
            &chunk_shape,
            chunk_labels,
            label_positions,
            label_coordinates,
            &mut sum_coordinates[..chunk_shape.len()],
            chunk_initial,
            use_numpy_simd,
            false,
        )?;
        if is_float16::<T>() {
            // NumPy keeps the unrounded f32 inner-loop accumulator when it
            // combines a float16 kernel result with the existing output.
            // 将 float16 内核结果与已有输出合并时，NumPy 保留未舍入的 f32
            // 内层累加值，只写回一次半精度结果。
            accumulator = chunk_value;
        } else {
            accumulator += chunk_value;
        }
    }
    Ok(accumulator)
}

#[allow(clippy::too_many_arguments)]
fn numpy_contiguous_suffix_sum<T>(
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    output_shape: &[usize],
    output_labels: &[usize],
    output_linear: usize,
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
    initial: T,
    use_numpy_simd: bool,
    buffered_contiguous_reduction: bool,
) -> Result<T, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
{
    if is_float16::<T>() {
        return numpy_contiguous_half_suffix_sum(
            operands,
            input_positions,
            input_offsets,
            output_shape,
            output_labels,
            output_linear,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
            initial,
            buffered_contiguous_reduction,
        );
    }
    let sum_size = checked_product(sum_shape).ok_or_else(|| {
        unsupported("Summation shape overflows native capacity / 求和形状超出原生容量")
    })?;
    let chunk_size = if buffered_contiguous_reduction {
        8192
    } else {
        sum_size.max(1)
    };
    let mut accumulator = initial;
    let mut start = 0;
    loop {
        let size = chunk_size.min(sum_size - start);
        accumulator = numpy_contiguous_sum_range::<T>(
            start,
            size,
            operands,
            input_positions,
            input_offsets,
            output_shape,
            output_labels,
            output_linear,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
            accumulator,
            use_numpy_simd,
        )?;
        start += size;
        if start == sum_size {
            return Ok(accumulator);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn numpy_contiguous_half_suffix_sum<T>(
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    output_shape: &[usize],
    output_labels: &[usize],
    output_linear: usize,
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
    initial: T,
    buffered_contiguous_reduction: bool,
) -> Result<T, EinsumError>
where
    T: Clone + Mul<Output = T> + 'static,
{
    let sum_size = checked_product(sum_shape).ok_or_else(|| {
        unsupported("Summation shape overflows native capacity / 求和形状超出原生容量")
    })?;
    let chunk_size = if buffered_contiguous_reduction {
        8192
    } else {
        sum_size.max(1)
    };
    let mut accumulator = initial;
    let mut start = 0;
    loop {
        let size = chunk_size.min(sum_size - start);
        let partial = numpy_contiguous_half_sum_range(
            start,
            size,
            operands,
            input_positions,
            input_offsets,
            output_shape,
            output_labels,
            output_linear,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        accumulator = float_to_half(half_to_float(accumulator) + partial);
        start += size;
        if start == sum_size {
            return Ok(accumulator);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn numpy_contiguous_half_sum_range<T>(
    start: usize,
    size: usize,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    output_shape: &[usize],
    output_labels: &[usize],
    output_linear: usize,
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
) -> Result<f32, EinsumError>
where
    T: Clone + Mul<Output = T> + 'static,
{
    fill_coordinates(
        output_linear,
        output_shape,
        label_coordinates,
        output_labels,
        label_positions,
    )?;
    let operand_strides = input_offsets
        .iter()
        .map(|offsets| {
            offsets.last().copied().ok_or_else(|| {
                unsupported("Contiguous operand has no innermost axis / 连续操作数缺少最内轴")
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    if operands.len() == 1 && operand_strides == [1] {
        return numpy_half_grouped_sum(
            start,
            size,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        );
    }

    if operands.len() == 2 && operand_strides == [1, 1] {
        return numpy_half_grouped_product_sum(
            start,
            size,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        );
    }

    if operands.len() == 2 && (operand_strides == [1, 0] || operand_strides == [0, 1]) {
        let varying = usize::from(operand_strides[0] == 0);
        let factor = 1 - varying;
        let sum = numpy_half_grouped_sum(
            start,
            size,
            &operands[varying..=varying],
            &input_positions[varying..=varying],
            &input_offsets[varying..=varying],
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        fill_coordinates_with_positions(
            start,
            sum_shape,
            sum_coordinates,
            sum_labels,
            label_positions,
            label_coordinates,
        )?;
        let factor_value = half_operand_element_f32(
            operands[factor],
            &input_positions[factor],
            &input_offsets[factor],
            label_coordinates,
        )?;
        return Ok(factor_value * sum);
    }

    let mut accumulator = 0.0f32;
    for offset in 0..size {
        accumulator += numpy_half_product_at(
            start + offset,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
    }
    Ok(accumulator)
}

#[allow(clippy::too_many_arguments)]
fn numpy_half_grouped_sum<T>(
    start: usize,
    size: usize,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
) -> Result<f32, EinsumError>
where
    T: Clone + Mul<Output = T> + 'static,
{
    let mut accumulator = 0.0f32;
    let mut offset = 0usize;
    while offset + 4 < size {
        let first = numpy_half_product_at(
            start + offset,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        let second = numpy_half_product_at(
            start + offset + 1,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        let third = numpy_half_product_at(
            start + offset + 2,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        let fourth = numpy_half_product_at(
            start + offset + 3,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        accumulator += (first + second) + (third + fourth);
        offset += 4;
    }
    while offset < size {
        accumulator += numpy_half_product_at(
            start + offset,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        offset += 1;
    }
    Ok(accumulator)
}

#[allow(clippy::too_many_arguments)]
fn numpy_half_grouped_product_sum<T>(
    start: usize,
    size: usize,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
) -> Result<f32, EinsumError>
where
    T: Clone + Mul<Output = T> + 'static,
{
    let mut accumulator = 0.0f32;
    let mut offset = 0usize;
    while offset + 4 <= size {
        let first = numpy_half_product_at(
            start + offset,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        let second = numpy_half_product_at(
            start + offset + 1,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        let third = numpy_half_product_at(
            start + offset + 2,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        let fourth = numpy_half_product_at(
            start + offset + 3,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        accumulator += ((first + second) + third) + fourth;
        offset += 4;
    }
    while offset < size {
        accumulator += numpy_half_product_at(
            start + offset,
            operands,
            input_positions,
            input_offsets,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
        )?;
        offset += 1;
    }
    Ok(accumulator)
}

#[allow(clippy::too_many_arguments)]
fn numpy_contiguous_sum_range<T>(
    start: usize,
    size: usize,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    output_shape: &[usize],
    output_labels: &[usize],
    output_linear: usize,
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
    initial: T,
    use_numpy_simd: bool,
) -> Result<T, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
{
    if use_numpy_simd && TypeId::of::<T>() == TypeId::of::<f32>() && operands.len() == 1 {
        let value = numpy_contiguous_single_sum::<T, f32, 4>(
            start,
            size,
            unsafe { exact_transmute(initial) },
            operands,
            input_positions,
            input_offsets,
            output_shape,
            output_labels,
            output_linear,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
            0.0,
            f32::add,
            reduce_lanes_4,
        )?;
        return Ok(unsafe { exact_transmute(value) });
    }
    if use_numpy_simd && TypeId::of::<T>() == TypeId::of::<f32>() && operands.len() == 2 {
        let value = numpy_contiguous_pair_sum::<T, f32, 4>(
            start,
            size,
            unsafe { exact_transmute(initial) },
            operands,
            input_positions,
            input_offsets,
            output_shape,
            output_labels,
            output_linear,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
            0.0,
            f32::add,
            reduce_lanes_4,
        )?;
        return Ok(unsafe { exact_transmute(value) });
    }
    if use_numpy_simd && TypeId::of::<T>() == TypeId::of::<f64>() && operands.len() == 1 {
        let value = numpy_contiguous_single_sum::<T, f64, 2>(
            start,
            size,
            unsafe { exact_transmute(initial) },
            operands,
            input_positions,
            input_offsets,
            output_shape,
            output_labels,
            output_linear,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
            0.0,
            f64::add,
            reduce_lanes_2,
        )?;
        return Ok(unsafe { exact_transmute(value) });
    }
    if use_numpy_simd && TypeId::of::<T>() == TypeId::of::<f64>() && operands.len() == 2 {
        let value = numpy_contiguous_pair_sum::<T, f64, 2>(
            start,
            size,
            unsafe { exact_transmute(initial) },
            operands,
            input_positions,
            input_offsets,
            output_shape,
            output_labels,
            output_linear,
            sum_shape,
            sum_labels,
            label_positions,
            label_coordinates,
            sum_coordinates,
            0.0,
            f64::add,
            reduce_lanes_2,
        )?;
        return Ok(unsafe { exact_transmute(value) });
    }
    numpy_contiguous_scalar_sum::<T>(
        start,
        size,
        initial,
        operands,
        input_positions,
        input_offsets,
        output_shape,
        output_labels,
        output_linear,
        sum_shape,
        sum_labels,
        label_positions,
        label_coordinates,
        sum_coordinates,
    )
}

#[allow(clippy::too_many_arguments)]
fn numpy_contiguous_pair_sum<T, F, const LANES: usize>(
    reduction_start: usize,
    reduction_size: usize,
    initial: F,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    output_shape: &[usize],
    output_labels: &[usize],
    output_linear: usize,
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
    zero: F,
    add: fn(F, F) -> F,
    reduce: fn([F; LANES]) -> F,
) -> Result<F, EinsumError>
where
    T: Clone + Mul<Output = T> + 'static,
    F: Copy + 'static,
{
    if TypeId::of::<T>() != TypeId::of::<F>() {
        return Err(unsupported(
            "Floating-lane kernel requires identical source and accumulator types / 浮点 lane 内核要求源类型与累加类型一致",
        ));
    }
    if LANES == 0 {
        return Err(unsupported(
            "Floating-lane width must be positive / 浮点 lane 宽度必须为正整数",
        ));
    }

    fill_coordinates(
        output_linear,
        output_shape,
        label_coordinates,
        output_labels,
        label_positions,
    )?;

    let mut accumulator = [zero; LANES];
    let unrolled_width = LANES
        .checked_mul(4)
        .ok_or_else(|| unsupported("Floating-lane width overflows / 浮点 lane 宽度溢出"))?;
    let mut sum_offset = 0usize;
    while sum_offset + unrolled_width <= reduction_size {
        for (lane, lane_accumulator) in accumulator.iter_mut().enumerate() {
            let mut value = *lane_accumulator;
            for chunk in (0..4).rev() {
                let linear = reduction_start + sum_offset + chunk * LANES + lane;
                let product = numpy_product_at::<T, F>(
                    linear,
                    operands,
                    input_positions,
                    input_offsets,
                    sum_shape,
                    sum_labels,
                    label_positions,
                    label_coordinates,
                    sum_coordinates,
                )?;
                value = add(product, value);
            }
            *lane_accumulator = value;
        }
        sum_offset += unrolled_width;
    }

    while sum_offset < reduction_size {
        let lane_count = LANES.min(reduction_size - sum_offset);
        let previous = accumulator;
        for lane in 0..LANES {
            let product = if lane < lane_count {
                numpy_product_at::<T, F>(
                    reduction_start + sum_offset + lane,
                    operands,
                    input_positions,
                    input_offsets,
                    sum_shape,
                    sum_labels,
                    label_positions,
                    label_coordinates,
                    sum_coordinates,
                )?
            } else {
                zero
            };
            accumulator[lane] = add(product, previous[lane]);
        }
        sum_offset += lane_count;
    }

    Ok(add(initial, reduce(accumulator)))
}

#[allow(clippy::too_many_arguments)]
fn numpy_contiguous_single_sum<T, F, const LANES: usize>(
    reduction_start: usize,
    reduction_size: usize,
    initial: F,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    output_shape: &[usize],
    output_labels: &[usize],
    output_linear: usize,
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
    zero: F,
    add: fn(F, F) -> F,
    reduce: fn([F; LANES]) -> F,
) -> Result<F, EinsumError>
where
    T: Clone + Mul<Output = T> + 'static,
    F: Copy + 'static,
{
    if TypeId::of::<T>() != TypeId::of::<F>() {
        return Err(unsupported(
            "Floating-lane kernel requires identical source and accumulator types / 浮点 lane 内核要求源类型与累加类型一致",
        ));
    }
    if LANES == 0 {
        return Err(unsupported(
            "Floating-lane width must be positive / 浮点 lane 宽度必须为正整数",
        ));
    }
    fill_coordinates(
        output_linear,
        output_shape,
        label_coordinates,
        output_labels,
        label_positions,
    )?;

    let mut accumulator = [zero; LANES];
    let unrolled_width = LANES
        .checked_mul(4)
        .ok_or_else(|| unsupported("Floating-lane width overflows / 浮点 lane 宽度溢出"))?;
    let mut sum_offset = 0usize;
    while sum_offset + unrolled_width <= reduction_size {
        for (lane, lane_accumulator) in accumulator.iter_mut().enumerate() {
            let vector_0 = numpy_product_at::<T, F>(
                reduction_start + sum_offset + lane,
                operands,
                input_positions,
                input_offsets,
                sum_shape,
                sum_labels,
                label_positions,
                label_coordinates,
                sum_coordinates,
            )?;
            let vector_1 = numpy_product_at::<T, F>(
                reduction_start + sum_offset + LANES + lane,
                operands,
                input_positions,
                input_offsets,
                sum_shape,
                sum_labels,
                label_positions,
                label_coordinates,
                sum_coordinates,
            )?;
            let vector_2 = numpy_product_at::<T, F>(
                reduction_start + sum_offset + 2 * LANES + lane,
                operands,
                input_positions,
                input_offsets,
                sum_shape,
                sum_labels,
                label_positions,
                label_coordinates,
                sum_coordinates,
            )?;
            let vector_3 = numpy_product_at::<T, F>(
                reduction_start + sum_offset + 3 * LANES + lane,
                operands,
                input_positions,
                input_offsets,
                sum_shape,
                sum_labels,
                label_positions,
                label_coordinates,
                sum_coordinates,
            )?;
            let first_pair = add(vector_0, vector_1);
            let second_pair = add(vector_2, vector_3);
            let group = add(first_pair, second_pair);
            *lane_accumulator = add(group, *lane_accumulator);
        }
        sum_offset += unrolled_width;
    }

    while sum_offset < reduction_size {
        let lane_count = LANES.min(reduction_size - sum_offset);
        let previous = accumulator;
        for lane in 0..LANES {
            let value = if lane < lane_count {
                numpy_product_at::<T, F>(
                    reduction_start + sum_offset + lane,
                    operands,
                    input_positions,
                    input_offsets,
                    sum_shape,
                    sum_labels,
                    label_positions,
                    label_coordinates,
                    sum_coordinates,
                )?
            } else {
                zero
            };
            accumulator[lane] = add(value, previous[lane]);
        }
        sum_offset += lane_count;
    }

    Ok(add(reduce(accumulator), initial))
}

#[allow(clippy::too_many_arguments)]
fn numpy_contiguous_scalar_sum<T>(
    reduction_start: usize,
    reduction_size: usize,
    initial: T,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    output_shape: &[usize],
    output_labels: &[usize],
    output_linear: usize,
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
) -> Result<T, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign,
{
    fill_coordinates(
        output_linear,
        output_shape,
        label_coordinates,
        output_labels,
        label_positions,
    )?;
    let mut accumulator = T::zero();
    for offset in 0..reduction_size {
        fill_coordinates_with_positions(
            reduction_start + offset,
            sum_shape,
            sum_coordinates,
            sum_labels,
            label_positions,
            label_coordinates,
        )?;
        accumulator += product_at(operands, input_positions, input_offsets, label_coordinates)?;
    }
    Ok(accumulator + initial)
}

#[allow(clippy::too_many_arguments)]
fn numpy_buffered_pair_einsum<T>(
    operands: &[&dyn EinsumOperand<T>],
    mut result: MultiArray<T, DynShape>,
    layout: &NumpyBufferedPairLayout,
) -> Result<MultiArray<T, DynShape>, EinsumError>
where
    T: Clone + Zero + Add<Output = T> + Mul<Output = T> + AddAssign + 'static,
{
    if operands.len() != 2 {
        return Err(unsupported(
            "Buffered pair einsum requires two operands / 缓冲双操作数爱因斯坦求和需要两个操作数",
        ));
    }
    let total_size = layout
        .axes
        .iter()
        .try_fold(1usize, |size, axis| size.checked_mul(axis.shape))
        .ok_or_else(|| unsupported("Iterator size overflows native capacity / 迭代大小溢出"))?;
    let mut axis_coordinates = vec![0usize; layout.axes.len()];
    let mut first_values = Vec::with_capacity(layout.chunk_size.min(total_size));
    let mut second_values = Vec::with_capacity(layout.chunk_size.min(total_size));
    let mut output_offsets = Vec::with_capacity(layout.chunk_size.min(total_size));

    if total_size == 0 {
        return Ok(result);
    }
    let outer_count = total_size / layout.group_size;
    for outer in 0..outer_count {
        let group_start = outer * layout.group_size;
        let mut inner_start = 0usize;
        while inner_start < layout.group_size {
            let count = layout.chunk_size.min(layout.group_size - inner_start);
            let start = group_start + inner_start;
            first_values.clear();
            second_values.clear();
            output_offsets.clear();

            let mut first_raw_offset = 0usize;
            let mut second_raw_offset = 0usize;
            let mut physical_output_raw_offset = 0usize;
            let mut first_constant = true;
            let mut second_constant = true;
            let mut output_constant = true;
            for index in 0..count {
                fill_axis_coordinates(start + index, &layout.axes, &mut axis_coordinates)?;
                let first_offset = axis_offset(&layout.axes, &axis_coordinates, 0)?;
                let second_offset = axis_offset(&layout.axes, &axis_coordinates, 1)?;
                let physical_output_offset = axis_offset(&layout.axes, &axis_coordinates, 2)?;
                let output_offset = weighted_axis_offset(&layout.axes, &axis_coordinates)?;
                if index == 0 {
                    first_raw_offset = first_offset;
                    second_raw_offset = second_offset;
                    physical_output_raw_offset = physical_output_offset;
                } else {
                    first_constant &= first_offset == first_raw_offset;
                    second_constant &= second_offset == second_raw_offset;
                    output_constant &= physical_output_offset == physical_output_raw_offset;
                }
                first_values.push(operands[0].element(first_offset).clone());
                second_values.push(operands[1].element(second_offset).clone());
                output_offsets.push(output_offset);
            }

            let first_stride = if first_constant {
                0
            } else {
                layout.inner_strides[0]
            };
            let second_stride = if second_constant {
                0
            } else {
                layout.inner_strides[1]
            };
            let output_stride = if output_constant {
                0
            } else {
                layout.inner_strides[2]
            };

            if TypeId::of::<T>() == TypeId::of::<f32>() {
                let first: Vec<f32> = first_values
                    .iter()
                    .cloned()
                    .map(|value| unsafe { exact_transmute(value) })
                    .collect();
                let second: Vec<f32> = second_values
                    .iter()
                    .cloned()
                    .map(|value| unsafe { exact_transmute(value) })
                    .collect();
                numpy_buffered_pair_chunk::<T, f32, 4>(
                    &first,
                    &second,
                    first_stride,
                    second_stride,
                    output_stride,
                    &output_offsets,
                    &mut result,
                    0.0,
                    f32::add,
                    reduce_lanes_4,
                )?;
            } else {
                let first: Vec<f64> = first_values
                    .iter()
                    .cloned()
                    .map(|value| unsafe { exact_transmute(value) })
                    .collect();
                let second: Vec<f64> = second_values
                    .iter()
                    .cloned()
                    .map(|value| unsafe { exact_transmute(value) })
                    .collect();
                numpy_buffered_pair_chunk::<T, f64, 2>(
                    &first,
                    &second,
                    first_stride,
                    second_stride,
                    output_stride,
                    &output_offsets,
                    &mut result,
                    0.0,
                    f64::add,
                    reduce_lanes_2,
                )?;
            }
            inner_start += count;
        }
    }
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
fn numpy_buffered_pair_chunk<T, F, const LANES: usize>(
    first: &[F],
    second: &[F],
    first_stride: usize,
    second_stride: usize,
    output_stride: usize,
    output_offsets: &[usize],
    result: &mut MultiArray<T, DynShape>,
    zero: F,
    add: fn(F, F) -> F,
    reduce: fn([F; LANES]) -> F,
) -> Result<(), EinsumError>
where
    T: Clone + 'static,
    F: Copy + 'static + Add<Output = F> + Mul<Output = F>,
{
    if TypeId::of::<T>() != TypeId::of::<F>() {
        return Err(unsupported(
            "Buffered pair kernel type mismatch / 缓冲双操作数内核类型不一致",
        ));
    }
    if first.len() != second.len() || first.len() != output_offsets.len() {
        return Err(unsupported(
            "Buffered pair kernel lengths do not match / 缓冲双操作数内核长度不一致",
        ));
    }
    if first.is_empty() {
        return Ok(());
    }

    if output_stride != 0 {
        for ((&left, &right), &output_offset) in first.iter().zip(second).zip(output_offsets) {
            let product = left * right;
            let current: F = unsafe { exact_transmute(result[output_offset].clone()) };
            result[output_offset] = unsafe { exact_transmute(add(product, current)) };
        }
        return Ok(());
    }

    let output_offset = output_offsets[0];
    let chunk = match (first_stride, second_stride) {
        (1, 1) => numpy_buffered_pair_sum::<F, LANES>(first, second, zero, add, reduce)?,
        (0, 1) => {
            let sum = numpy_buffered_single_sum::<F, LANES>(second, zero, add, reduce)?;
            first[0] * sum
        }
        (1, 0) => {
            let sum = numpy_buffered_single_sum::<F, LANES>(first, zero, add, reduce)?;
            sum * second[0]
        }
        _ => {
            let mut sum = zero;
            for (&left, &right) in first.iter().zip(second) {
                sum = add(left * right, sum);
            }
            sum
        }
    };
    let current: F = unsafe { exact_transmute(result[output_offset].clone()) };
    result[output_offset] = unsafe { exact_transmute(add(chunk, current)) };
    Ok(())
}

fn numpy_buffered_pair_sum<F, const LANES: usize>(
    first: &[F],
    second: &[F],
    zero: F,
    add: fn(F, F) -> F,
    reduce: fn([F; LANES]) -> F,
) -> Result<F, EinsumError>
where
    F: Copy + Add<Output = F> + Mul<Output = F>,
{
    if LANES == 0 {
        return Err(unsupported(
            "Floating-lane width must be positive / 浮点 lane 宽度必须为正整数",
        ));
    }
    let mut accumulator = [zero; LANES];
    let unrolled_width = LANES
        .checked_mul(4)
        .ok_or_else(|| unsupported("Floating-lane width overflows / 浮点 lane 宽度溢出"))?;
    let mut offset = 0usize;
    while offset + unrolled_width <= first.len() {
        for (lane, lane_accumulator) in accumulator.iter_mut().enumerate() {
            let mut value = *lane_accumulator;
            for group in (0..4).rev() {
                let index = offset + group * LANES + lane;
                value = add(first[index] * second[index], value);
            }
            *lane_accumulator = value;
        }
        offset += unrolled_width;
    }
    while offset < first.len() {
        let previous = accumulator;
        let lane_count = LANES.min(first.len() - offset);
        for lane in 0..LANES {
            let product = if lane < lane_count {
                first[offset + lane] * second[offset + lane]
            } else {
                zero
            };
            accumulator[lane] = add(product, previous[lane]);
        }
        offset += lane_count;
    }
    Ok(reduce(accumulator))
}

fn numpy_buffered_single_sum<F, const LANES: usize>(
    values: &[F],
    zero: F,
    add: fn(F, F) -> F,
    reduce: fn([F; LANES]) -> F,
) -> Result<F, EinsumError>
where
    F: Copy + Add<Output = F>,
{
    if LANES == 0 {
        return Err(unsupported(
            "Floating-lane width must be positive / 浮点 lane 宽度必须为正整数",
        ));
    }
    let mut accumulator = [zero; LANES];
    let unrolled_width = LANES
        .checked_mul(4)
        .ok_or_else(|| unsupported("Floating-lane width overflows / 浮点 lane 宽度溢出"))?;
    let mut offset = 0usize;
    while offset + unrolled_width <= values.len() {
        for (lane, lane_accumulator) in accumulator.iter_mut().enumerate() {
            let first_pair = add(values[offset + lane], values[offset + LANES + lane]);
            let second_pair = add(
                values[offset + 2 * LANES + lane],
                values[offset + 3 * LANES + lane],
            );
            *lane_accumulator = add(add(first_pair, second_pair), *lane_accumulator);
        }
        offset += unrolled_width;
    }
    while offset < values.len() {
        let previous = accumulator;
        let lane_count = LANES.min(values.len() - offset);
        for lane in 0..LANES {
            let value = if lane < lane_count {
                values[offset + lane]
            } else {
                zero
            };
            accumulator[lane] = add(value, previous[lane]);
        }
        offset += lane_count;
    }
    Ok(reduce(accumulator))
}

fn fill_axis_coordinates(
    linear: usize,
    axes: &[IterationAxis],
    coordinates: &mut [usize],
) -> Result<(), EinsumError> {
    let mut remaining = linear;
    for (axis, coordinate) in axes.iter().zip(coordinates) {
        *coordinate = remaining % axis.shape;
        remaining /= axis.shape;
    }
    Ok(())
}

fn axis_offset(
    axes: &[IterationAxis],
    coordinates: &[usize],
    metadata_index: usize,
) -> Result<usize, EinsumError> {
    let mut linear = 0usize;
    for (axis, coordinate) in axes.iter().zip(coordinates) {
        let coordinate_offset = axis.strides[metadata_index]
            .checked_mul(*coordinate)
            .ok_or_else(|| {
                unsupported("Operand coordinate overflows native capacity / 操作数坐标溢出")
            })?;
        linear = linear.checked_add(coordinate_offset).ok_or_else(|| {
            unsupported("Operand linear index overflows native capacity / 操作数线性索引溢出")
        })?;
    }
    Ok(linear)
}

fn weighted_axis_offset(
    axes: &[IterationAxis],
    coordinates: &[usize],
) -> Result<usize, EinsumError> {
    if axes.len() != coordinates.len() {
        return Err(unsupported(
            "Weighted axis metadata does not match / 加权轴元数据不一致",
        ));
    }
    let mut linear = 0usize;
    for (axis, &coordinate) in axes.iter().zip(coordinates) {
        let mut coordinate = coordinate;
        for component in &axis.logical_output_components {
            if component.shape == 0 {
                coordinate = 0;
                continue;
            }
            let component_coordinate = coordinate % component.shape;
            coordinate /= component.shape;
            let coordinate_offset = component
                .stride
                .checked_mul(component_coordinate)
                .ok_or_else(|| {
                    unsupported("Weighted coordinate overflows native capacity / 加权坐标溢出")
                })?;
            linear = linear.checked_add(coordinate_offset).ok_or_else(|| {
                unsupported("Weighted linear index overflows native capacity / 加权线性索引溢出")
            })?;
        }
    }
    Ok(linear)
}

#[allow(clippy::too_many_arguments)]
fn numpy_product_at<T, F>(
    sum_linear: usize,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
) -> Result<F, EinsumError>
where
    T: Clone + Mul<Output = T> + 'static,
    F: 'static,
{
    fill_coordinates_with_positions(
        sum_linear,
        sum_shape,
        sum_coordinates,
        sum_labels,
        label_positions,
        label_coordinates,
    )?;
    let product = product_at(operands, input_positions, input_offsets, label_coordinates)?;
    debug_assert_eq!(TypeId::of::<T>(), TypeId::of::<F>());
    // 调用方已用 TypeId 验证具体类型；两者尺寸和对齐因此完全相同。
    // The caller proves the concrete type with TypeId, so size and alignment are identical.
    Ok(unsafe { exact_transmute(product) })
}

fn reduce_lanes_4(values: [f32; 4]) -> f32 {
    (values[0] + values[1]) + (values[2] + values[3])
}

fn reduce_lanes_2(values: [f64; 2]) -> f64 {
    values[0] + values[1]
}

unsafe fn exact_transmute<T, U>(value: T) -> U
where
    T: 'static,
    U: 'static,
{
    debug_assert_eq!(TypeId::of::<T>(), TypeId::of::<U>());
    debug_assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<U>());
    // 调用方已用 TypeId 验证具体类型；两者尺寸和对齐因此完全相同。
    // The caller proves the concrete type with TypeId, so size and alignment are identical.
    unsafe { std::mem::transmute_copy(&value) }
}

#[derive(Clone)]
struct IterationAxis {
    shape: usize,
    strides: Vec<usize>,
    labels: Vec<usize>,
    logical_output_components: Vec<LogicalOutputComponent>,
}

#[derive(Clone)]
struct LogicalOutputComponent {
    shape: usize,
    stride: usize,
}

struct BroadcastContiguousReduction {
    varying: usize,
    inner_labels: Vec<usize>,
    buffered: bool,
}

struct NumpyBufferedPairLayout {
    axes: Vec<IterationAxis>,
    chunk_size: usize,
    group_size: usize,
    inner_strides: Vec<usize>,
}

fn ordered_reduction_labels(
    operand_count: usize,
    operand_labels: &[&[usize]],
    input_offsets: &[Vec<usize>],
    label_dimensions: &HashMap<usize, usize>,
    output_labels: &[usize],
    canonical_sum_labels: &[usize],
    output_shape: &[usize],
) -> Result<
    (
        Vec<usize>,
        Option<Vec<usize>>,
        bool,
        Option<BroadcastContiguousReduction>,
        Option<NumpyBufferedPairLayout>,
    ),
    EinsumError,
> {
    if operand_count != operand_labels.len() || operand_count != input_offsets.len() {
        return Err(unsupported(
            "Iterator operand metadata does not match / 迭代器操作数元数据不一致",
        ));
    }

    let mut iter_labels = output_labels.to_vec();
    iter_labels.extend_from_slice(canonical_sum_labels);
    let mut axes = Vec::with_capacity(iter_labels.len());
    for &label in iter_labels.iter().rev() {
        let dimension = label_dimensions.get(&label).copied().ok_or_else(|| {
            unsupported(format!(
                "Iterator label {label} has no dimension / 迭代标签 {label} 缺少维度"
            ))
        })?;
        let mut strides = Vec::with_capacity(operand_count + 1);
        for operand_index in 0..operand_count {
            let mut stride = 0usize;
            for (axis, candidate) in operand_labels[operand_index].iter().enumerate() {
                if *candidate == label {
                    stride = stride.checked_add(input_offsets[operand_index][axis]).ok_or_else(
                        || {
                            unsupported(format!(
                                "Iterator stride overflows for label {label} / 标签 {label} 的迭代 stride 溢出"
                            ))
                        },
                    )?;
                }
            }
            // NpyIter treats singleton axes as broadcast axes even when the
            // source view reports a non-zero physical stride.
            // NpyIter 会把单例轴当作广播轴，即使源视图给出非零物理 stride。
            strides.push((dimension != 1).then_some(stride).unwrap_or(0));
        }

        strides.push(0);
        let logical_output_stride = output_labels
            .iter()
            .position(|candidate| *candidate == label)
            .map(|axis| shape_stride(output_shape, axis))
            .transpose()?
            .unwrap_or(0);
        axes.push(IterationAxis {
            shape: dimension,
            strides,
            labels: vec![label],
            logical_output_components: vec![LogicalOutputComponent {
                shape: dimension,
                stride: logical_output_stride,
            }],
        });
    }

    // NpyIter first orders the input strides, then allocates the output in that
    // iterator order, and finally performs a second stable sort including the
    // allocated output stride.
    // NpyIter 先排列输入 stride，再按该迭代顺序分配输出，最后用分配后的
    // 输出 stride 再做一次稳定排序。
    sort_iteration_axes(&mut axes);
    let mut output_stride = 1usize;
    for axis in &mut axes {
        if axis
            .labels
            .iter()
            .any(|label| output_labels.contains(label))
        {
            axis.strides[operand_count] = output_stride;
            output_stride = output_stride.checked_mul(axis.shape).ok_or_else(|| {
                unsupported("Allocated output stride overflows / 自动输出 stride 溢出")
            })?;
        }
    }
    sort_iteration_axes(&mut axes);
    let sum_labels = axes
        .iter()
        .flat_map(|axis| axis.labels.iter().copied())
        .filter(|label| canonical_sum_labels.contains(label))
        .collect();
    let axes = coalesce_iteration_axes(axes);
    let numpy_buffered_pair_layout =
        numpy_buffered_pair_layout(operand_count, &axes, canonical_sum_labels)?;
    // NumPy's single-axis buffered iterator limits each contiguous reduction call to 8192 items.
    // NumPy 的单轴缓冲迭代器将每次连续归约限制为 8192 项。
    let buffered_contiguous_reduction = operand_count == 1
        && output_labels.is_empty()
        && axes.len() == 1
        && axes[0].strides[0] == 1;
    // NumPy sums the contiguous operand before multiplying a zero-stride operand.
    // NumPy 先对连续操作数求和，再乘以零 stride 操作数。
    let output_only_axes = (2..=3).contains(&axes.len())
        && axes[1..]
            .iter()
            .flat_map(|axis| &axis.labels)
            .all(|label| output_labels.contains(label));
    // 仅接受已验证的三轴外层归约布局；更复杂的布局可能改变缓冲顺序。
    // Accept only the verified three-axis outer reduction; more complex layouts may buffer differently.
    let is_output_axis = |axis: &IterationAxis| {
        axis.shape > 1
            && axis
                .labels
                .iter()
                .all(|label| output_labels.contains(label))
    };
    let is_outer_sum_axis = |axis: &IterationAxis| {
        axis.labels
            .iter()
            .all(|label| canonical_sum_labels.contains(label))
            && axis.strides[0] != 0
            && axis.strides[1] != 0
    };
    let single_outer_reduction = operand_count == 2
        && axes.len() == 3
        && ((is_output_axis(&axes[1]) && is_outer_sum_axis(&axes[2]))
            || (is_outer_sum_axis(&axes[1]) && is_output_axis(&axes[2])));
    // 四轴布局需要按缓冲区边界切分最内层归约。
    // The four-axis layout requires the innermost reduction to respect buffer boundaries.
    let two_outer_reductions = operand_count == 2
        && axes.len() == 4
        && is_output_axis(&axes[1])
        && is_outer_sum_axis(&axes[2])
        && axes[3]
            .labels
            .iter()
            .all(|label| canonical_sum_labels.contains(label))
        && match (axes[0].strides[0], axes[0].strides[1]) {
            (1, 0) => axes[3].strides[0] != 0 && axes[3].strides[1] == 0,
            (0, 1) => axes[3].strides[0] == 0 && axes[3].strides[1] != 0,
            _ => false,
        };
    let broadcast_contiguous_operand = if operand_count == 2
        && ((axes.len() == 1 && output_labels.is_empty())
            || output_only_axes
            || single_outer_reduction
            || two_outer_reductions)
        && axes[0].strides[2] == 0
        && axes[0]
            .labels
            .iter()
            .all(|label| canonical_sum_labels.contains(label))
    {
        let varying = match (axes[0].strides[0], axes[0].strides[1]) {
            (1, 0) => Some(0),
            (0, 1) => Some(1),
            _ => None,
        };
        varying.map(|varying| BroadcastContiguousReduction {
            varying,
            inner_labels: axes[0].labels.clone(),
            buffered: axes.len() == 1 || two_outer_reductions,
        })
    } else {
        None
    };
    let inner_reduction_labels = inner_reduction_labels(axes, canonical_sum_labels, operand_count);
    Ok((
        sum_labels,
        inner_reduction_labels,
        buffered_contiguous_reduction,
        broadcast_contiguous_operand,
        numpy_buffered_pair_layout,
    ))
}

fn sort_iteration_axes(axes: &mut Vec<IterationAxis>) {
    // This is the stable insertion ordering used by NumPy's NpyIter axis
    // optimizer: the first non-zero stride comparison decides the direction,
    // while all-zero/broadcast axes retain their original relative order.
    // 这是 NumPy NpyIter 轴优化使用的稳定插入排序：首个非零 stride 比较
    // 决定方向，全零/广播轴保持原有相对顺序。
    for insert_at in 1..axes.len() {
        let item = axes[insert_at].clone();
        let mut position = insert_at;
        for candidate in (0..insert_at).rev() {
            let mut ambiguous = true;
            let mut should_swap = false;
            for (&previous, &current) in axes[candidate].strides.iter().zip(&item.strides) {
                if previous != 0 && current != 0 {
                    if previous <= current {
                        should_swap = false;
                    } else if ambiguous {
                        should_swap = true;
                    }
                    ambiguous = false;
                }
            }
            if !ambiguous {
                if should_swap {
                    position = candidate;
                } else {
                    break;
                }
            }
        }
        if position != insert_at {
            let item = axes.remove(insert_at);
            axes.insert(position, item);
        }
    }
}

fn coalesce_iteration_axes(axes: Vec<IterationAxis>) -> Vec<IterationAxis> {
    let mut result: Vec<IterationAxis> = Vec::with_capacity(axes.len());
    for current in axes {
        if let Some(previous) = result.last_mut() {
            let can_coalesce =
                previous
                    .strides
                    .iter()
                    .zip(&current.strides)
                    .all(|(&inner, &outer)| {
                        (previous.shape == 1 && inner == 0)
                            || (current.shape == 1 && outer == 0)
                            || inner.checked_mul(previous.shape) == Some(outer)
                    });
            if can_coalesce {
                if let Some(shape) = previous.shape.checked_mul(current.shape) {
                    previous.shape = shape;
                    for (inner, outer) in previous.strides.iter_mut().zip(current.strides) {
                        if *inner == 0 {
                            *inner = outer;
                        }
                    }
                    previous.labels.extend(current.labels);
                    previous
                        .logical_output_components
                        .extend(current.logical_output_components);
                    continue;
                }
            }
        }
        result.push(current);
    }
    result
}

fn numpy_buffered_pair_layout(
    operand_count: usize,
    axes: &[IterationAxis],
    reduction_labels: &[usize],
) -> Result<Option<NumpyBufferedPairLayout>, EinsumError> {
    if operand_count != 2 {
        return Ok(None);
    }
    if matches!(axes.len(), 2 | 3) {
        let chunk_size = axes[0].shape;
        return Ok(Some(NumpyBufferedPairLayout {
            axes: axes.to_vec(),
            chunk_size,
            group_size: chunk_size,
            inner_strides: axes[0].strides.clone(),
        }));
    }
    if axes.len() != 4 {
        return Ok(None);
    }

    let metadata_count = operand_count + 1;
    let mut has_reduction = vec![false; metadata_count];
    has_reduction[operand_count] = axes
        .iter()
        .flat_map(|axis| &axis.labels)
        .any(|label| reduction_labels.contains(label));
    let mut single_stride_dimensions = vec![1usize; metadata_count];
    let mut reduce_outer_dimensions = vec![0usize; metadata_count];
    let mut outer_reduce_dimension = 0usize;
    let mut cost = 1usize;
    let mut size = axes[0].shape;
    let mut best_dimension = 0usize;
    let mut best_cost = cost;
    let mut best_size = size;

    for axis_index in 1..axes.len() {
        if outer_reduce_dimension != 0 || size >= 8192 {
            break;
        }
        let previous = &axes[axis_index - 1];
        let current = &axes[axis_index];
        for metadata_index in 0..metadata_count {
            if single_stride_dimensions[metadata_index] == axis_index {
                if previous.strides[metadata_index].checked_mul(previous.shape)
                    == Some(current.strides[metadata_index])
                {
                    single_stride_dimensions[metadata_index] += 1;
                    continue;
                }
                cost = cost.checked_add(1).ok_or_else(|| {
                    unsupported("Iterator cost overflows native capacity / 迭代成本溢出")
                })?;
            }
            if has_reduction[metadata_index]
                && (previous.strides[metadata_index] == 0 || current.strides[metadata_index] == 0)
            {
                reduce_outer_dimensions[metadata_index] = axis_index;
                outer_reduce_dimension = axis_index;
            }
        }
        size = size
            .checked_mul(current.shape)
            .ok_or_else(|| unsupported("Iterator size overflows native capacity / 迭代大小溢出"))?;
        if size == 0 {
            break;
        }
        let left = cost
            .checked_mul(best_size)
            .ok_or_else(|| unsupported("Iterator cost comparison overflows / 迭代成本比较溢出"))?;
        let right = best_cost
            .checked_mul(size)
            .ok_or_else(|| unsupported("Iterator cost comparison overflows / 迭代成本比较溢出"))?;
        if left <= right {
            best_cost = cost;
            best_size = size;
            best_dimension = axis_index;
        }
    }

    let using_reduce = outer_reduce_dimension != 0 && best_dimension == outer_reduce_dimension;
    let first_axis = &axes[0];
    let reduce_axis = &axes[outer_reduce_dimension];
    let mut inner_strides = Vec::with_capacity(metadata_count);
    for metadata_index in 0..metadata_count {
        let avoid_zero_strides = metadata_index < operand_count;
        let is_reduce = if !using_reduce {
            false
        } else if reduce_outer_dimensions[metadata_index] == best_dimension {
            true
        } else if single_stride_dimensions[metadata_index] == best_dimension {
            true
        } else {
            reduce_axis.strides[metadata_index] == 0
                && single_stride_dimensions[metadata_index] <= best_dimension
                && !avoid_zero_strides
        };
        let single_stride =
            single_stride_dimensions[metadata_index] + usize::from(is_reduce) > best_dimension;
        let buffered = !single_stride;
        inner_strides.push(if buffered {
            if is_reduce {
                usize::from(reduce_axis.strides[metadata_index] != 0)
            } else if single_stride && first_axis.strides[metadata_index] == 0 {
                0
            } else {
                1
            }
        } else {
            first_axis.strides[metadata_index]
        });
    }
    let core_size = axes[..best_dimension]
        .iter()
        .try_fold(1usize, |product, axis| product.checked_mul(axis.shape))
        .ok_or_else(|| unsupported("Iterator core size overflows / 迭代核心大小溢出"))?;
    if core_size == 0 {
        return Err(unsupported(
            "Iterator core size must be positive / 迭代核心大小必须为正",
        ));
    }
    let chunk_size = if using_reduce {
        core_size
    } else {
        let best_size = axes[..=best_dimension]
            .iter()
            .try_fold(1usize, |product, axis| product.checked_mul(axis.shape))
            .ok_or_else(|| unsupported("Iterator buffer size overflows / 迭代缓冲大小溢出"))?;
        let maximum_size = 8192 - 8192 % core_size;
        best_size.min(maximum_size).max(1)
    };
    // NumPy's reduce mode invokes the inner kernel once per core and adds each
    // partial reduction to the output before advancing the outer reduce axis.
    // NumPy 的 reduce 模式会按每个 core 调用一次内核，并在推进外层归约轴前
    // 把每个部分和立即累加到输出。
    // 非 reduce 缓冲模式则按已选外层维形成可复用的缓冲区组。
    // Non-reduce buffering groups the selected outer dimension into reusable
    // buffer chunks.
    let group_size = if using_reduce {
        chunk_size
    } else {
        axes[..=best_dimension]
            .iter()
            .try_fold(1usize, |product, axis| product.checked_mul(axis.shape))
            .ok_or_else(|| unsupported("Iterator group size overflows / 迭代组大小溢出"))?
    };

    Ok(Some(NumpyBufferedPairLayout {
        axes: axes.to_vec(),
        chunk_size,
        group_size,
        inner_strides,
    }))
}

fn inner_reduction_labels(
    axes: Vec<IterationAxis>,
    sum_labels: &[usize],
    operand_count: usize,
) -> Option<Vec<usize>> {
    let first = axes.iter().position(|axis| axis.shape != 1)?;
    if axes[first]
        .labels
        .iter()
        .any(|label| !sum_labels.contains(label))
    {
        return None;
    }

    let mut last = first;
    if operand_count >= 3 {
        // For three or more operands NumPy's buffered iterator may combine
        // adjacent reduction axes into one scalar accumulation chunk.
        // 对三个及以上操作数，NumPy 的缓冲迭代器可能合并相邻求和轴形成一个标量累加块。
        let mut single_stride_dims = vec![1usize; operand_count + 1];
        let mut cost = 1usize;
        let mut size = axes[first].shape;
        let mut best_cost = cost;
        let mut best_size = size;
        let mut outer_reduce_dim = 0usize;
        for index in first + 1..axes.len() {
            if outer_reduce_dim != 0 || size >= 8192 {
                break;
            }
            let previous = &axes[index - 1];
            let current = &axes[index];
            let relative_index = index - first;
            for (operand, (&inner, &outer)) in
                previous.strides.iter().zip(&current.strides).enumerate()
            {
                if single_stride_dims[operand] == relative_index {
                    if inner.checked_mul(previous.shape) == Some(outer) {
                        single_stride_dims[operand] += 1;
                        continue;
                    }
                    cost += 1;
                }
                if operand == operand_count && (inner == 0 || outer == 0) {
                    outer_reduce_dim = relative_index;
                }
            }
            size = size.saturating_mul(current.shape);
            if size == 0 {
                break;
            }
            if cost.saturating_mul(best_size) <= best_cost.saturating_mul(size) {
                best_cost = cost;
                best_size = size;
                last = index;
            }
        }
        if outer_reduce_dim != 0 && last - first == outer_reduce_dim {
            last -= 1;
        }
    }

    let labels: Vec<usize> = axes[first..=last]
        .iter()
        .flat_map(|axis| axis.labels.iter().copied())
        .filter(|label| sum_labels.contains(label))
        .collect();
    (!labels.is_empty()).then_some(labels)
}

fn dimensions<S: AbstractShape>(shape: &S) -> Result<Vec<usize>, EinsumError> {
    (0..shape.dimension())
        .map(|axis| {
            shape
                .len_of_dimension(axis)
                .map_err(|_| unsupported("Unable to read an array dimension / 无法读取数组维度"))
        })
        .collect()
}

fn checked_product(shape: &[usize]) -> Option<usize> {
    shape
        .iter()
        .try_fold(1usize, |size, dimension| size.checked_mul(*dimension))
}

fn fill_coordinates(
    linear: usize,
    shape: &[usize],
    coordinates: &mut [usize],
    labels: &[usize],
    positions: &HashMap<usize, usize>,
) -> Result<(), EinsumError> {
    if coordinates.len() != positions.len() {
        return Err(unsupported(
            "Label coordinate buffer length does not match the dynamic rank / 标签坐标缓冲长度与动态秩不一致",
        ));
    }
    for (axis, label) in labels.iter().enumerate() {
        let remaining = linear / shape_stride(shape, axis)?;
        coordinates[positions[label]] = remaining % shape[axis];
    }
    Ok(())
}

fn fill_coordinates_with_positions(
    linear: usize,
    shape: &[usize],
    coordinates: &mut [usize],
    labels: &[usize],
    positions: &HashMap<usize, usize>,
    all_coordinates: &mut [usize],
) -> Result<(), EinsumError> {
    if coordinates.len() != shape.len() {
        return Err(unsupported(
            "Summation coordinate buffer length does not match its shape / 求和坐标缓冲长度与形状不一致",
        ));
    }
    for (axis, label) in labels.iter().enumerate() {
        // Reduction labels are stored in NpyIter fastest-to-slowest order, so
        // the prefix product (rather than the row-major suffix product) maps
        // linear positions to coordinates.
        // 求和标签按 NpyIter 从快到慢排列，因此使用前缀乘积而非行优先后缀乘积。
        let stride = checked_product(&shape[..axis]).ok_or_else(|| {
            unsupported("Coordinate stride overflows native capacity / 坐标步长超出原生容量")
        })?;
        let remaining = linear / stride;
        let coordinate = remaining % shape[axis];
        coordinates[axis] = coordinate;
        all_coordinates[positions[label]] = coordinate;
    }
    Ok(())
}

fn shape_stride(shape: &[usize], axis: usize) -> Result<usize, EinsumError> {
    checked_product(&shape[axis + 1..]).ok_or_else(|| {
        unsupported("Coordinate stride overflows native capacity / 坐标步长超出原生容量")
    })
}

fn is_float16<T: 'static>() -> bool {
    TypeId::of::<T>() == TypeId::of::<f16>()
}

fn half_to_float<T: Clone + 'static>(value: T) -> f32 {
    debug_assert!(is_float16::<T>());
    let value: f16 = unsafe { exact_transmute(value) };
    value.to_f32()
}

fn float_to_half<T: 'static>(value: f32) -> T {
    debug_assert!(is_float16::<T>());
    unsafe { exact_transmute(f16::from_f32(value)) }
}

fn half_operand_element_f32<T>(
    operand: &dyn EinsumOperand<T>,
    input_positions: &[usize],
    input_offsets: &[usize],
    coordinates: &[usize],
) -> Result<f32, EinsumError>
where
    T: Clone + 'static,
{
    let mut linear = 0usize;
    for (offset, position) in input_offsets
        .iter()
        .copied()
        .zip(input_positions.iter().copied())
    {
        let coordinate = coordinates.get(position).copied().ok_or_else(|| {
            unsupported("Operand label coordinate is missing / 操作数标签坐标缺失")
        })?;
        let coordinate_offset = coordinate.checked_mul(offset).ok_or_else(|| {
            unsupported("Operand coordinate overflows native capacity / 操作数坐标溢出")
        })?;
        linear = linear.checked_add(coordinate_offset).ok_or_else(|| {
            unsupported("Operand linear index overflows native capacity / 操作数线性索引溢出")
        })?;
    }
    let value = operand.element(linear).clone();
    Ok(half_to_float(value))
}

fn half_product_at<T>(
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    coordinates: &[usize],
) -> Result<f32, EinsumError>
where
    T: Clone + 'static,
{
    let mut product = None;
    for (operand, (positions, offsets)) in operands
        .iter()
        .zip(input_positions.iter().zip(input_offsets))
    {
        let value = half_operand_element_f32(*operand, positions, offsets, coordinates)?;
        product = Some(match product {
            None => value,
            Some(current) => current * value,
        });
    }
    product.ok_or_else(|| {
        unsupported("Einsum requires at least one operand / 爱因斯坦求和至少需要一个操作数")
    })
}

#[allow(clippy::too_many_arguments)]
fn numpy_half_product_at<T>(
    sum_linear: usize,
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    sum_shape: &[usize],
    sum_labels: &[usize],
    label_positions: &HashMap<usize, usize>,
    label_coordinates: &mut [usize],
    sum_coordinates: &mut [usize],
) -> Result<f32, EinsumError>
where
    T: Clone + 'static,
{
    fill_coordinates_with_positions(
        sum_linear,
        sum_shape,
        sum_coordinates,
        sum_labels,
        label_positions,
        label_coordinates,
    )?;
    half_product_at(operands, input_positions, input_offsets, label_coordinates)
}

fn product_at<T>(
    operands: &[&dyn EinsumOperand<T>],
    input_positions: &[Vec<usize>],
    input_offsets: &[Vec<usize>],
    coordinates: &[usize],
) -> Result<T, EinsumError>
where
    T: Clone + Mul<Output = T>,
{
    let mut product = None;
    for (operand_index, operand) in operands.iter().enumerate() {
        let mut linear = 0usize;
        for (axis, offset) in input_offsets[operand_index].iter().copied().enumerate() {
            let coordinate_offset = coordinates[input_positions[operand_index][axis]]
                .checked_mul(offset)
                .ok_or_else(|| {
                    unsupported(
                        "Operand coordinate overflows native capacity / 操作数坐标超出原生容量",
                    )
                })?;
            linear = linear.checked_add(coordinate_offset).ok_or_else(|| {
                unsupported(
                    "Operand linear index overflows native capacity / 操作数线性索引超出原生容量",
                )
            })?;
        }
        let value = operand.element(linear).clone();
        product = Some(match product {
            None => value,
            Some(current) => current * value,
        });
    }
    product.ok_or_else(|| {
        unsupported("Einsum requires at least one operand / 爱因斯坦求和至少需要一个操作数")
    })
}

fn unsupported(message: impl Into<String>) -> EinsumError {
    EinsumError::UnsupportedOperation {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use crate::{AbstractShape, AccessOrder, ColumnMajor, DynShape, MultiArray, MultiArrayBuilder};
    use half::f16;

    use super::{einsum, inferred_output_labels, ordered_reduction_labels};

    fn array(shape: Vec<usize>, values: Vec<f64>) -> MultiArray<f64, DynShape> {
        MultiArrayBuilder::from_list(DynShape::new(shape), values)
    }

    fn half_array(
        shape: Vec<usize>,
        bits: Vec<u16>,
    ) -> MultiArray<f16, DynShape<ospf_rust_base::Vec>> {
        MultiArrayBuilder::from_list(
            DynShape::new(shape),
            bits.into_iter().map(f16::from_bits).collect(),
        )
    }

    #[test]
    fn implicit_output_uses_once_labels_in_canonical_order() {
        assert_eq!(
            inferred_output_labels(&[&[2, 0], &[1], &[0, 3]]),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn matrix_product_trace_and_diagonal_follow_numpy_shapes() {
        let left = array(vec![2, 3], (1..=6).map(f64::from).collect());
        let right = array(vec![3, 2], (7..=12).map(f64::from).collect());
        let product = einsum(&[left, right], &[&[0, 1], &[1, 2]], &[0, 2]).unwrap();
        assert_eq!(dimensions(&product), vec![2, 2]);
        assert_eq!(
            product.flatten(crate::AccessOrder::RowMajor),
            vec![58.0, 64.0, 139.0, 154.0]
        );

        let square = array(vec![2, 2], vec![1.0, 2.0, 3.0, 4.0]);
        let trace = einsum(&[square.clone()], &[&[0, 0]], &[]).unwrap();
        assert_eq!(trace[0], 5.0);
        let diagonal = einsum(&[square], &[&[0, 0]], &[0]).unwrap();
        assert_eq!(
            diagonal.flatten(crate::AccessOrder::RowMajor),
            vec![1.0, 4.0]
        );
    }

    #[test]
    fn multi_operand_sum_scalar_and_empty_axes_are_supported() {
        let first = array(vec![2, 3], (1..=6).map(f64::from).collect());
        let second = array(vec![3, 4], (1..=12).map(f64::from).collect());
        let third = array(vec![4, 2], (1..=8).map(f64::from).collect());
        let product = einsum(
            &[first, second, third],
            &[&[0, 1], &[1, 2], &[2, 3]],
            &[0, 3],
        )
        .unwrap();
        assert_eq!(dimensions(&product), vec![2, 2]);
        assert_eq!(
            product.flatten(crate::AccessOrder::RowMajor),
            vec![812.0, 1000.0, 1838.0, 2260.0]
        );

        let scalar = array(Vec::new(), vec![2.5]);
        let vector = array(vec![3], vec![1.0, 2.0, 3.0]);
        let scaled = einsum(&[scalar, vector], &[&[], &[0]], &[0]).unwrap();
        assert_eq!(
            scaled.flatten(crate::AccessOrder::RowMajor),
            vec![2.5, 5.0, 7.5]
        );

        let empty = array(vec![0, 3], Vec::new());
        let scalar = einsum(&[empty], &[&[0, 1]], &[]).unwrap();
        assert_eq!(scalar[0], 0.0);
        let empty_matrix = array(vec![0, 3], Vec::new());
        let right = array(vec![3, 2], (1..=6).map(f64::from).collect());
        let result = einsum(&[empty_matrix, right], &[&[0, 1], &[1, 2]], &[0, 2]).unwrap();
        assert_eq!(dimensions(&result), vec![0, 2]);
        assert!(result.is_empty());
    }

    #[test]
    fn shared_labels_broadcast_but_repeated_axes_must_match() {
        let matrix = array(vec![2, 3], (1..=6).map(f64::from).collect());
        let singleton = array(vec![1], vec![2.0]);
        let result = einsum(&[matrix, singleton], &[&[0, 1], &[1]], &[0]).unwrap();
        assert_eq!(
            result.flatten(crate::AccessOrder::RowMajor),
            vec![12.0, 30.0]
        );

        let row = array(vec![1, 3], vec![2.0, 3.0, 4.0]);
        let matrix = array(vec![2, 3], (1..=6).map(f64::from).collect());
        let result = einsum(&[row, matrix], &[&[0, 1], &[0, 1]], &[0, 1]).unwrap();
        assert_eq!(
            result.flatten(crate::AccessOrder::RowMajor),
            vec![2.0, 6.0, 12.0, 8.0, 15.0, 24.0]
        );

        let empty = array(vec![0, 3], Vec::new());
        let row = array(vec![1, 3], vec![2.0, 3.0, 4.0]);
        let result = einsum(&[empty, row], &[&[0, 1], &[0, 1]], &[0, 1]).unwrap();
        assert_eq!(dimensions(&result), vec![0, 3]);
        assert!(result.is_empty());

        let unequal_diagonal = array(vec![1, 3], vec![1.0, 2.0, 3.0]);
        assert!(einsum(&[unequal_diagonal], &[&[0, 0]], &[]).is_err());
    }

    #[test]
    fn direct_outputs_preserve_negative_zero() {
        let values = array(vec![1], vec![-0.0]);
        let direct = einsum(&[values.clone()], &[&[0]], &[0]).unwrap();
        assert_eq!(direct[0].to_bits(), (-0.0_f64).to_bits());

        let summed = einsum(&[values], &[&[0]], &[]).unwrap();
        assert_eq!(summed[0].to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn float16_sum_products_match_numpy_iterator_step_write_back() {
        // Each case exposed a NumPy iterator boundary that rounds the kernel
        // result only after combining it with the existing float16 output.
        // 每个案例都暴露了 NumPy 迭代边界：内核结果与现有 float16 输出合并后
        // 才统一舍入。
        let left = half_array(vec![2, 2], vec![10765, 16181, 48562, 16174]);
        let right = half_array(vec![2, 1], vec![47621, 46312]);
        let result = einsum(&[left, right], &[&[0, 1], &[1, 2]], &[]).unwrap();
        assert_eq!(result[0].to_bits(), 44105);

        let diagonal = half_array(
            vec![2, 2, 2, 2],
            vec![
                48801, 48182, 15570, 13634, 48766, 46152, 44381, 48498, 15234, 48686, 46838, 11337,
                46193, 13710, 15260, 16205,
            ],
        );
        let result = einsum(&[diagonal], &[&[0, 0, 1, 0]], &[]).unwrap();
        assert_eq!(result[0].to_bits(), 16098);

        let repeated = half_array(
            vec![2, 2, 2],
            vec![14434, 47966, 48984, 49084, 15619, 16027, 14035, 15192],
        );
        let result = einsum(&[repeated], &[&[0, 1, 1]], &[]).unwrap();
        assert_eq!(result[0].to_bits(), 14920);
    }

    #[test]
    fn sorted_sum_order_matches_numpy_reference() {
        let left = array(
            vec![1, 3, 3],
            (0..9).map(|index| 1e16 + index as f64).collect(),
        );
        let right = array(
            vec![3, 3, 1],
            (0..9).map(|index| 1.0 + index as f64 * 1e-3).collect(),
        );
        let result = einsum(&[left, right], &[&[0, 1, 2], &[1, 2, 3]], &[0, 3]).unwrap();
        assert_eq!(
            result.flatten(crate::AccessOrder::RowMajor)[0].to_bits(),
            4_860_527_898_305_394_690
        );
    }

    #[test]
    fn singleton_suffix_keeps_contiguous_reduction_order() {
        let left = array(
            vec![1, 3, 3],
            vec![
                3_047_170_797_544_313.5,
                -1.0399841062404956e16,
                7.504511958064572e15,
                9.405647163912138e15,
                -1.9510351886538364e16,
                -1.302179506862318e16,
                1.2784040316728538e15,
                -3.162425923435822e15,
                -1.6801157504288797e14,
            ],
        );
        let right = array(
            vec![3, 3, 1],
            vec![
                -0.85304392757358,
                0.8793979748628286,
                0.7777919354289483,
                0.06603069756121605,
                1.1272412069680329,
                0.4675093422520456,
                -0.8592924628832382,
                0.36875078408249884,
                -0.9588826008289989,
            ],
        );

        let result = einsum(&[left, right], &[&[0, 2, 1], &[2, 1, 3]], &[0, 3]).unwrap();
        // NumPy collapses the singleton output suffix and dispatches the
        // physically contiguous pair reduction in this order-sensitive case.
        // NumPy 在此顺序敏感用例中折叠单例输出后缀，分派物理连续的双操作数归约。
        assert_eq!(result[0].to_bits(), 14_078_113_038_270_160_306);
    }

    #[test]
    fn strided_reduction_uses_effective_axis_order() {
        let values = [
            1_069_758_855,
            1_063_222_982,
            3_193_324_037,
            1_068_242_481,
            1_067_834_572,
            3_200_165_368,
            1_060_856_756,
            3_209_145_669,
            3_205_476_175,
            1_035_578_456,
            1_063_681_631,
            3_208_458_574,
            3_201_256_306,
            1_069_849_725,
            3_217_119_835,
            3_220_439_712,
            3_192_330_257,
            3_213_491_733,
            1_067_973_581,
            1_071_189_165,
            3_213_115_407,
            3_218_882_831,
            1_061_561_628,
            1_069_811_108,
        ]
        .into_iter()
        .map(f32::from_bits)
        .collect();
        let input: MultiArray<f32, DynShape<ospf_rust_base::Vec>> =
            MultiArrayBuilder::from_list(DynShape::new(vec![1, 3, 2, 4]), values);
        let result = einsum(&[input], &[&[0, 2, 1, 3]], &[3]).unwrap();
        assert_eq!(
            result
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f32::to_bits)
                .collect::<Vec<_>>(),
            vec![1_059_099_006, 3_207_324_664, 1_073_732_809, 1_066_579_609]
        );
    }

    #[test]
    fn contiguous_float32_pair_reduction_matches_numpy_128_bit_lane_order() {
        let left: MultiArray<f32, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![2, 5]),
            vec![
                1_057_456_727,
                3_217_682_491,
                3_209_555_790,
                3_217_490_924,
                1_056_788_845,
                1_068_805_096,
                3_211_457_527,
                3_215_186_400,
                1_028_367_557,
                3_215_364_860,
            ]
            .into_iter()
            .map(f32::from_bits)
            .collect(),
        );
        let right: MultiArray<f32, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![5]),
            vec![
                1_065_365_969,
                3_219_663_768,
                1_058_751_472,
                3_218_158_680,
                3_212_656_118,
            ]
            .into_iter()
            .map(f32::from_bits)
            .collect(),
        );

        let result = einsum(&[left, right], &[&[0, 1], &[1]], &[0]).unwrap();
        assert_eq!(
            result
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f32::to_bits)
                .collect::<Vec<_>>(),
            vec![1_084_134_436, 1_080_067_048]
        );
    }

    #[test]
    fn repeated_diagonal_sum_suffix_matches_numpy_buffered_chunk_order() {
        let left: MultiArray<f32, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![1, 7, 17]),
            xorshift_float32_values(2, 1 * 7 * 17),
        );
        let right: MultiArray<f32, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![17, 7, 7]),
            xorshift_float32_values(2 ^ 0x9e37_79b9, 17 * 7 * 7),
        );

        let result = einsum(&[left, right], &[&[0, 1, 2], &[2, 1, 1]], &[0]).unwrap();
        assert_eq!(
            result
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f32::to_bits)
                .collect::<Vec<_>>(),
            vec![3_200_324_112]
        );
    }

    #[test]
    fn contiguous_float64_pair_reduction_matches_numpy_128_bit_lane_order() {
        let left: MultiArray<f64, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![2, 5]),
            vec![
                4_602_943_023_573_070_308,
                13_833_155_931_675_994_528,
                13_828_792_942_674_813_778,
                13_833_053_085_275_619_232,
                4_602_584_457_313_938_104,
                4_609_035_632_606_992_686,
                13_829_813_929_800_833_158,
                13_831_815_853_448_709_228,
                4_587_325_894_073_378_048,
                13_831_911_662_975_450_482,
            ]
            .into_iter()
            .map(f64::from_bits)
            .collect(),
        );
        let right: MultiArray<f64, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![5]),
            vec![
                4_607_189_265_317_209_106,
                13_834_219_621_817_701_444,
                4_603_638_134_704_810_508,
                13_833_411_583_596_090_054,
                13_830_457_418_143_631_286,
            ]
            .into_iter()
            .map(f64::from_bits)
            .collect(),
        );

        let result = einsum(&[left, right], &[&[0, 1], &[1]], &[0]).unwrap();
        assert_eq!(
            result
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f64::to_bits)
                .collect::<Vec<_>>(),
            vec![4_617_265_509_031_107_002, 4_615_081_846_290_007_763]
        );
    }

    #[test]
    fn contiguous_float32_single_operand_sum_matches_numpy_128_bit_lane_order() {
        let values = deterministic_values(27)
            .into_iter()
            .map(|value| value as f32)
            .collect();
        let input: MultiArray<f32, DynShape<ospf_rust_base::Vec>> =
            MultiArrayBuilder::from_list(DynShape::new(vec![3, 9]), values);

        let result = einsum(&[input], &[&[0, 1]], &[0]).unwrap();
        assert_eq!(
            result
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f32::to_bits)
                .collect::<Vec<_>>(),
            vec![3_228_143_755, 3_230_534_711, 3_207_794_964]
        );
    }

    #[test]
    fn contiguous_float64_single_operand_sum_matches_numpy_128_bit_lane_order() {
        let values = deterministic_values(24);
        let input: MultiArray<f64, DynShape<ospf_rust_base::Vec>> =
            MultiArrayBuilder::from_list(DynShape::new(vec![3, 8]), values);

        let result = einsum(&[input], &[&[0, 1]], &[0]).unwrap();
        assert_eq!(
            result
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f64::to_bits)
                .collect::<Vec<_>>(),
            vec![
                13_838_884_234_334_080_869,
                13_836_756_672_857_978_814,
                13_837_525_231_002_529_144,
            ]
        );
    }

    #[test]
    fn full_contiguous_sum_matches_numpy_buffer_boundaries() {
        let values = deterministic_values(16_385);
        let expected = [
            (8_191, 3_244_516_972, 13_847_562_587_499_058_114),
            (8_192, 3_244_243_196, 13_847_415_604_281_376_023),
            (8_193, 3_242_307_025, 13_846_376_130_163_714_136),
            (16_384, 1_101_217_478, 4_626_436_889_020_215_984),
            (16_385, 1_100_309_271, 4_625_949_298_879_384_544),
        ];
        for (size, expected32, expected64) in expected {
            let input32: MultiArray<f32, DynShape<ospf_rust_base::Vec>> =
                MultiArrayBuilder::from_list(
                    DynShape::new(vec![size]),
                    values[..size].iter().map(|value| *value as f32).collect(),
                );
            let input64 = array(vec![size], values[..size].to_vec());
            assert_eq!(
                einsum(&[input32], &[&[0]], &[]).unwrap()[0].to_bits(),
                expected32
            );
            assert_eq!(
                einsum(&[input64], &[&[0]], &[]).unwrap()[0].to_bits(),
                expected64
            );
        }
    }

    #[test]
    fn repeated_singleton_axes_do_not_split_a_contiguous_full_sum() {
        let input: MultiArray<f32, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![9, 1, 1, 3]),
            xorshift_float32_values(1, 27),
        );
        let result = einsum(&[input], &[&[3, 0, 0, 1]], &[]).unwrap();
        assert_eq!(result[0].to_bits(), 3_240_326_678);
    }

    #[test]
    fn broadcast_factor_is_multiplied_after_contiguous_reduction() {
        let values = xorshift_float32_values(1, 96);
        let matrix: MultiArray<f32, DynShape<ospf_rust_base::Vec>> =
            MultiArrayBuilder::from_list(DynShape::new(vec![3, 31]), values[..93].to_vec());
        let factor = MultiArrayBuilder::from_list(DynShape::new(vec![3]), values[93..].to_vec());
        let result = einsum(&[matrix.clone(), factor.clone()], &[&[0, 1], &[0]], &[0]).unwrap();
        let reversed = einsum(&[factor, matrix], &[&[0], &[0, 1]], &[0]).unwrap();
        let expected = vec![3_249_146_632, 1_075_746_529, 3_227_729_008];
        for array in [result, reversed] {
            assert_eq!(
                array
                    .flatten(crate::AccessOrder::RowMajor)
                    .into_iter()
                    .map(f32::to_bits)
                    .collect::<Vec<_>>(),
                expected
            );
        }

        let values = deterministic_values(96);
        let matrix = array(vec![3, 31], values[..93].to_vec());
        let factor = array(vec![3], values[93..].to_vec());
        let result = einsum(&[matrix.clone(), factor.clone()], &[&[0, 1], &[0]], &[0]).unwrap();
        let reversed = einsum(&[factor, matrix], &[&[0], &[0, 1]], &[0]).unwrap();
        let expected = vec![
            13_833_011_993_554_059_672,
            13_851_724_041_881_048_089,
            4_613_801_076_497_372_089,
        ];
        for array in [result, reversed] {
            assert_eq!(
                array
                    .flatten(crate::AccessOrder::RowMajor)
                    .into_iter()
                    .map(f64::to_bits)
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }

    #[test]
    fn scalar_factor_full_sum_matches_numpy_buffer_boundaries() {
        let values = deterministic_values(16_385);
        let expected = [
            (127, 1_089_675_597, 4_620_240_396_319_704_079),
            (8_191, 1_099_718_356, 4_625_632_064_914_669_278),
            (8_192, 1_099_549_358, 4_625_541_334_534_209_683),
            (8_193, 1_097_800_733, 4_624_602_550_390_768_526),
            (16_384, 3_251_210_636, 13_851_156_206_741_620_357),
            (16_385, 3_250_089_392, 13_850_554_243_610_269_283),
        ];
        for (size, expected32, expected64) in expected {
            let input32: MultiArray<f32, DynShape<ospf_rust_base::Vec>> =
                MultiArrayBuilder::from_list(
                    DynShape::new(vec![size]),
                    values[..size].iter().map(|value| *value as f32).collect(),
                );
            let factor32 =
                MultiArrayBuilder::from_list(DynShape::new(vec![1]), vec![-1.23456789_f32]);
            let result32 =
                einsum(&[factor32.clone(), input32.clone()], &[&[0], &[1]], &[]).unwrap();
            let reversed32 = einsum(&[input32, factor32], &[&[1], &[0]], &[]).unwrap();
            assert_eq!(result32[0].to_bits(), expected32);
            assert_eq!(reversed32[0].to_bits(), expected32);

            let input64 = array(vec![size], values[..size].to_vec());
            let factor64 = array(vec![1], vec![-1.23456789]);
            let result64 =
                einsum(&[factor64.clone(), input64.clone()], &[&[0], &[1]], &[]).unwrap();
            let reversed64 = einsum(&[input64, factor64], &[&[1], &[0]], &[]).unwrap();
            assert_eq!(result64[0].to_bits(), expected64);
            assert_eq!(reversed64[0].to_bits(), expected64);
        }
    }

    #[test]
    fn broadcast_factor_with_outer_reduction_matches_numpy_bits() {
        let values = deterministic_values(102);
        let factor32: MultiArray<f32, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![3, 3]),
            values[..9].iter().map(|value| *value as f32).collect(),
        );
        let input32 = MultiArrayBuilder::from_list(
            DynShape::new(vec![3, 31]),
            values[9..].iter().map(|value| *value as f32).collect(),
        );
        let result32 = einsum(
            &[factor32.clone(), input32.clone()],
            &[&[0, 1], &[0, 2]],
            &[1],
        )
        .unwrap();
        let reversed32 = einsum(
            &[input32.clone(), factor32.clone()],
            &[&[0, 2], &[0, 1]],
            &[1],
        )
        .unwrap();
        for result in [result32, reversed32] {
            assert_eq!(
                result
                    .flatten(AccessOrder::RowMajor)
                    .into_iter()
                    .map(f32::to_bits)
                    .collect::<Vec<_>>(),
                vec![1_068_253_104, 3_233_552_346, 3_234_093_033]
            );
        }
        let output_first32 = einsum(
            &[factor32.clone(), input32.clone()],
            &[&[1, 0], &[0, 2]],
            &[1],
        )
        .unwrap();
        let reversed_output_first32 =
            einsum(&[input32, factor32], &[&[0, 2], &[1, 0]], &[1]).unwrap();
        for result in [output_first32, reversed_output_first32] {
            assert_eq!(
                result
                    .flatten(AccessOrder::RowMajor)
                    .into_iter()
                    .map(f32::to_bits)
                    .collect::<Vec<_>>(),
                vec![1_075_884_078, 1_099_607_996, 1_098_862_585]
            );
        }

        let factor64 = array(vec![3, 3], values[..9].to_vec());
        let input64 = array(vec![3, 31], values[9..].to_vec());
        let result64 = einsum(
            &[factor64.clone(), input64.clone()],
            &[&[0, 1], &[0, 2]],
            &[1],
        )
        .unwrap();
        let reversed64 = einsum(
            &[input64.clone(), factor64.clone()],
            &[&[0, 2], &[0, 1]],
            &[1],
        )
        .unwrap();
        for result in [result64, reversed64] {
            assert_eq!(
                result
                    .flatten(AccessOrder::RowMajor)
                    .into_iter()
                    .map(f64::to_bits)
                    .collect::<Vec<_>>(),
                vec![
                    4_608_739_287_326_406_372,
                    13_841_675_997_203_975_504,
                    13_841_966_274_260_024_554,
                ]
            );
        }
        let output_first64 = einsum(
            &[factor64.clone(), input64.clone()],
            &[&[1, 0], &[0, 2]],
            &[1],
        )
        .unwrap();
        let reversed_output_first64 =
            einsum(&[input64, factor64], &[&[0, 2], &[1, 0]], &[1]).unwrap();
        for result in [output_first64, reversed_output_first64] {
            assert_eq!(
                result
                    .flatten(AccessOrder::RowMajor)
                    .into_iter()
                    .map(f64::to_bits)
                    .collect::<Vec<_>>(),
                vec![
                    4_612_836_130_512_459_694,
                    4_625_572_812_967_855_666,
                    4_625_172_624_237_934_414,
                ]
            );
        }
    }

    #[test]
    fn broadcast_factor_with_two_outer_reductions_matches_numpy_bits() {
        let values = deterministic_values(27 + 18 * 8_193);
        let expected = [
            (
                31,
                vec![3_248_107_846, 3_251_138_051, 3_240_630_130],
                vec![
                    13_849_490_419_628_178_706,
                    13_851_117_249_398_916_934,
                    13_845_475_853_027_705_548,
                ],
            ),
            (
                8_193,
                vec![1_123_921_013, 1_129_609_564, 3_273_377_218],
                vec![
                    4_638_625_769_476_679_551,
                    4_641_679_779_155_927_447,
                    13_863_056_811_067_699_675,
                ],
            ),
        ];
        for (size, expected32, expected64) in expected {
            let factor32: MultiArray<f32, DynShape<ospf_rust_base::Vec>> =
                MultiArrayBuilder::from_list(
                    DynShape::new(vec![3, 3, 3]),
                    values[..27].iter().map(|value| *value as f32).collect(),
                );
            let input32 = MultiArrayBuilder::from_list(
                DynShape::new(vec![2, 3, 3, size]),
                values[27..27 + 18 * size]
                    .iter()
                    .map(|value| *value as f32)
                    .collect(),
            );
            let result32 = einsum(
                &[factor32.clone(), input32.clone()],
                &[&[0, 1, 0], &[2, 0, 1, 3]],
                &[1],
            )
            .unwrap();
            let reversed32 =
                einsum(&[input32, factor32], &[&[2, 0, 1, 3], &[0, 1, 0]], &[1]).unwrap();
            for result in [result32, reversed32] {
                assert_eq!(
                    result
                        .flatten(AccessOrder::RowMajor)
                        .into_iter()
                        .map(f32::to_bits)
                        .collect::<Vec<_>>(),
                    expected32
                );
            }

            let factor64 = array(vec![3, 3, 3], values[..27].to_vec());
            let input64 = array(vec![2, 3, 3, size], values[27..27 + 18 * size].to_vec());
            let result64 = einsum(
                &[factor64.clone(), input64.clone()],
                &[&[0, 1, 0], &[2, 0, 1, 3]],
                &[1],
            )
            .unwrap();
            let reversed64 =
                einsum(&[input64, factor64], &[&[2, 0, 1, 3], &[0, 1, 0]], &[1]).unwrap();
            for result in [result64, reversed64] {
                assert_eq!(
                    result
                        .flatten(AccessOrder::RowMajor)
                        .into_iter()
                        .map(f64::to_bits)
                        .collect::<Vec<_>>(),
                    expected64
                );
            }
        }
    }

    #[test]
    fn four_axis_buffered_pair_orders_match_numpy_bits() {
        let left32: MultiArray<f32, DynShape<ospf_rust_base::Vec>> =
            MultiArrayBuilder::from_list(DynShape::new(vec![3, 2]), xorshift_float32_values(7, 6));
        let right32 = MultiArrayBuilder::from_list(
            DynShape::new(vec![3, 2, 2, 7]),
            xorshift_float32_values(0x9e37_79b9, 3 * 2 * 2 * 7),
        );
        let result32 = einsum(&[left32, right32], &[&[0, 1], &[0, 2, 1, 3]], &[0]).unwrap();
        assert_eq!(
            result32
                .flatten(AccessOrder::RowMajor)
                .into_iter()
                .map(f32::to_bits)
                .collect::<Vec<_>>(),
            vec![1_064_218_408, 1_100_326_700, 1_075_790_264]
        );

        let left64 = array(vec![3, 2], deterministic_values(6));
        let right64 = array(vec![3, 2, 2, 7], deterministic_values(3 * 2 * 2 * 7));
        let result64 = einsum(&[left64, right64], &[&[0, 1], &[0, 2, 1, 3]], &[0]).unwrap();
        assert_eq!(
            result64
                .flatten(AccessOrder::RowMajor)
                .into_iter()
                .map(f64::to_bits)
                .collect::<Vec<_>>(),
            vec![
                4_616_707_904_172_157_064,
                4_623_664_544_298_349_986,
                4_618_704_417_834_782_942,
            ]
        );
    }

    #[test]
    fn four_axis_reduce_uses_core_chunks_in_numpy_order() {
        let dimensions = [(0, 2), (1, 3), (2, 4), (3, 5)]
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>();
        let (_, _, _, _, layout) = ordered_reduction_labels(
            2,
            &[&[0, 1, 2, 3], &[3, 1]],
            &[vec![60, 20, 5, 1], vec![3, 1]],
            &dimensions,
            &[2, 0],
            &[1, 3],
            &[4, 2],
        )
        .expect("layout calculation should succeed");
        let layout = layout.expect("four-axis pair reduction should use the buffered pair layout");
        assert_eq!(layout.chunk_size, 5);
        assert_eq!(layout.group_size, 5);
        assert_eq!(layout.inner_strides, vec![1, 3, 0]);
    }

    #[test]
    fn broadcast_factor_reduction_respects_output_axis_order() {
        let values = xorshift_float32_values(1, 192);
        let matrix: MultiArray<f32, DynShape<ospf_rust_base::Vec>> =
            MultiArrayBuilder::from_list(DynShape::new(vec![2, 3, 31]), values[..186].to_vec());
        let factor =
            MultiArrayBuilder::from_list(DynShape::new(vec![2, 3]), values[186..].to_vec());
        let result = einsum(&[matrix, factor], &[&[0, 1, 2], &[0, 1]], &[1, 0]).unwrap();
        assert_eq!(
            result
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f32::to_bits)
                .collect::<Vec<_>>(),
            vec![
                3_227_380_443,
                1_078_045_505,
                1_066_575_574,
                1_082_730_717,
                3_223_427_647,
                3_248_887_133,
            ]
        );

        let values = deterministic_values(192);
        let matrix = array(vec![2, 3, 31], values[..186].to_vec());
        let factor = array(vec![2, 3], values[186..].to_vec());
        let result = einsum(&[factor, matrix], &[&[0, 1], &[0, 1, 2]], &[1, 0]).unwrap();
        assert_eq!(
            result
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f64::to_bits)
                .collect::<Vec<_>>(),
            vec![
                13_845_393_574_149_564_740,
                4_613_756_725_355_269_482,
                4_625_097_966_493_871_572,
                13_833_263_709_083_056_070,
                13_836_023_638_923_571_523,
                4_607_283_339_355_007_824,
            ]
        );
    }

    #[test]
    fn contiguous_multi_axis_suffix_matches_numpy_kernel_boundaries() {
        const LEFT_SIZE: usize = 2 * 7 * 9;
        const TRAILING_SIZE: usize = 7 * 9;

        let values = deterministic_values(4 * TRAILING_SIZE)
            .into_iter()
            .map(|value| value as f32)
            .collect::<Vec<_>>();
        let left: MultiArray<f32, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![2, 7, 9]),
            values[..LEFT_SIZE].to_vec(),
        );
        let middle = MultiArrayBuilder::from_list(
            DynShape::new(vec![7, 9]),
            values[LEFT_SIZE..][..TRAILING_SIZE].to_vec(),
        );
        let right = MultiArrayBuilder::from_list(
            DynShape::new(vec![7, 9]),
            values[LEFT_SIZE + TRAILING_SIZE..].to_vec(),
        );

        let pair = einsum(&[left, middle.clone()], &[&[0, 1, 2], &[1, 2]], &[0]).unwrap();
        assert_eq!(
            pair.flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f32::to_bits)
                .collect::<Vec<_>>(),
            vec![3_245_435_038, 1_095_824_476]
        );
        let triple = einsum(
            &[left_with(&values, LEFT_SIZE), middle, right],
            &[&[0, 1, 2], &[1, 2], &[1, 2]],
            &[0],
        )
        .unwrap();
        assert_eq!(
            triple
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f32::to_bits)
                .collect::<Vec<_>>(),
            vec![1_100_419_222, 1_085_685_339]
        );

        let values = deterministic_values(4 * TRAILING_SIZE);
        let left: MultiArray<f64, DynShape<ospf_rust_base::Vec>> = MultiArrayBuilder::from_list(
            DynShape::new(vec![2, 7, 9]),
            values[..LEFT_SIZE].to_vec(),
        );
        let middle = MultiArrayBuilder::from_list(
            DynShape::new(vec![7, 9]),
            values[LEFT_SIZE..][..TRAILING_SIZE].to_vec(),
        );
        let right = MultiArrayBuilder::from_list(
            DynShape::new(vec![7, 9]),
            values[LEFT_SIZE + TRAILING_SIZE..].to_vec(),
        );

        let pair = einsum(
            &[left.clone(), middle.clone()],
            &[&[0, 1, 2], &[1, 2]],
            &[0],
        )
        .unwrap();
        assert_eq!(
            pair.flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f64::to_bits)
                .collect::<Vec<_>>(),
            vec![13_848_055_466_754_827_775, 4_623_541_551_911_153_373,]
        );
        let triple = einsum(
            &[left, middle, right],
            &[&[0, 1, 2], &[1, 2], &[1, 2]],
            &[0],
        )
        .unwrap();
        assert_eq!(
            triple
                .flatten(crate::AccessOrder::RowMajor)
                .into_iter()
                .map(f64::to_bits)
                .collect::<Vec<_>>(),
            vec![4_626_008_335_833_732_733, 4_618_098_144_688_196_322,]
        );
    }

    #[test]
    fn column_major_operands_use_logical_coordinates() {
        let shape: DynShape<ospf_rust_base::Vec, ColumnMajor> =
            DynShape::new_with_order(vec![2, 3], ColumnMajor);
        let left = MultiArrayBuilder::from_list_with_order(
            shape,
            vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
            AccessOrder::RowMajor,
        );
        let shape: DynShape<ospf_rust_base::Vec, ColumnMajor> =
            DynShape::new_with_order(vec![3, 2], ColumnMajor);
        let right = MultiArrayBuilder::from_list_with_order(
            shape,
            (7..=12).map(f64::from).collect(),
            AccessOrder::RowMajor,
        );
        let result = einsum(&[left, right], &[&[0, 1], &[1, 2]], &[0, 2]).unwrap();
        assert_eq!(
            result.flatten(crate::AccessOrder::RowMajor),
            vec![58.0, 64.0, 139.0, 154.0]
        );
    }

    #[test]
    fn invalid_labels_and_dimensions_are_rejected() {
        let left = array(vec![2, 3], (1..=6).map(f64::from).collect());
        let right = array(vec![3, 2], (7..=12).map(f64::from).collect());
        assert!(einsum(&[left.clone(), right.clone()], &[&[0, 1], &[1, 2]], &[0, 0]).is_err());
        assert!(einsum(&[left.clone()], &[&[0, 1]], &[2]).is_err());
        assert!(einsum(&[left], &[&[0, 0]], &[]).is_err());
        assert!(
            einsum(
                &[
                    array(vec![2], vec![1.0, 2.0]),
                    array(vec![3], vec![1.0, 2.0, 3.0])
                ],
                &[&[0], &[0]],
                &[]
            )
            .is_err()
        );
    }

    fn dimensions<S: AbstractShape>(array: &MultiArray<f64, S>) -> Vec<usize> {
        (0..array.shape.dimension())
            .map(|axis| array.shape.len_of_dimension(axis).unwrap())
            .collect()
    }

    fn deterministic_values(count: usize) -> Vec<f64> {
        let mut state = 0x1234_5678_9ABC_DEF0u64;
        (0..count)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let unit = (state >> 11) as f64 / ((1u64 << 53) - 1) as f64;
                unit * 4.0 - 2.0
            })
            .collect()
    }

    fn xorshift_float32_values(seed: u32, count: usize) -> Vec<f32> {
        let mut state = seed;
        (0..count)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state as f64 / 4_294_967_296.0 * 4.0 - 2.0) as f32
            })
            .collect()
    }

    fn left_with(
        values: &[f32],
        left_size: usize,
    ) -> MultiArray<f32, DynShape<ospf_rust_base::Vec>> {
        MultiArrayBuilder::from_list(DynShape::new(vec![2, 7, 9]), values[..left_size].to_vec())
    }
}
