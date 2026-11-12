//! CPython 列表排序兼容 / CPython list-sort compatibility
//!
//! `MaterialOptimizer.rank_materials` 原先通过 Python `list.sort` 排序。普通浮点键可用
//! 任意稳定排序得到相同结果，但 `NaN` 不可比较，实际顺序由 CPython Timsort 的比较序列
//! 决定。本模块只复现该比较协议，避免迁移后擅自改变公开顺序。
//! The former `MaterialOptimizer.rank_materials` used Python `list.sort`. Any stable sort matches for
//! ordinary floating-point keys, but `NaN` is unordered and its observable order depends on CPython
//! Timsort's comparison sequence. This module reproduces only that protocol to avoid a public-order change.

use super::MaterialSelection2;

const MAX_MINRUN: usize = 64;
const MIN_GALLOP: isize = 7;

#[derive(Debug, Clone, Copy)]
struct Run {
    start: usize,
    len: usize,
    power: usize,
}

#[derive(Debug, Clone, Copy)]
struct CostKey {
    total_cost: f64,
}

impl From<&MaterialSelection2> for CostKey {
    fn from(value: &MaterialSelection2) -> Self {
        Self {
            total_cost: value.total_cost,
        }
    }
}

pub(super) fn python_list_sort(values: &mut [MaterialSelection2]) {
    if values.len() < 2 {
        return;
    }

    let minrun = merge_compute_minrun(values.len());
    let mut runs = Vec::<Run>::new();
    let mut min_gallop = MIN_GALLOP;
    let mut start = 0;
    while start < values.len() {
        let remaining = values.len() - start;
        let mut run_len = count_run(&mut values[start..]);
        if run_len < minrun {
            let force = remaining.min(minrun);
            binary_sort(&mut values[start..start + force], run_len);
            run_len = force;
        }

        if let Some(previous) = runs.last().copied() {
            let power = powerloop(previous.start, previous.len, run_len, values.len());
            while runs.len() > 1 && runs[runs.len() - 2].power > power {
                let merge_index = runs.len() - 2;
                merge_at(values, &mut runs, merge_index, &mut min_gallop);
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
        merge_at(values, &mut runs, index, &mut min_gallop);
    }
}

fn count_run(values: &mut [MaterialSelection2]) -> usize {
    let len = values.len();
    let mut run = 1;
    while run < len && !less(&values[run], &values[run - 1]) {
        run += 1;
    }
    if run == len {
        return run;
    }

    if run > 1 {
        if less(&values[0], &values[run - 1]) {
            return run;
        }
        values[..run].reverse();
    }
    run += 1;

    let mut equal_suffix_len = 0;
    while run < len {
        if less(&values[run], &values[run - 1]) {
            if equal_suffix_len > 0 {
                let suffix_start = run - equal_suffix_len - 1;
                values[suffix_start..run].reverse();
                equal_suffix_len = 0;
            }
        } else if less(&values[run - 1], &values[run]) {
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

    while run < len && !less(&values[run], &values[run - 1]) {
        run += 1;
    }
    run
}

fn binary_sort(values: &mut [MaterialSelection2], sorted_prefix: usize) {
    let mut ok = sorted_prefix.max(1);
    while ok < values.len() {
        let pivot = values[ok].clone();
        let mut left = 0;
        let mut right = ok;
        while left < right {
            let midpoint = (left + right) / 2;
            if less(&pivot, &values[midpoint]) {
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

fn merge_at(
    values: &mut [MaterialSelection2],
    runs: &mut Vec<Run>,
    index: usize,
    min_gallop: &mut isize,
) {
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

    let skipped = gallop_right(
        values,
        CostKey::from(&values[right_start]),
        left_start,
        left_len,
        0,
    );
    left_start += skipped;
    left_len -= skipped;
    if left_len == 0 {
        return;
    }

    right_len = gallop_left(
        values,
        CostKey::from(&values[left_start + left_len - 1]),
        right_start,
        right_len,
        right_len - 1,
    );
    if right_len == 0 {
        return;
    }

    if left_len <= right_len {
        merge_lo(
            values,
            left_start,
            left_len,
            right_start,
            right_len,
            min_gallop,
        );
    } else {
        merge_hi(
            values,
            left_start,
            left_len,
            right_start,
            right_len,
            min_gallop,
        );
    }
}

fn gallop_left(
    values: &[MaterialSelection2],
    key: CostKey,
    base: usize,
    len: usize,
    hint: usize,
) -> usize {
    let mut last_offset = 0isize;
    let mut offset = 1isize;
    if less_cost(CostKey::from(&values[base + hint]), key) {
        let maximum = len - hint;
        while (offset as usize) < maximum {
            if less_cost(CostKey::from(&values[base + offset as usize]), key) {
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
            if less_cost(CostKey::from(&values[base + hint - offset as usize]), key) {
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
        if less_cost(CostKey::from(&values[base + midpoint as usize]), key) {
            last_offset = midpoint + 1;
        } else {
            offset = midpoint;
        }
    }
    offset as usize
}

fn gallop_right(
    values: &[MaterialSelection2],
    key: CostKey,
    base: usize,
    len: usize,
    hint: usize,
) -> usize {
    let mut last_offset = 0isize;
    let mut offset = 1isize;
    if less_cost(key, CostKey::from(&values[base + hint])) {
        let maximum = hint + 1;
        while (offset as usize) < maximum {
            if less_cost(key, CostKey::from(&values[base + hint - offset as usize])) {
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
            if less_cost(key, CostKey::from(&values[base + offset as usize])) {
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
        if less_cost(key, CostKey::from(&values[base + midpoint as usize])) {
            offset = midpoint;
        } else {
            last_offset = midpoint + 1;
        }
    }
    offset as usize
}

fn merge_lo(
    values: &mut [MaterialSelection2],
    left_start: usize,
    mut left_len: usize,
    right_start: usize,
    mut right_len: usize,
    min_gallop: &mut isize,
) {
    let left_temp = values[left_start..left_start + left_len].to_vec();
    let mut left_index = 0;
    let mut right_index = right_start;
    let mut destination = left_start;

    values[destination] = values[right_index].clone();
    destination += 1;
    right_index += 1;
    right_len -= 1;
    if right_len == 0 {
        copy_from_left(values, &left_temp, left_index, destination, left_len);
        return;
    }
    if left_len == 1 {
        copy_right_then_left(
            values,
            left_temp[0].clone(),
            right_index,
            destination,
            right_len,
        );
        return;
    }

    let mut local_min_gallop = *min_gallop;
    loop {
        let mut left_wins = 0;
        let mut right_wins = 0;
        loop {
            if less(&values[right_index], &left_temp[left_index]) {
                values[destination] = values[right_index].clone();
                destination += 1;
                right_index += 1;
                right_len -= 1;
                right_wins += 1;
                left_wins = 0;
                if right_len == 0 {
                    copy_from_left(values, &left_temp, left_index, destination, left_len);
                    *min_gallop = local_min_gallop;
                    return;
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
                    return;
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

            let count = gallop_right(
                &left_temp,
                CostKey::from(&values[right_index]),
                left_index,
                left_len,
                0,
            );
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
                    return;
                }
                if left_len == 0 {
                    *min_gallop = local_min_gallop;
                    return;
                }
            }

            values[destination] = values[right_index].clone();
            destination += 1;
            right_index += 1;
            right_len -= 1;
            if right_len == 0 {
                copy_from_left(values, &left_temp, left_index, destination, left_len);
                *min_gallop = local_min_gallop;
                return;
            }

            let count = gallop_left(
                values,
                CostKey::from(&left_temp[left_index]),
                right_index,
                right_len,
                0,
            );
            right_wins = count as isize;
            if count > 0 {
                copy_from_right(values, right_index, destination, count);
                destination += count;
                right_index += count;
                right_len -= count;
                if right_len == 0 {
                    copy_from_left(values, &left_temp, left_index, destination, left_len);
                    *min_gallop = local_min_gallop;
                    return;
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
                return;
            }

            if left_wins < MIN_GALLOP && right_wins < MIN_GALLOP {
                break;
            }
        }
        local_min_gallop += 1;
        *min_gallop = local_min_gallop;
    }
}

fn merge_hi(
    values: &mut [MaterialSelection2],
    left_start: usize,
    left_len: usize,
    right_start: usize,
    right_len: usize,
    min_gallop: &mut isize,
) {
    let right_temp = values[right_start..right_start + right_len].to_vec();
    let mut remaining_left = left_len;
    let mut remaining_right = right_len;
    let mut left_index = left_start + remaining_left - 1;
    let mut destination = right_start + right_len - 1;

    values[destination] = values[left_index].clone();
    destination -= 1;
    remaining_left -= 1;
    if remaining_left == 0 {
        finish_merge_hi_right(values, &right_temp, destination, remaining_right);
        return;
    }
    left_index -= 1;
    if remaining_right == 1 {
        finish_merge_hi_left(values, &right_temp, left_start, destination, remaining_left);
        return;
    }

    let mut local_min_gallop = *min_gallop;
    loop {
        let mut left_wins = 0;
        let mut right_wins = 0;
        loop {
            if less(&right_temp[remaining_right - 1], &values[left_index]) {
                values[destination] = values[left_index].clone();
                destination -= 1;
                remaining_left -= 1;
                left_wins += 1;
                right_wins = 0;
                if remaining_left == 0 {
                    finish_merge_hi_right(values, &right_temp, destination, remaining_right);
                    *min_gallop = local_min_gallop;
                    return;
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
                    return;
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

            let mut count = gallop_right(
                values,
                CostKey::from(&right_temp[remaining_right - 1]),
                left_start,
                remaining_left,
                remaining_left - 1,
            );
            count = remaining_left - count;
            left_wins = count as isize;
            if count > 0 {
                copy_left_tail(values, left_index, destination, count);
                destination -= count;
                left_index -= count;
                remaining_left -= count;
                if remaining_left == 0 {
                    finish_merge_hi_right(values, &right_temp, destination, remaining_right);
                    *min_gallop = local_min_gallop;
                    return;
                }
            }

            values[destination] = right_temp[remaining_right - 1].clone();
            destination -= 1;
            remaining_right -= 1;
            if remaining_right == 1 {
                finish_merge_hi_left(values, &right_temp, left_start, destination, remaining_left);
                *min_gallop = local_min_gallop;
                return;
            }

            let mut count = gallop_left(
                &right_temp,
                CostKey::from(&values[left_index]),
                0,
                remaining_right,
                remaining_right - 1,
            );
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
                    return;
                }
                if remaining_right == 0 {
                    finish_merge_hi_right(values, &right_temp, destination, 0);
                    *min_gallop = local_min_gallop;
                    return;
                }
            }

            values[destination] = values[left_index].clone();
            destination -= 1;
            remaining_left -= 1;
            if remaining_left == 0 {
                finish_merge_hi_right(values, &right_temp, destination, remaining_right);
                *min_gallop = local_min_gallop;
                return;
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

fn finish_merge_hi_right(
    values: &mut [MaterialSelection2],
    right: &[MaterialSelection2],
    destination: usize,
    count: usize,
) {
    if count == 0 {
        return;
    }
    let start = destination + 1 - count;
    values[start..start + count].clone_from_slice(&right[..count]);
}

fn finish_merge_hi_left(
    values: &mut [MaterialSelection2],
    right: &[MaterialSelection2],
    left_start: usize,
    destination: usize,
    left_len: usize,
) {
    let copy_start = destination + 1 - left_len;
    let copied = values[left_start..left_start + left_len].to_vec();
    values[copy_start..copy_start + left_len].clone_from_slice(&copied);
    values[copy_start - 1] = right[0].clone();
}

fn copy_from_left(
    values: &mut [MaterialSelection2],
    left: &[MaterialSelection2],
    source: usize,
    destination: usize,
    count: usize,
) {
    values[destination..destination + count].clone_from_slice(&left[source..source + count]);
}

fn copy_from_right(
    values: &mut [MaterialSelection2],
    source: usize,
    destination: usize,
    count: usize,
) {
    let copied = values[source..source + count].to_vec();
    values[destination..destination + count].clone_from_slice(&copied);
}

fn copy_right_then_left(
    values: &mut [MaterialSelection2],
    left: MaterialSelection2,
    right_start: usize,
    destination: usize,
    right_len: usize,
) {
    copy_from_right(values, right_start, destination, right_len);
    values[destination + right_len] = left;
}

fn copy_left_tail(
    values: &mut [MaterialSelection2],
    left_index: usize,
    destination: usize,
    count: usize,
) {
    let source = left_index + 1 - count;
    let target = destination + 1 - count;
    let copied = values[source..source + count].to_vec();
    values[target..target + count].clone_from_slice(&copied);
}

fn copy_right_tail(
    values: &mut [MaterialSelection2],
    right: &[MaterialSelection2],
    remaining_right: usize,
    destination: usize,
    count: usize,
) {
    let target = destination + 1 - count;
    values[target..target + count]
        .clone_from_slice(&right[remaining_right - count..remaining_right]);
}

fn less(left: &MaterialSelection2, right: &MaterialSelection2) -> bool {
    less_cost(CostKey::from(left), CostKey::from(right))
}

fn less_cost(left: CostKey, right: CostKey) -> bool {
    left.total_cost < right.total_cost
}
