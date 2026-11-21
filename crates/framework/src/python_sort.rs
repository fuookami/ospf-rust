//! 框架级 CPython 列表排序兼容 / Framework-level CPython list-sort compatibility
//!
//! Python 迁移入口中的稳定排序必须保留 CPython Timsort 的比较序列，尤其是 `NaN`
//! 对应的不可排序键。本模块提供泛型协议，由各领域类型声明自己的严格小于关系。
//! Stable sorting in migrated Python entry points must preserve CPython Timsort's comparison
//! sequence, especially for unordered `NaN` keys. This module provides the generic protocol while
//! each framework domain declares its own strict-less relation.

const MAX_MINRUN: usize = 64;
const MIN_GALLOP: isize = 7;

#[derive(Debug, Clone, Copy)]
struct Run {
    start: usize,
    len: usize,
    power: usize,
}

/// CPython 稳定排序所需的克隆与严格小于协议 /
/// Clone and strict-less protocol required by CPython-compatible stable sorting
pub trait PythonSortable: Clone {
    /// 判断自身是否严格排在右侧元素之前 / Whether self must strictly precede the right value
    fn python_less(&self, right: &Self) -> bool;
}

/// 允许比较失败的 CPython 排序协议。 / CPython sorting protocol with fallible comparisons.
pub trait TryPythonSortable: Clone {
    /// 比较错误。 / Comparison error.
    type Error;

    /// 判断自身是否严格排在右侧元素之前。 / Whether self strictly precedes the right value.
    fn try_python_less(&self, right: &Self) -> Result<bool, Self::Error>;
}

impl<T: PythonSortable> TryPythonSortable for T {
    type Error = std::convert::Infallible;

    fn try_python_less(&self, right: &Self) -> Result<bool, Self::Error> {
        Ok(self.python_less(right))
    }
}

/// CPython 排序采用的分段策略。 / Run partitioning used by CPython sorting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PythonSortMode {
    /// CPython 3.13 和 3.14 的固定最小段长。 / Fixed minrun in CPython 3.13 and 3.14.
    Cpython313,
    /// CPython 3.15 的均匀分配最小段长。 / Distributed minrun in CPython 3.15.
    Cpython315,
}

/// 原位稳定排序并通过 `python_less` 保留 CPython 比较序列。 /
/// Sort stably in place and preserve CPython's comparison sequence through `python_less`.
pub fn python_list_sort<T: PythonSortable>(values: &mut [T]) {
    python_list_sort_with_mode(values, PythonSortMode::Cpython313);
}

/// 按指定 CPython 版本的分段策略稳定排序。 /
/// Sort stably with the partitioning policy of the specified CPython version.
pub fn python_list_sort_with_mode<T: PythonSortable>(values: &mut [T], mode: PythonSortMode) {
    match try_python_list_sort_with_mode(values, mode) {
        Ok(()) => (),
        Err(never) => match never {},
    }
}

/// 按指定 CPython 策略排序，并立即传播比较错误。 /
/// Sort with the specified CPython policy and immediately propagate comparison errors.
pub fn try_python_list_sort_with_mode<T: TryPythonSortable>(
    values: &mut [T],
    mode: PythonSortMode,
) -> Result<(), T::Error> {
    if values.len() < 2 {
        return Ok(());
    }

    let fixed_minrun = merge_compute_minrun(values.len());
    let mut shift = 0;
    while values.len() >> shift >= MAX_MINRUN {
        shift += 1;
    }
    let mask = (1usize << shift) - 1;
    let mut remainder = 0usize;
    let mut runs = Vec::<Run>::new();
    let mut min_gallop = MIN_GALLOP;
    let mut start = 0;
    while start < values.len() {
        let remaining = values.len() - start;
        let mut run_len = count_run(&mut values[start..])?;
        let minrun = match mode {
            PythonSortMode::Cpython313 => fixed_minrun,
            PythonSortMode::Cpython315 => {
                remainder += values.len() & mask;
                let next = (values.len() >> shift) + (remainder >> shift);
                remainder &= mask;
                next
            }
        };
        if run_len < minrun {
            let force = remaining.min(minrun);
            binary_sort(&mut values[start..start + force], run_len)?;
            run_len = force;
        }

        if let Some(previous) = runs.last().copied() {
            let power = powerloop(previous.start, previous.len, run_len, values.len());
            while runs.len() > 1 && runs[runs.len() - 2].power > power {
                let merge_index = runs.len() - 2;
                merge_at(values, &mut runs, merge_index, &mut min_gallop)?;
            }
            runs.last_mut().expect("previous run exists").power = power;
        }
        runs.push(Run {
            start,
            len: run_len,
            power: 0,
        });
        start += run_len;
    }

    while runs.len() > 1 {
        let mut index = runs.len() - 2;
        if index > 0 && runs[index - 1].len < runs[index + 1].len {
            index -= 1;
        }
        merge_at(values, &mut runs, index, &mut min_gallop)?;
    }
    Ok(())
}

fn count_run<T: TryPythonSortable>(values: &mut [T]) -> Result<usize, T::Error> {
    let len = values.len();
    let mut run = 1;
    while run < len && !less(&values[run], &values[run - 1])? {
        run += 1;
    }
    if run == len {
        return Ok(run);
    }

    if run > 1 {
        if less(&values[0], &values[run - 1])? {
            return Ok(run);
        }
        values[..run].reverse();
    }
    run += 1;

    let mut equal_suffix_len = 0;
    while run < len {
        if less(&values[run], &values[run - 1])? {
            if equal_suffix_len > 0 {
                let suffix_start = run - equal_suffix_len - 1;
                values[suffix_start..run].reverse();
                equal_suffix_len = 0;
            }
        } else if less(&values[run - 1], &values[run])? {
            break;
        } else {
            equal_suffix_len += 1;
        }
        run += 1;
    }
    if equal_suffix_len > 0 {
        let suffix_start = run - equal_suffix_len - 1;
        values[suffix_start..run].reverse();
    }
    values[..run].reverse();

    while run < len && !less(&values[run], &values[run - 1])? {
        run += 1;
    }
    Ok(run)
}

fn binary_sort<T: TryPythonSortable>(
    values: &mut [T],
    sorted_prefix: usize,
) -> Result<(), T::Error> {
    let mut ok = sorted_prefix.max(1);
    while ok < values.len() {
        let pivot = values[ok].clone();
        let mut left = 0;
        let mut right = ok;
        while left < right {
            let midpoint = (left + right) / 2;
            if less(&pivot, &values[midpoint])? {
                right = midpoint;
            } else {
                left = midpoint + 1;
            }
        }
        for index in (left..ok).rev() {
            values[index + 1] = values[index].clone();
        }
        values[left] = pivot;
        ok += 1;
    }
    Ok(())
}

fn merge_compute_minrun(mut len: usize) -> usize {
    let mut remainder = 0;
    while len >= MAX_MINRUN {
        remainder |= len & 1;
        len >>= 1;
    }
    len + remainder
}

fn powerloop(start: usize, left_len: usize, right_len: usize, total_len: usize) -> usize {
    let mut power = 0;
    let mut left = 2 * start + left_len;
    let mut right = left + left_len + right_len;
    loop {
        power += 1;
        if left >= total_len {
            left -= total_len;
            right -= total_len;
        } else if right >= total_len {
            break;
        }
        left <<= 1;
        right <<= 1;
    }
    power
}

fn merge_at<T: TryPythonSortable>(
    values: &mut [T],
    runs: &mut Vec<Run>,
    index: usize,
    min_gallop: &mut isize,
) -> Result<(), T::Error> {
    let left_run = runs[index];
    let right_run = runs[index + 1];
    runs[index].len = left_run.len + right_run.len;
    if index + 3 == runs.len() {
        runs[index + 1] = runs[index + 2];
    }
    runs.pop();

    let mut left_start = left_run.start;
    let mut left_len = left_run.len;
    let right_start = right_run.start;
    let mut right_len = right_run.len;

    let skipped = gallop_right(values, values[right_start].clone(), left_start, left_len, 0)?;
    left_start += skipped;
    left_len -= skipped;
    if left_len == 0 {
        return Ok(());
    }

    right_len = gallop_left(
        values,
        values[left_start + left_len - 1].clone(),
        right_start,
        right_len,
        right_len - 1,
    )?;
    if right_len == 0 {
        return Ok(());
    }

    if left_len <= right_len {
        merge_lo(
            values,
            left_start,
            left_len,
            right_start,
            right_len,
            min_gallop,
        )?;
    } else {
        merge_hi(
            values,
            left_start,
            left_len,
            right_start,
            right_len,
            min_gallop,
        )?;
    }
    Ok(())
}

fn gallop_left<T: TryPythonSortable>(
    values: &[T],
    key: T,
    base: usize,
    len: usize,
    hint: usize,
) -> Result<usize, T::Error> {
    let mut last_offset = 0isize;
    let mut offset = 1isize;
    if less_cost(&values[base + hint], &key)? {
        let maximum = len - hint;
        while (offset as usize) < maximum {
            if less_cost(&values[base + hint + offset as usize], &key)? {
                last_offset = offset;
                offset = (offset << 1) + 1;
            } else {
                break;
            }
        }
        if offset as usize > maximum {
            offset = maximum as isize;
        }
        last_offset += hint as isize;
        offset += hint as isize;
    } else {
        let maximum = hint + 1;
        while (offset as usize) < maximum {
            if less_cost(&values[base + hint - offset as usize], &key)? {
                break;
            }
            last_offset = offset;
            offset = (offset << 1) + 1;
        }
        if offset as usize > maximum {
            offset = maximum as isize;
        }
        let relative = last_offset;
        last_offset = hint as isize - offset;
        offset = hint as isize - relative;
    }

    last_offset += 1;
    while last_offset < offset {
        let midpoint = last_offset + ((offset - last_offset) >> 1);
        if less_cost(&values[base + midpoint as usize], &key)? {
            last_offset = midpoint + 1;
        } else {
            offset = midpoint;
        }
    }
    Ok(offset as usize)
}

fn gallop_right<T: TryPythonSortable>(
    values: &[T],
    key: T,
    base: usize,
    len: usize,
    hint: usize,
) -> Result<usize, T::Error> {
    let mut last_offset = 0isize;
    let mut offset = 1isize;
    if less_cost(&key, &values[base + hint])? {
        let maximum = hint + 1;
        while (offset as usize) < maximum {
            if less_cost(&key, &values[base + hint - offset as usize])? {
                last_offset = offset;
                offset = (offset << 1) + 1;
            } else {
                break;
            }
        }
        if offset as usize > maximum {
            offset = maximum as isize;
        }
        let relative = last_offset;
        last_offset = hint as isize - offset;
        offset = hint as isize - relative;
    } else {
        let maximum = len - hint;
        while (offset as usize) < maximum {
            if less_cost(&key, &values[base + hint + offset as usize])? {
                break;
            }
            last_offset = offset;
            offset = (offset << 1) + 1;
        }
        if offset as usize > maximum {
            offset = maximum as isize;
        }
        last_offset += hint as isize;
        offset += hint as isize;
    }

    last_offset += 1;
    while last_offset < offset {
        let midpoint = last_offset + ((offset - last_offset) >> 1);
        if less_cost(&key, &values[base + midpoint as usize])? {
            offset = midpoint;
        } else {
            last_offset = midpoint + 1;
        }
    }
    Ok(offset as usize)
}

fn merge_lo<T: TryPythonSortable>(
    values: &mut [T],
    left_start: usize,
    mut left_len: usize,
    right_start: usize,
    mut right_len: usize,
    min_gallop: &mut isize,
) -> Result<(), T::Error> {
    let left_temp = values[left_start..left_start + left_len].to_vec();
    let mut left_index = 0;
    let mut right_index = right_start;
    let mut destination = left_start;

    macro_rules! try_merge {
        ($result:expr) => {
            match $result {
                Ok(value) => value,
                Err(error) => {
                    copy_from_left(values, &left_temp, left_index, destination, left_len);
                    return Err(error);
                }
            }
        };
    }

    values[destination] = values[right_index].clone();
    destination += 1;
    right_index += 1;
    right_len -= 1;
    if right_len == 0 {
        copy_from_left(values, &left_temp, left_index, destination, left_len);
        return Ok(());
    }
    if left_len == 1 {
        copy_right_then_left(
            values,
            left_temp[0].clone(),
            right_index,
            destination,
            right_len,
        );
        return Ok(());
    }

    let mut local_min_gallop = *min_gallop;
    loop {
        let mut left_wins = 0;
        let mut right_wins = 0;
        loop {
            if try_merge!(less(&values[right_index], &left_temp[left_index])) {
                values[destination] = values[right_index].clone();
                destination += 1;
                right_index += 1;
                right_len -= 1;
                right_wins += 1;
                left_wins = 0;
                if right_len == 0 {
                    copy_from_left(values, &left_temp, left_index, destination, left_len);
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
                if right_wins >= local_min_gallop {
                    break;
                }
            } else {
                values[destination] = left_temp[left_index].clone();
                destination += 1;
                left_index += 1;
                left_len -= 1;
                left_wins += 1;
                right_wins = 0;
                if left_len == 1 {
                    copy_right_then_left(
                        values,
                        left_temp[left_index].clone(),
                        right_index,
                        destination,
                        right_len,
                    );
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
                if left_wins >= local_min_gallop {
                    break;
                }
            }
        }

        local_min_gallop += 1;
        loop {
            local_min_gallop -= isize::from(local_min_gallop > 1);
            *min_gallop = local_min_gallop;

            let count = try_merge!(gallop_right(
                &left_temp,
                values[right_index].clone(),
                left_index,
                left_len,
                0,
            ));
            left_wins = count as isize;
            if count > 0 {
                copy_from_left(values, &left_temp, left_index, destination, count);
                destination += count;
                left_index += count;
                left_len -= count;
                if left_len == 1 {
                    copy_right_then_left(
                        values,
                        left_temp[left_index].clone(),
                        right_index,
                        destination,
                        right_len,
                    );
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
                if left_len == 0 {
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
            }

            values[destination] = values[right_index].clone();
            destination += 1;
            right_index += 1;
            right_len -= 1;
            if right_len == 0 {
                copy_from_left(values, &left_temp, left_index, destination, left_len);
                *min_gallop = local_min_gallop;
                return Ok(());
            }

            let count = try_merge!(gallop_left(
                values,
                left_temp[left_index].clone(),
                right_index,
                right_len,
                0,
            ));
            right_wins = count as isize;
            if count > 0 {
                copy_from_right(values, right_index, destination, count);
                destination += count;
                right_index += count;
                right_len -= count;
                if right_len == 0 {
                    copy_from_left(values, &left_temp, left_index, destination, left_len);
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
            }

            values[destination] = left_temp[left_index].clone();
            destination += 1;
            left_index += 1;
            left_len -= 1;
            if left_len == 1 {
                copy_right_then_left(
                    values,
                    left_temp[left_index].clone(),
                    right_index,
                    destination,
                    right_len,
                );
                *min_gallop = local_min_gallop;
                return Ok(());
            }

            if left_wins < MIN_GALLOP && right_wins < MIN_GALLOP {
                break;
            }
        }
        local_min_gallop += 1;
        *min_gallop = local_min_gallop;
    }
}

fn merge_hi<T: TryPythonSortable>(
    values: &mut [T],
    left_start: usize,
    left_len: usize,
    right_start: usize,
    right_len: usize,
    min_gallop: &mut isize,
) -> Result<(), T::Error> {
    let right_temp = values[right_start..right_start + right_len].to_vec();
    let mut remaining_left = left_len;
    let mut remaining_right = right_len;
    let mut left_index = left_start + remaining_left - 1;
    let mut destination = right_start + right_len - 1;

    macro_rules! try_merge {
        ($result:expr) => {
            match $result {
                Ok(value) => value,
                Err(error) => {
                    finish_merge_hi_right(values, &right_temp, destination, remaining_right);
                    return Err(error);
                }
            }
        };
    }

    values[destination] = values[left_index].clone();
    destination -= 1;
    remaining_left -= 1;
    if remaining_left == 0 {
        finish_merge_hi_right(values, &right_temp, destination, remaining_right);
        return Ok(());
    }
    left_index -= 1;
    if remaining_right == 1 {
        finish_merge_hi_left(values, &right_temp, left_start, destination, remaining_left);
        return Ok(());
    }

    let mut local_min_gallop = *min_gallop;
    loop {
        let mut left_wins = 0;
        let mut right_wins = 0;
        loop {
            if try_merge!(less(&right_temp[remaining_right - 1], &values[left_index])) {
                values[destination] = values[left_index].clone();
                destination -= 1;
                remaining_left -= 1;
                left_wins += 1;
                right_wins = 0;
                if remaining_left == 0 {
                    finish_merge_hi_right(values, &right_temp, destination, remaining_right);
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
                left_index -= 1;
                if left_wins >= local_min_gallop {
                    break;
                }
            } else {
                values[destination] = right_temp[remaining_right - 1].clone();
                destination -= 1;
                remaining_right -= 1;
                right_wins += 1;
                left_wins = 0;
                if remaining_right == 1 {
                    finish_merge_hi_left(
                        values,
                        &right_temp,
                        left_start,
                        destination,
                        remaining_left,
                    );
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
                if right_wins >= local_min_gallop {
                    break;
                }
            }
        }

        local_min_gallop += 1;
        loop {
            local_min_gallop -= isize::from(local_min_gallop > 1);
            *min_gallop = local_min_gallop;

            let mut count = try_merge!(gallop_right(
                values,
                right_temp[remaining_right - 1].clone(),
                left_start,
                remaining_left,
                remaining_left - 1,
            ));
            count = remaining_left - count;
            left_wins = count as isize;
            if count > 0 {
                copy_left_tail(values, left_index, destination, count);
                destination -= count;
                remaining_left -= count;
                if remaining_left == 0 {
                    finish_merge_hi_right(values, &right_temp, destination, remaining_right);
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
                left_index -= count;
            }

            values[destination] = right_temp[remaining_right - 1].clone();
            destination -= 1;
            remaining_right -= 1;
            if remaining_right == 1 {
                finish_merge_hi_left(values, &right_temp, left_start, destination, remaining_left);
                *min_gallop = local_min_gallop;
                return Ok(());
            }

            let mut count = try_merge!(gallop_left(
                &right_temp,
                values[left_index].clone(),
                0,
                remaining_right,
                remaining_right - 1,
            ));
            count = remaining_right - count;
            right_wins = count as isize;
            if count > 0 {
                copy_right_tail(values, &right_temp, remaining_right, destination, count);
                destination -= count;
                remaining_right -= count;
                if remaining_right == 1 {
                    finish_merge_hi_left(
                        values,
                        &right_temp,
                        left_start,
                        destination,
                        remaining_left,
                    );
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
                if remaining_right == 0 {
                    finish_merge_hi_right(values, &right_temp, destination, 0);
                    *min_gallop = local_min_gallop;
                    return Ok(());
                }
            }

            values[destination] = values[left_index].clone();
            destination -= 1;
            remaining_left -= 1;
            if remaining_left == 0 {
                finish_merge_hi_right(values, &right_temp, destination, remaining_right);
                *min_gallop = local_min_gallop;
                return Ok(());
            }
            left_index -= 1;

            if left_wins < MIN_GALLOP && right_wins < MIN_GALLOP {
                break;
            }
        }
        local_min_gallop += 1;
        *min_gallop = local_min_gallop;
    }
}

fn finish_merge_hi_right<T: Clone>(
    values: &mut [T],
    right: &[T],
    destination: usize,
    count: usize,
) {
    if count == 0 {
        return;
    }
    let start = destination + 1 - count;
    values[start..start + count].clone_from_slice(&right[..count]);
}

fn finish_merge_hi_left<T: Clone>(
    values: &mut [T],
    right: &[T],
    left_start: usize,
    destination: usize,
    left_len: usize,
) {
    let copy_start = destination + 1 - left_len;
    let copied = values[left_start..left_start + left_len].to_vec();
    values[copy_start..copy_start + left_len].clone_from_slice(&copied);
    values[copy_start - 1] = right[0].clone();
}

fn copy_from_left<T: Clone>(
    values: &mut [T],
    left: &[T],
    source: usize,
    destination: usize,
    count: usize,
) {
    values[destination..destination + count].clone_from_slice(&left[source..source + count]);
}

fn copy_from_right<T: Clone>(values: &mut [T], source: usize, destination: usize, count: usize) {
    let copied = values[source..source + count].to_vec();
    values[destination..destination + count].clone_from_slice(&copied);
}

fn copy_right_then_left<T: Clone>(
    values: &mut [T],
    left: T,
    right_start: usize,
    destination: usize,
    right_len: usize,
) {
    copy_from_right(values, right_start, destination, right_len);
    values[destination + right_len] = left;
}

fn copy_left_tail<T: Clone>(values: &mut [T], left_index: usize, destination: usize, count: usize) {
    let source = left_index + 1 - count;
    let target = destination + 1 - count;
    let copied = values[source..source + count].to_vec();
    values[target..target + count].clone_from_slice(&copied);
}

fn copy_right_tail<T: Clone>(
    values: &mut [T],
    right: &[T],
    remaining_right: usize,
    destination: usize,
    count: usize,
) {
    let target = destination + 1 - count;
    values[target..target + count]
        .clone_from_slice(&right[remaining_right - count..remaining_right]);
}

fn less<T: TryPythonSortable>(left: &T, right: &T) -> Result<bool, T::Error> {
    left.try_python_less(right)
}

fn less_cost<T: TryPythonSortable>(left: &T, right: &T) -> Result<bool, T::Error> {
    left.try_python_less(right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Clone)]
    struct Key(i32);

    impl PythonSortable for Key {
        fn python_less(&self, right: &Self) -> bool {
            self.0 < right.0
        }
    }

    #[test]
    fn galloping_from_a_nonzero_hint_uses_the_hint_as_origin() {
        let values = [Key(0), Key(2), Key(4), Key(6), Key(8)];
        assert_eq!(gallop_left(&values, Key(5), 0, values.len(), 2).unwrap(), 3);
        assert_eq!(
            gallop_right(&values, Key(5), 0, values.len(), 2).unwrap(),
            3
        );
    }

    #[test]
    fn fallible_sort_stops_at_each_comparison_failure() {
        #[derive(Clone)]
        struct FallibleKey {
            value: usize,
            calls: Rc<Cell<usize>>,
            fail_at: usize,
        }

        impl TryPythonSortable for FallibleKey {
            type Error = usize;

            fn try_python_less(&self, right: &Self) -> Result<bool, Self::Error> {
                let call = self.calls.get() + 1;
                self.calls.set(call);
                if call == self.fail_at {
                    Err(call)
                } else {
                    Ok(self.value < right.value)
                }
            }
        }

        for (mode, len) in [PythonSortMode::Cpython313, PythonSortMode::Cpython315]
            .into_iter()
            .flat_map(|mode| [2, 17, 64, 65, 129, 257].map(|len| (mode, len)))
        {
            let calls = Rc::new(Cell::new(0));
            let make_values = |fail_at| {
                (0..len)
                    .map(|index| FallibleKey {
                        value: (index * 37 + 11) % len,
                        calls: calls.clone(),
                        fail_at,
                    })
                    .collect::<Vec<_>>()
            };
            let mut values = make_values(usize::MAX);
            try_python_list_sort_with_mode(&mut values, mode).unwrap();
            let total = calls.get();
            assert!(values.windows(2).all(|pair| pair[0].value <= pair[1].value));
            for failure in 1..=total {
                calls.set(0);
                let mut values = make_values(failure);
                assert_eq!(
                    try_python_list_sort_with_mode(&mut values, mode),
                    Err(failure),
                );
                assert_eq!(calls.get(), failure);
                let mut remaining = values.iter().map(|entry| entry.value).collect::<Vec<_>>();
                remaining.sort_unstable();
                assert_eq!(
                    remaining,
                    (0..len).collect::<Vec<_>>(),
                    "mode {mode:?}, len {len}, failure {failure}"
                );
                if len == 64 && failure == 250 {
                    // 比较失败时的部分顺序来自 CPython 3.13 和 3.15。 /
                    // The partial order after the failed comparison comes from CPython 3.13 and 3.15.
                    assert_eq!(
                        values.iter().map(|entry| entry.value).collect::<Vec<_>>(),
                        [
                            0, 3, 4, 6, 7, 10, 11, 13, 14, 17, 20, 21, 23, 24, 27, 30, 31, 33, 34,
                            37, 40, 41, 44, 47, 48, 50, 51, 54, 57, 58, 60, 1, 2, 5, 8, 9, 12, 15,
                            16, 18, 19, 22, 25, 26, 28, 29, 32, 35, 36, 38, 39, 42, 43, 45, 46, 49,
                            52, 53, 55, 56, 59, 61, 62, 63,
                        ],
                        "mode {mode:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn fallible_merges_restore_each_element_at_each_comparison_failure() {
        #[derive(Clone)]
        struct Key {
            value: usize,
            calls: Rc<Cell<usize>>,
            fail_at: usize,
        }

        impl TryPythonSortable for Key {
            type Error = usize;

            fn try_python_less(&self, right: &Self) -> Result<bool, Self::Error> {
                let call = self.calls.get() + 1;
                self.calls.set(call);
                if call == self.fail_at {
                    Err(call)
                } else {
                    Ok(self.value < right.value)
                }
            }
        }

        let cases = [
            (
                (10..25).chain(100..115).chain(200..210).collect::<Vec<_>>(),
                (0..10)
                    .chain(25..50)
                    .chain(115..150)
                    .chain(190..200)
                    .collect::<Vec<_>>(),
                true,
            ),
            (
                (10..40).chain(100..130).chain(200..230).collect::<Vec<_>>(),
                (0..10).chain(40..55).chain(130..145).collect::<Vec<_>>(),
                false,
            ),
        ];
        for (left, right, low) in cases {
            let left_len = left.len();
            let right_len = right.len();
            let initial = left.into_iter().chain(right).collect::<Vec<_>>();
            let mut expected = initial.clone();
            expected.sort_unstable();
            let calls = Rc::new(Cell::new(0));
            let make_values = |fail_at| {
                initial
                    .iter()
                    .map(|value| Key {
                        value: *value,
                        calls: calls.clone(),
                        fail_at,
                    })
                    .collect::<Vec<_>>()
            };
            let merge = |values: &mut [Key]| {
                let mut min_gallop = MIN_GALLOP;
                if low {
                    merge_lo(values, 0, left_len, left_len, right_len, &mut min_gallop)
                } else {
                    merge_hi(values, 0, left_len, left_len, right_len, &mut min_gallop)
                }
            };
            let mut values = make_values(usize::MAX);
            merge(&mut values).unwrap();
            assert_eq!(
                values.iter().map(|entry| entry.value).collect::<Vec<_>>(),
                expected
            );
            let total = calls.get();
            for failure in 1..=total {
                calls.set(0);
                let mut values = make_values(failure);
                assert_eq!(merge(&mut values), Err(failure));
                let mut remaining = values.iter().map(|entry| entry.value).collect::<Vec<_>>();
                remaining.sort_unstable();
                assert_eq!(remaining, expected, "low {low}, failure {failure}");
            }
        }
    }

    #[test]
    fn minrun_policy_matches_cpython_versions_for_unordered_keys() {
        #[derive(Clone)]
        struct IndexedFloat(usize, f64);

        impl PythonSortable for IndexedFloat {
            fn python_less(&self, right: &Self) -> bool {
                self.1 < right.1
            }
        }

        let mut values = (0..65)
            .map(|index| IndexedFloat(index, 0.0))
            .collect::<Vec<_>>();
        for index in [24, 32, 54] {
            values[index].1 = 1.0;
        }
        values[26].1 = f64::NAN;
        let sort = |mode| {
            let mut result = values.clone();
            result.reverse();
            python_list_sort_with_mode(&mut result, mode);
            result.reverse();
            result.into_iter().map(|value| value.0).collect::<Vec<_>>()
        };
        let legacy = sort(PythonSortMode::Cpython313);
        let modern = sort(PythonSortMode::Cpython315);
        assert_eq!(&legacy[..4], &[24, 32, 0, 1]);
        assert_eq!(legacy.iter().position(|index| *index == 54), Some(28));
        assert_eq!(&modern[..4], &[24, 32, 54, 0]);
    }
}
