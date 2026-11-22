//! 公开 einsum 调用的宿主无关预检。 /
//! Host-neutral preflight for public einsum calls.

/// 公开 einsum 调用预检错误。 / Public einsum call preflight error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EinsumCallValidationError<E> {
    /// 操作数数量不匹配。 / Operand count mismatch.
    OperandCount {
        /// 根据输入标签推导的期望数量。 / Expected count derived from input labels.
        expected: usize,
        /// 调用方提供的实际数量。 / Actual count supplied by the caller.
        actual: usize,
    },
    /// 读取期望秩失败。 / Failed to read an expected rank.
    ExpectedRankRead {
        /// 操作数序号。 / Operand index.
        operand_index: usize,
        /// 宿主读取错误。 / Host read error.
        source: E,
    },
    /// 读取实际秩失败。 / Failed to read an actual rank.
    ActualRankRead {
        /// 操作数序号。 / Operand index.
        operand_index: usize,
        /// 宿主读取错误。 / Host read error.
        source: E,
    },
    /// 操作数秩不匹配。 / Operand rank mismatch.
    OperandRank {
        /// 操作数序号。 / Operand index.
        operand_index: usize,
        /// 根据下标推导的期望秩。 / Expected rank derived from subscripts.
        expected: usize,
        /// 操作数提供的实际秩。 / Actual rank supplied by the operand.
        actual: usize,
    },
}

/// 校验操作数数量与其下标秩。
/// Validate the operand count and their subscript ranks.
///
/// 数量检查在读取任何秩之前完成；秩按操作数顺序惰性读取，并在首个不匹配
/// 或读取错误处停止。宿主只提供 `ndim` 访问协议，顺序和判断由 Rust 决定。
/// The count check completes before any rank is read. Ranks are read lazily in
/// operand order and stop at the first mismatch or access error. The host only
/// supplies `ndim` accessors; Rust owns ordering and decisions.
///
/// # Arguments / 参数
///
/// - `expected_operand_count`: 输入标签数量 / Number of input labels.
/// - `actual_operand_count`: 实际操作数数量 / Number of actual operands.
/// - `read_expected_rank`: 按下标读取期望秩 / Read an expected rank by index.
/// - `read_actual_rank`: 按操作数读取实际秩 / Read an actual rank by operand index.
///
/// # Returns / 返回
///
/// 预检成功时返回 `Ok(())`，否则返回首个结构化错误。
/// `Ok(())` on success, or the first structured error.
pub fn validate_einsum_call<E>(
    expected_operand_count: usize,
    actual_operand_count: usize,
    mut read_expected_rank: impl FnMut(usize) -> Result<usize, E>,
    mut read_actual_rank: impl FnMut(usize) -> Result<usize, E>,
) -> Result<(), EinsumCallValidationError<E>> {
    if expected_operand_count != actual_operand_count {
        return Err(EinsumCallValidationError::OperandCount {
            expected: expected_operand_count,
            actual: actual_operand_count,
        });
    }

    for operand_index in 0..expected_operand_count {
        let expected = read_expected_rank(operand_index).map_err(|source| {
            EinsumCallValidationError::ExpectedRankRead {
                operand_index,
                source,
            }
        })?;
        let actual = read_actual_rank(operand_index).map_err(|source| {
            EinsumCallValidationError::ActualRankRead {
                operand_index,
                source,
            }
        })?;
        if expected != actual {
            return Err(EinsumCallValidationError::OperandRank {
                operand_index,
                expected,
                actual,
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{EinsumCallValidationError, validate_einsum_call};

    #[test]
    fn operand_count_is_checked_before_any_rank_is_read() {
        let result = validate_einsum_call::<&'static str>(
            2,
            1,
            |_| panic!("expected rank must not be read after a count mismatch"),
            |_| panic!("actual rank must not be read after a count mismatch"),
        );

        assert_eq!(
            result,
            Err(EinsumCallValidationError::OperandCount {
                expected: 2,
                actual: 1,
            })
        );
    }

    #[test]
    fn ranks_are_read_in_order_and_stop_at_the_first_mismatch() {
        let mut expected_reads = Vec::new();
        let mut actual_reads = Vec::new();
        let result = validate_einsum_call(
            3,
            3,
            |index| {
                expected_reads.push(index);
                Ok::<_, &'static str>([2, 3, 4][index])
            },
            |index| {
                actual_reads.push(index);
                Ok::<_, &'static str>([2, 5, 4][index])
            },
        );

        assert_eq!(
            result,
            Err(EinsumCallValidationError::OperandRank {
                operand_index: 1,
                expected: 3,
                actual: 5,
            })
        );
        assert_eq!(expected_reads, [0, 1]);
        assert_eq!(actual_reads, [0, 1]);
    }

    #[test]
    fn rank_access_errors_preserve_the_source_and_operand_index() {
        let expected_error = validate_einsum_call::<&'static str>(
            2,
            2,
            |index| {
                if index == 1 { Err("expected") } else { Ok(1) }
            },
            |_| Ok(1),
        );
        assert_eq!(
            expected_error,
            Err(EinsumCallValidationError::ExpectedRankRead {
                operand_index: 1,
                source: "expected",
            })
        );

        let actual_error = validate_einsum_call::<&'static str>(
            2,
            2,
            |_| Ok(1),
            |index| {
                if index == 0 { Err("actual") } else { Ok(1) }
            },
        );
        assert_eq!(
            actual_error,
            Err(EinsumCallValidationError::ActualRankRead {
                operand_index: 0,
                source: "actual",
            })
        );
    }

    #[test]
    fn matching_counts_and_ranks_accept_the_call() {
        assert_eq!(
            validate_einsum_call::<&'static str>(
                2,
                2,
                |index| Ok([2, 1][index]),
                |index| Ok([2, 1][index]),
            ),
            Ok(())
        );
    }
}
