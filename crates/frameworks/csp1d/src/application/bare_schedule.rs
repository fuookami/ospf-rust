//! 裸值批次排程 / Bare-value batch scheduling
//!
//! 按现有 Python 合同的分配顺序和逐分配批次顺序执行轮询排程。
//! Expands assignments into rows in the existing Python order and performs
//! round-robin scheduling without depending on Python assignment objects.

use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};

/// 一个已排程批次 / One scheduled batch
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BareCsp1dScheduleBatch {
    /// 机器位置 / Machine position
    pub machine_index: usize,
    /// 分配位置 / Assignment position
    pub assignment_index: usize,
    /// 分配内批次序号 / Batch index within the assignment
    pub batch_index: usize,
}

/// 将任意精度执行数量展开为轮询批次 / Expand arbitrary-precision quantities into round-robin batches
///
/// 机器按稳定位置轮询；每个分配的批次序号从零重新开始。负数量与 Python
/// `range(quantity)` 一致，不产生批次。没有机器时结果为空，也不检查数量。
/// Machines rotate by stable position and each assignment restarts its batch
/// index at zero. Negative quantities produce no rows, matching Python
/// `range(quantity)`. With no machines the result is empty without inspecting
/// quantities.
pub fn schedule_bare_csp1d_batches(
    machine_count: usize,
    quantities: &[BigInt],
) -> crate::Csp1dResult<Vec<BareCsp1dScheduleBatch>> {
    if machine_count == 0 {
        return Ok(Vec::new());
    }

    let required_rows = quantities.iter().try_fold(0_usize, |total, quantity| {
        let count = if quantity.is_negative() {
            0
        } else {
            quantity
                .to_usize()
                .ok_or_else(|| crate::Csp1dError::InvalidInput {
                    message: format!("batch quantity exceeds the platform row limit: {quantity}"),
                })?
        };
        total
            .checked_add(count)
            .ok_or_else(|| crate::Csp1dError::InvalidInput {
                message: "total schedule row count exceeds the platform limit".to_owned(),
            })
    })?;

    let mut schedule = Vec::new();
    schedule
        .try_reserve_exact(required_rows)
        .map_err(|error| crate::Csp1dError::InvalidInput {
            message: format!("cannot allocate schedule rows: {error}"),
        })?;

    let mut next_machine = 0_usize;
    for (assignment_index, quantity) in quantities.iter().enumerate() {
        let Some(batch_count) = quantity.to_usize() else {
            // 前面已经验证全部数量，此分支保持防御性。
            // All quantities were validated above; this branch remains defensive.
            continue;
        };
        for batch_index in 0..batch_count {
            schedule.push(BareCsp1dScheduleBatch {
                machine_index: next_machine,
                assignment_index,
                batch_index,
            });
            next_machine = (next_machine + 1) % machine_count;
        }
    }
    Ok(schedule)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quantities(values: &[i64]) -> Vec<BigInt> {
        values.iter().copied().map(BigInt::from).collect()
    }

    #[test]
    fn round_robin_preserves_assignment_and_batch_order() {
        let result = schedule_bare_csp1d_batches(2, &quantities(&[2, 1])).unwrap();
        assert_eq!(
            result,
            vec![
                BareCsp1dScheduleBatch {
                    machine_index: 0,
                    assignment_index: 0,
                    batch_index: 0,
                },
                BareCsp1dScheduleBatch {
                    machine_index: 1,
                    assignment_index: 0,
                    batch_index: 1,
                },
                BareCsp1dScheduleBatch {
                    machine_index: 0,
                    assignment_index: 1,
                    batch_index: 0,
                },
            ]
        );
    }

    #[test]
    fn zero_and_negative_quantities_produce_no_rows() {
        let result = schedule_bare_csp1d_batches(2, &quantities(&[0, -2, 1])).unwrap();
        assert_eq!(
            result,
            vec![BareCsp1dScheduleBatch {
                machine_index: 0,
                assignment_index: 2,
                batch_index: 0,
            }]
        );
    }

    #[test]
    fn no_machines_short_circuits_without_quantity_inspection() {
        let result = schedule_bare_csp1d_batches(0, &[BigInt::from(usize::MAX) + 1]).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn unrepresentable_positive_quantity_fails_explicitly() {
        let error = schedule_bare_csp1d_batches(1, &[BigInt::from(usize::MAX) + 1])
            .expect_err("quantity should exceed the platform row limit");
        assert!(error.to_string().contains("platform row limit"));
    }
}
