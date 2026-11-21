//! 一维启发式装箱的应用语义。 / Application semantics for one-dimensional heuristic packing.

use std::collections::BTreeSet;

use ospf_rust_core::error::{CoreError, ModelError, Result};
use ospf_rust_framework::python_sort::{
    PythonSortMode, PythonSortable, python_list_sort_with_mode,
};
use ospf_rust_framework::python_sum::CompensatedSum;

fn invalid(message: impl Into<String>) -> CoreError {
    ModelError::InvalidConstraint(format!("BPP1D heuristic packing: {}", message.into())).into()
}

/// 裸 float 兼容入口中的一件物品。 / One item at the bare-float compatibility boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct PackingItem {
    /// 物品身份。 / Item identity.
    pub item_key: String,
    /// 一维宽度。 / One-dimensional width.
    pub width: f64,
    /// 参与合并分组的辅助高度。 / Auxiliary height used by merge grouping.
    pub height: f64,
    /// 物品重量。 / Item weight.
    pub weight: f64,
}

impl PackingItem {
    /// 物品面积。 / Item area.
    pub fn area(&self) -> f64 {
        self.width * self.height
    }
}

#[derive(Clone)]
struct IndexedWidth {
    index: usize,
    width: f64,
}

impl PythonSortable for IndexedWidth {
    fn python_less(&self, right: &Self) -> bool {
        self.width < right.width
    }
}

/// 装箱后使用的业务约束类型。 / Business constraint types checked after packing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackingConstraintType {
    /// 指定物品总重量上限。 / Aggregate weight limit for selected items.
    WeightLimit,
    /// 指定物品不能同时出现在同一箱。 / Selected items cannot share a bin.
    ItemExclusion,
    /// 指定物品必须同进同出。 / Selected items must occur in the same bins.
    ItemGrouping,
}

/// 装箱后检查的业务约束。 / Business constraint checked after packing.
#[derive(Debug, Clone, PartialEq)]
pub struct PackingConstraint {
    /// 约束身份。 / Constraint identity.
    pub constraint_key: String,
    /// 约束种类。 / Constraint kind.
    pub constraint_type: PackingConstraintType,
    /// 受约束的物品身份。 / Constrained item identities.
    pub item_keys: Vec<String>,
    /// 重量上限；其他约束忽略该字段。 / Weight bound; other constraints ignore it.
    pub max_value: f64,
}

/// 组合后的箱内物品。 / Items grouped into one bin.
#[derive(Debug, Clone, PartialEq)]
pub struct PackingBin {
    /// 箱实例身份。 / Bin-instance identity.
    pub bin_key: String,
    /// 箱容量。 / Bin capacity.
    pub capacity: f64,
    /// 按装箱顺序排列的物品。 / Items in packing order.
    pub items: Vec<PackingItem>,
}

impl PackingBin {
    /// 按 CPython 3.13 补偿求和计算已用容量。 /
    /// Compute used capacity with CPython 3.13 compensated summation.
    pub fn used_capacity(&self) -> f64 {
        compensated_float_sum(self.items.iter().map(|item| item.width))
    }

    /// 保留原有“先截断到零再比较”的剩余容量语义。 /
    /// Preserve the original remaining-capacity semantics, clamped before comparison.
    pub fn remaining_capacity(&self) -> f64 {
        python_max(0.0, self.capacity - self.used_capacity())
    }

    /// 箱内是否已达到容量容差。 / Whether the bin reached the capacity tolerance.
    pub fn is_full(&self) -> bool {
        self.remaining_capacity() <= 1e-9
    }

    /// 按 CPython 3.13 补偿求和计算箱内总重量。 /
    /// Compute bin weight with CPython 3.13 compensated summation.
    pub fn total_weight(&self) -> f64 {
        compensated_float_sum(self.items.iter().map(|item| item.weight))
    }

    /// 已装入物品数量。 / Number of packed items.
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
}

/// 一次物品放置。 / One item placement.
#[derive(Debug, Clone, PartialEq)]
pub struct PackingPlacement {
    /// 被放置的物品。 / Packed item.
    pub item: PackingItem,
    /// 目标箱身份。 / Target bin identity.
    pub bin_key: String,
    /// 箱内起点。 / Start position in the bin.
    pub position: f64,
}

impl PackingPlacement {
    /// 物品结束位置。 / Item end position.
    pub fn end_position(&self) -> f64 {
        self.position + self.item.width
    }
}

/// 兼容入口的完整装箱解。 / Complete packing solution at the compatibility boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct PackingSolution {
    /// 解身份。 / Solution identity.
    pub solution_key: String,
    /// 全部箱子。 / All bins.
    pub bins: Vec<PackingBin>,
    /// 目标值。 / Objective value.
    pub objective_value: f64,
}

impl PackingSolution {
    /// 使用的箱数。 / Number of used bins.
    pub fn bin_count(&self) -> usize {
        self.bins.len()
    }

    /// 全部箱内物品数。 / Total number of packed items.
    pub fn total_items(&self) -> usize {
        self.bins.iter().map(PackingBin::item_count).sum()
    }

    /// 按箱顺序和 Python 补偿求和计算总重量。 /
    /// Compute total weight in bin order with Python compensated summation.
    pub fn total_weight(&self) -> f64 {
        compensated_float_sum(self.bins.iter().map(PackingBin::total_weight))
    }

    /// 仅使用正容量箱子的平均填充率。 /
    /// Average fill rate using only bins with positive capacity.
    pub fn average_fill_rate(&self) -> f64 {
        if self.bins.is_empty() {
            return 0.0;
        }
        let rates = self
            .bins
            .iter()
            .filter(|bin| bin.capacity > 0.0)
            .map(|bin| bin.used_capacity() / bin.capacity)
            .collect::<Vec<_>>();
        if rates.is_empty() {
            0.0
        } else {
            let rate_count = rates.len();
            compensated_float_sum(rates) / rate_count as f64
        }
    }
}

impl PackingConstraint {
    /// 是否为重量限制。 / Whether this is a weight-limit constraint.
    pub fn is_weight_limit(&self) -> bool {
        self.constraint_type == PackingConstraintType::WeightLimit
    }

    /// 是否为物品互斥。 / Whether this is an item-exclusion constraint.
    pub fn is_item_exclusion(&self) -> bool {
        self.constraint_type == PackingConstraintType::ItemExclusion
    }

    /// 是否为物品分组。 / Whether this is an item-grouping constraint.
    pub fn is_item_grouping(&self) -> bool {
        self.constraint_type == PackingConstraintType::ItemGrouping
    }
}

/// 首次适应装箱及其详细放置。 / First-fit packing with detailed placements.
#[derive(Debug, Clone, PartialEq)]
pub struct PackedItems {
    /// 完整解。 / Complete solution.
    pub solution: PackingSolution,
    /// 按物品处理顺序记录的位置。 / Positions in item-processing order.
    pub placements: Vec<PackingPlacement>,
    /// 每个箱内物品在输入序列中的下标。 / Input indices of the items in each bin.
    pub bin_source_indices: Vec<Vec<usize>>,
    /// 每个放置物品在输入序列中的下标。 / Input index of each placed item.
    pub placement_source_indices: Vec<usize>,
}

/// 装箱后验证报告。 / Post-packing validation report.
#[derive(Debug, Clone, PartialEq)]
pub struct PackingValidation {
    /// 是否通过。 / Whether validation passed.
    pub valid: bool,
    /// 按固定检查顺序生成的错误。 / Errors in deterministic check order.
    pub errors: Vec<String>,
}

/// 单次完整应用调用的全部公开快照。 / All public snapshots from one application call.
#[derive(Debug, Clone, PartialEq)]
pub struct PackingExecution {
    /// 按身份覆盖后保留下来的上下文物品。 / Context items retained after identity replacement.
    pub registered_items: Vec<PackingItem>,
    /// 按尺寸容差合并后的物品。 / Items merged by dimensional tolerance.
    pub merged_items: Vec<PackingItem>,
    /// 完整装箱解。 / Complete packing solution.
    pub solution: PackingSolution,
    /// 详细放置。 / Detailed placements.
    pub placements: Vec<PackingPlacement>,
    /// 事后约束验证。 / Post-packing constraint validation.
    pub validation: PackingValidation,
}

/// 裸 float BPP1D 的启发式领域入口。 / Heuristic domain entry for bare-float BPP1D.
pub struct HeuristicPacking;

/// 对齐 Python 合并异常时的尺寸字段。 / Dimension that triggers a Python merge exception.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeDimension {
    /// 宽度。 / Width.
    Width,
    /// 高度。 / Height.
    Height,
}

impl HeuristicPacking {
    /// 找到第一次不能执行 Python 取整的输入。 / Find the first input whose Python rounding raises.
    pub fn exceptional_merge_rounding(
        items: &[PackingItem],
        tolerance: f64,
    ) -> Option<(usize, MergeDimension)> {
        for (index, item) in items.iter().enumerate() {
            for (value, dimension) in [
                (item.width, MergeDimension::Width),
                (item.height, MergeDimension::Height),
            ] {
                if tolerance == 0.0 || !(value / tolerance).is_finite() {
                    return Some((index, dimension));
                }
            }
        }
        None
    }

    /// 按身份覆盖并保留首次出现的位置。 / Replace by identity while retaining first-position order.
    pub fn register(
        context_items: impl IntoIterator<Item = PackingItem>,
        request_items: impl IntoIterator<Item = PackingItem>,
    ) -> Vec<PackingItem> {
        let context_items = context_items.into_iter().collect::<Vec<_>>();
        let request_items = request_items.into_iter().collect::<Vec<_>>();
        let context_keys = context_items
            .iter()
            .map(|item| item.item_key.clone())
            .collect::<Vec<_>>();
        let request_keys = request_items
            .iter()
            .map(|item| item.item_key.clone())
            .collect::<Vec<_>>();
        let indices = Self::register_indices(&context_keys, &request_keys);
        let items = context_items
            .into_iter()
            .chain(request_items)
            .collect::<Vec<_>>();
        indices
            .into_iter()
            .map(|(_, index)| items[index].clone())
            .collect()
    }

    /// 按注册键返回覆盖后的输入下标。 / Return source indices after keyed registration.
    pub fn register_indices(
        context_keys: &[String],
        request_keys: &[String],
    ) -> Vec<(String, usize)> {
        let mut registered: Vec<(String, usize)> = Vec::new();
        for (index, key) in context_keys.iter().chain(request_keys).enumerate() {
            match registered.iter_mut().find(|(existing, _)| existing == key) {
                Some((_, existing_index)) => *existing_index = index,
                None => registered.push((key.clone(), index)),
            }
        }
        registered
    }

    /// 按四舍五入后的宽高合并，保留首个身份与尺寸并累加重量。 /
    /// Merge by rounded width/height, retaining the first identity and dimensions while summing weight.
    pub fn merge_duplicates(items: &[PackingItem], tolerance: f64) -> Result<Vec<PackingItem>> {
        if items.is_empty() {
            return Ok(Vec::new());
        }
        if tolerance == 0.0 {
            return Err(invalid(
                "合并容差必须非零 / Merge tolerance must be nonzero",
            ));
        }

        let mut groups: Vec<((f64, f64), Vec<&PackingItem>)> = Vec::new();
        for item in items {
            let width = rounded_key(item.width, tolerance)?;
            let height = rounded_key(item.height, tolerance)?;
            let key = (width, height);
            match groups.iter_mut().find(|(existing, _)| *existing == key) {
                Some((_, group)) => group.push(item),
                None => groups.push((key, vec![item])),
            }
        }

        groups
            .into_iter()
            .map(|(_, group)| {
                let first = group[0];
                let total_weight = compensated_float_sum(group.iter().map(|item| item.weight));
                Ok(PackingItem {
                    item_key: first.item_key.clone(),
                    width: first.width,
                    height: first.height,
                    weight: total_weight,
                })
            })
            .collect()
    }

    /// 稳定地按宽度降序排列。 / Sort stably by descending width.
    pub fn sort_by_width_desc(items: &[PackingItem]) -> Vec<PackingItem> {
        Self::sorted_indices_by_width_desc(items)
            .into_iter()
            .map(|index| items[index].clone())
            .collect()
    }

    /// 返回稳定降序排序后的输入下标。 / Return input indices in stable descending width order.
    pub fn sorted_indices_by_width_desc(items: &[PackingItem]) -> Vec<usize> {
        Self::sorted_indices_by_width_desc_with_mode(items, PythonSortMode::Cpython313)
    }

    /// 按指定 CPython 排序策略返回输入下标。 / Return input indices using the specified CPython sort mode.
    pub fn sorted_indices_by_width_desc_with_mode(
        items: &[PackingItem],
        mode: PythonSortMode,
    ) -> Vec<usize> {
        let mut sorted = items
            .iter()
            .enumerate()
            .map(|(index, item)| IndexedWidth {
                index,
                width: item.width,
            })
            .collect::<Vec<_>>();
        // NaN 使 CPython `reverse=True` 的反转、排序、反转顺序可观察。
        // NaN makes CPython's reverse-sort-reverse sequence observable.
        sorted.reverse();
        python_list_sort_with_mode(&mut sorted, mode);
        sorted.reverse();
        sorted.into_iter().map(|value| value.index).collect()
    }

    /// 过滤在容差内可放入指定容量的物品。 / Filter items fitting the capacity within tolerance.
    pub fn filter_fit(items: &[PackingItem], capacity: f64, tolerance: f64) -> Vec<PackingItem> {
        Self::fit_indices(items, capacity, tolerance)
            .into_iter()
            .map(|index| items[index].clone())
            .collect()
    }

    /// 返回可装入指定容量的输入下标。 / Return input indices fitting the capacity.
    pub fn fit_indices(items: &[PackingItem], capacity: f64, tolerance: f64) -> Vec<usize> {
        items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.width <= capacity + tolerance)
            .map(|(index, _)| index)
            .collect()
    }

    /// 按 Python `min` 的首次相等和 NaN 比较语义选择最优解索引。 /
    /// Select the best solution index with Python `min` first-tie and NaN semantics.
    pub fn best_solution_index(objectives: &[f64]) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (index, objective_value) in objectives.iter().enumerate() {
            if best.is_none_or(|(_, current)| *objective_value < current) {
                best = Some((index, *objective_value));
            }
        }
        best.map(|(index, _)| index)
    }

    /// 按注册顺序筛选包含指定物品身份的约束索引。 /
    /// Filter indices of constraints containing an item identity in registration order.
    pub fn constraint_indices_by_item(
        constraints: &[(String, Vec<String>)],
        item_key: &str,
    ) -> Vec<usize> {
        constraints
            .iter()
            .enumerate()
            .filter(|(_, (_, item_keys))| item_keys.iter().any(|key| key == item_key))
            .map(|(index, _)| index)
            .collect()
    }

    /// 执行稳定降序首次适应，并保留放置位置。 /
    /// Run stable decreasing first-fit while retaining placement positions.
    pub fn pack(items: &[PackingItem], bin_capacity: f64) -> PackedItems {
        Self::pack_with_sort_mode(items, bin_capacity, PythonSortMode::Cpython313)
    }

    /// 使用指定 CPython 排序策略执行首次适应。 /
    /// Run first-fit using the specified CPython sort mode.
    pub fn pack_with_sort_mode(
        items: &[PackingItem],
        bin_capacity: f64,
        mode: PythonSortMode,
    ) -> PackedItems {
        if items.is_empty() {
            return PackedItems {
                solution: PackingSolution {
                    solution_key: "empty".into(),
                    bins: Vec::new(),
                    objective_value: 0.0,
                },
                placements: Vec::new(),
                bin_source_indices: Vec::new(),
                placement_source_indices: Vec::new(),
            };
        }

        let sorted = Self::sorted_indices_by_width_desc_with_mode(items, mode);
        let mut bins: Vec<PackingBin> = Vec::new();
        let mut placements = Vec::with_capacity(sorted.len());
        let mut bin_source_indices: Vec<Vec<usize>> = Vec::new();
        let mut placement_source_indices = Vec::with_capacity(sorted.len());
        for source_index in sorted {
            let item = &items[source_index];
            let mut placed = false;
            for (bin_index, bin) in bins.iter_mut().enumerate() {
                if item.width <= bin.remaining_capacity() + 1e-9 {
                    let position = bin.used_capacity();
                    bin.items.push(item.clone());
                    bin_source_indices[bin_index].push(source_index);
                    placements.push(PackingPlacement {
                        item: item.clone(),
                        bin_key: bin.bin_key.clone(),
                        position,
                    });
                    placed = true;
                    break;
                }
            }
            if !placed {
                let bin_key = format!("bin_{}", bins.len());
                bins.push(PackingBin {
                    bin_key: bin_key.clone(),
                    capacity: bin_capacity,
                    items: vec![item.clone()],
                });
                bin_source_indices.push(vec![source_index]);
                placements.push(PackingPlacement {
                    item: item.clone(),
                    bin_key,
                    position: 0.0,
                });
            }
            placement_source_indices.push(source_index);
        }

        let objective_value = bins.len() as f64;
        PackedItems {
            solution: PackingSolution {
                solution_key: "ffd_solution".into(),
                bins,
                objective_value,
            },
            placements,
            bin_source_indices,
            placement_source_indices,
        }
    }

    /// 按容量、重复放置和业务约束的固定顺序验证。 /
    /// Validate in fixed order: capacity, duplicate placement, then business constraints.
    pub fn validate(
        solution: &PackingSolution,
        constraints: &[PackingConstraint],
        tolerance: f64,
    ) -> PackingValidation {
        let mut errors = Self::capacity_errors(solution);
        errors.extend(Self::duplicate_errors(solution));

        for bin in &solution.bins {
            for constraint in constraints {
                if let Some(message) = Self::check_constraint(bin, constraint, tolerance) {
                    errors.push(format!("Bin '{}': {message}", bin.bin_key));
                }
            }
        }
        PackingValidation {
            valid: errors.is_empty(),
            errors,
        }
    }

    /// 按箱顺序检查容量。 / Check capacities in bin order.
    pub fn capacity_errors(solution: &PackingSolution) -> Vec<String> {
        let mut errors = Vec::new();
        for bin in &solution.bins {
            let used = bin.used_capacity();
            if used > bin.capacity + 1e-9 {
                errors.push(format!(
                    "Bin '{}' over capacity: {used:.2} > {:.2}",
                    bin.bin_key, bin.capacity
                ));
            }
        }
        errors
    }

    /// 按箱及物品顺序检查重复放置。 / Check duplicate placements in bin and item order.
    pub fn duplicate_errors(solution: &PackingSolution) -> Vec<String> {
        let mut seen = Vec::<String>::new();
        let mut errors = Vec::new();
        for bin in &solution.bins {
            for item in &bin.items {
                let uid = format!("{}:{}", bin.bin_key, item.item_key);
                if seen.iter().any(|existing| existing == &uid) {
                    errors.push(format!("Duplicate placement: {uid}"));
                }
                seen.push(uid);
            }
        }
        errors
    }

    /// 检查单条约束，满足时返回 None。 / Check one constraint, returning None when satisfied.
    pub fn check_constraint(
        bin: &PackingBin,
        constraint: &PackingConstraint,
        tolerance: f64,
    ) -> Option<String> {
        match constraint.constraint_type {
            PackingConstraintType::WeightLimit => {
                let total = compensated_float_sum(
                    bin.items
                        .iter()
                        .filter(|item| {
                            constraint
                                .item_keys
                                .iter()
                                .any(|item_key| item_key == &item.item_key)
                        })
                        .map(|item| item.weight),
                );
                (total > constraint.max_value + tolerance).then(|| {
                    format!(
                        "Weight {total:.2} exceeds limit {:.2}",
                        constraint.max_value
                    )
                })
            }
            PackingConstraintType::ItemExclusion => {
                let found = bin
                    .items
                    .iter()
                    .filter(|item| {
                        constraint
                            .item_keys
                            .iter()
                            .any(|item_key| item_key == &item.item_key)
                    })
                    .map(|item| item.item_key.as_str())
                    .collect::<Vec<_>>();
                (found.len() > 1).then(|| {
                    format!(
                        "Exclusion violated: {} in same bin",
                        python_sequence(&found)
                    )
                })
            }
            PackingConstraintType::ItemGrouping => {
                let present = bin
                    .items
                    .iter()
                    .filter(|item| {
                        constraint
                            .item_keys
                            .iter()
                            .any(|item_key| item_key == &item.item_key)
                    })
                    .map(|item| item.item_key.as_str())
                    .collect::<Vec<_>>();
                let present_set = present.iter().copied().collect::<BTreeSet<_>>();
                let expected_set = constraint
                    .item_keys
                    .iter()
                    .map(String::as_str)
                    .collect::<BTreeSet<_>>();
                if present_set.is_empty() || present_set == expected_set {
                    None
                } else {
                    let present = present_set.into_iter().collect::<Vec<_>>();
                    let expected = expected_set.into_iter().collect::<Vec<_>>();
                    Some(format!(
                        "Grouping violated: only {} in bin, expected all of {}",
                        python_set(&present),
                        python_set(&expected)
                    ))
                }
            }
        }
    }

    /// 执行注册、合并、装箱和验证的完整应用流程。 /
    /// Execute the complete application flow: register, merge, pack and validate.
    #[allow(clippy::too_many_arguments)]
    pub fn execute(
        context_items: impl IntoIterator<Item = PackingItem>,
        request_items: impl IntoIterator<Item = PackingItem>,
        bin_capacity: f64,
        merge_tolerance: f64,
        validation_tolerance: f64,
        constraints: &[PackingConstraint],
    ) -> Result<PackingExecution> {
        let registered_items = Self::register(context_items, request_items);
        Self::execute_registered(
            registered_items,
            bin_capacity,
            merge_tolerance,
            validation_tolerance,
            constraints,
        )
    }

    /// 保留注册键和原输入下标，执行完整应用流程。 /
    /// Run the application flow while retaining registration keys and source indices.
    pub fn execute_keyed(
        context_items: Vec<(String, PackingItem)>,
        request_items: Vec<PackingItem>,
        bin_capacity: f64,
        merge_tolerance: f64,
        validation_tolerance: f64,
        constraints: &[PackingConstraint],
    ) -> Result<(PackingExecution, Vec<(String, usize)>)> {
        let context_keys = context_items
            .iter()
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>();
        let request_keys = request_items
            .iter()
            .map(|item| item.item_key.clone())
            .collect::<Vec<_>>();
        let indices = Self::register_indices(&context_keys, &request_keys);
        let items = context_items
            .into_iter()
            .map(|(_, item)| item)
            .chain(request_items)
            .collect::<Vec<_>>();
        let registered_items = indices
            .iter()
            .map(|(_, index)| items[*index].clone())
            .collect();
        let execution = Self::execute_registered(
            registered_items,
            bin_capacity,
            merge_tolerance,
            validation_tolerance,
            constraints,
        )?;
        Ok((execution, indices))
    }

    fn execute_registered(
        registered_items: Vec<PackingItem>,
        bin_capacity: f64,
        merge_tolerance: f64,
        validation_tolerance: f64,
        constraints: &[PackingConstraint],
    ) -> Result<PackingExecution> {
        let merged_items = Self::merge_duplicates(&registered_items, merge_tolerance)?;
        let PackedItems {
            solution,
            placements,
            ..
        } = Self::pack(&merged_items, bin_capacity);
        let validation = Self::validate(&solution, constraints, validation_tolerance);
        Ok(PackingExecution {
            registered_items,
            merged_items,
            solution,
            placements,
            validation,
        })
    }
}

fn rounded_key(value: f64, tolerance: f64) -> Result<f64> {
    let scaled = value / tolerance;
    if !scaled.is_finite() {
        return Err(invalid(
            "宽高必须能按容差取整 / Width and height must round by the tolerance",
        ));
    }
    let key = scaled.round_ties_even() * tolerance;
    Ok(key)
}

fn compensated_float_sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut sum = CompensatedSum::new(0.0);
    for value in values {
        sum.add(value);
    }
    sum.finish()
}

fn python_max(left: f64, right: f64) -> f64 {
    if right > left { right } else { left }
}

fn python_sequence(values: &[&str]) -> String {
    let body = values
        .iter()
        .map(|value| escape_python(value))
        .collect::<Vec<_>>()
        .join(", ");
    match values.len() {
        1 => format!("('{body}',)"),
        _ => format!("({body})"),
    }
}

fn python_set(values: &[&str]) -> String {
    let body = values
        .iter()
        .map(|value| escape_python(value))
        .collect::<Vec<_>>()
        .join(", ");
    format!("frozenset({{{body}}})")
}

fn escape_python(value: &str) -> String {
    let quote = if value.contains('\'') && !value.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push(quote);
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character if character == quote => {
                escaped.push('\\');
                escaped.push(character);
            }
            character if character.is_ascii_control() => {
                escaped.push_str(&format!("\\x{:02x}", character as u32));
            }
            character => escaped.push(character),
        }
    }
    escaped.push(quote);
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, width: f64, height: f64, weight: f64) -> PackingItem {
        PackingItem {
            item_key: key.into(),
            width,
            height,
            weight,
        }
    }

    fn exclusion(keys: &[&str]) -> PackingConstraint {
        PackingConstraint {
            constraint_key: "exclude".into(),
            constraint_type: PackingConstraintType::ItemExclusion,
            item_keys: keys.iter().map(|key| (*key).into()).collect(),
            max_value: 0.0,
        }
    }

    #[test]
    fn derived_bin_metrics_preserve_python_summation_and_special_values() {
        let bin = PackingBin {
            bin_key: "bin_0".into(),
            capacity: 1e16,
            items: vec![item("large", 1e16, 2.0, 1e16), item("small", 1.0, 4.0, 1.0)],
        };
        assert_eq!(bin.used_capacity(), 1e16);
        assert_eq!(bin.remaining_capacity(), 0.0);
        assert!(bin.is_full());
        assert_eq!(bin.total_weight(), 1e16);
        assert_eq!(bin.item_count(), 2);
        assert_eq!(bin.items[0].area(), 2e16);

        let compensated = PackingBin {
            bin_key: "compensated".into(),
            capacity: 2.0,
            items: vec![
                item("large", 1e16, 1.0, 1e16),
                item("small", 1.0, 1.0, 1.0),
                item("negative", -1e16, 1.0, -1e16),
            ],
        };
        assert_eq!(compensated.used_capacity(), 1.0);
        assert_eq!(compensated.remaining_capacity(), 1.0);
        assert_eq!(compensated.total_weight(), 1.0);

        let nan_capacity = PackingBin {
            bin_key: "nan".into(),
            capacity: f64::NAN,
            items: Vec::new(),
        };
        assert_eq!(nan_capacity.remaining_capacity(), 0.0);
        assert!(nan_capacity.remaining_capacity().is_sign_positive());
        assert!(nan_capacity.is_full());
    }

    #[test]
    fn placement_and_solution_metrics_follow_python_contracts() {
        let placement = PackingPlacement {
            item: item("a", 5.0, 2.0, 0.0),
            bin_key: "bin_0".into(),
            position: 3.0,
        };
        assert_eq!(placement.end_position(), 8.0);

        let solution = PackingSolution {
            solution_key: "solution".into(),
            bins: vec![
                PackingBin {
                    bin_key: "bin_0".into(),
                    capacity: 10.0,
                    items: vec![item("a", 3.0, 1.0, 1.0), item("b", 2.0, 1.0, 2.0)],
                },
                PackingBin {
                    bin_key: "bin_1".into(),
                    capacity: 10.0,
                    items: vec![item("c", 4.0, 1.0, 0.5)],
                },
                PackingBin {
                    bin_key: "ignored".into(),
                    capacity: 0.0,
                    items: vec![item("d", 100.0, 1.0, 100.0)],
                },
            ],
            objective_value: 2.0,
        };
        assert_eq!(solution.bin_count(), 3);
        assert_eq!(solution.total_items(), 4);
        assert_eq!(solution.total_weight(), 103.5);
        assert_eq!(solution.average_fill_rate(), (0.5 + 0.4) / 2.0);

        let empty = PackingSolution {
            solution_key: "empty".into(),
            bins: Vec::new(),
            objective_value: 0.0,
        };
        assert_eq!(empty.total_items(), 0);
        assert_eq!(empty.total_weight(), 0.0);
        assert_eq!(empty.average_fill_rate(), 0.0);
    }

    #[test]
    fn best_solution_matches_python_min_tie_and_nan_order() {
        assert_eq!(
            HeuristicPacking::best_solution_index(&[0.0, -0.0, 1.0]),
            Some(0)
        );
        assert_eq!(
            HeuristicPacking::best_solution_index(&[f64::NAN, 0.0]),
            Some(0)
        );
        assert_eq!(
            HeuristicPacking::best_solution_index(&[1.0, f64::NAN, 0.0]),
            Some(2)
        );
        assert_eq!(HeuristicPacking::best_solution_index(&[]), None);
    }

    #[test]
    fn constraint_predicates_and_item_filter_preserve_registration_order() {
        let weight = PackingConstraint {
            constraint_key: "weight".into(),
            constraint_type: PackingConstraintType::WeightLimit,
            item_keys: vec!["a".into()],
            max_value: 1.0,
        };
        assert!(weight.is_weight_limit());
        assert!(!weight.is_item_exclusion());
        assert!(!weight.is_item_grouping());

        let constraints = vec![
            ("first".into(), vec!["a".into(), "b".into()]),
            ("second".into(), vec!["b".into()]),
            ("third".into(), vec!["c".into()]),
        ];
        assert_eq!(
            HeuristicPacking::constraint_indices_by_item(&constraints, "b"),
            [0, 1]
        );
        assert!(HeuristicPacking::constraint_indices_by_item(&constraints, "missing").is_empty());
    }

    #[test]
    fn register_replaces_values_without_moving_the_first_position() {
        let registered = HeuristicPacking::register(
            [item("a", 1.0, 1.0, 0.0), item("b", 2.0, 1.0, 0.0)],
            [item("a", 3.0, 1.0, 0.0), item("c", 4.0, 1.0, 0.0)],
        );
        assert_eq!(
            registered
                .iter()
                .map(|item| item.item_key.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(registered[0].width, 3.0);
    }

    #[test]
    fn keyed_registration_and_execution_retain_original_source_positions() {
        let (execution, indices) = HeuristicPacking::execute_keyed(
            vec![("outer".into(), item("same", 1.0, 1.0, 0.0))],
            vec![item("same", 3.0, 1.0, 0.0), item("same", 4.0, 1.0, 0.0)],
            10.0,
            1e-9,
            1e-9,
            &[],
        )
        .unwrap();

        assert_eq!(indices, [("outer".into(), 0), ("same".into(), 2)]);
        assert_eq!(execution.registered_items[0].width, 1.0);
        assert_eq!(execution.registered_items[1].width, 4.0);
    }

    #[test]
    fn merge_preserves_first_identity_and_sums_float_weight_in_input_order() {
        let merged = HeuristicPacking::merge_duplicates(
            &[
                item("a", 3.0, 1.0, 0.1),
                item("b", 3.0 + 1e-12, 1.0, 0.2),
                item("c", 5.0, 1.0, 0.3),
            ],
            1e-9,
        )
        .unwrap();
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].item_key, "a");
        assert_eq!(merged[0].width, 3.0);
        assert_eq!(merged[0].weight, 0.1 + 0.2);
        assert_eq!(merged[1].item_key, "c");
    }

    #[test]
    fn merge_uses_cpython_compensated_weight_summation() {
        let merged = HeuristicPacking::merge_duplicates(
            &[
                item("first", 1.0, 1.0, 1e16),
                item("middle", 1.0, 1.0, 1.0),
                item("last", 1.0, 1.0, -1e16),
            ],
            1e-9,
        )
        .unwrap();
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].weight, 1.0);
    }

    #[test]
    fn merge_keeps_python_boundary_semantics_for_zero_infinite_and_non_finite_tolerance() {
        let values = [item("a", 1.0, 1.0, 0.1), item("b", 1.0, 1.0, 0.2)];

        assert!(
            HeuristicPacking::merge_duplicates(&[], 0.0)
                .unwrap()
                .is_empty()
        );
        assert!(HeuristicPacking::merge_duplicates(&values, 0.0).is_err());
        assert!(HeuristicPacking::merge_duplicates(&values, f64::NAN).is_err());

        let merged = HeuristicPacking::merge_duplicates(&values, f64::INFINITY).unwrap();
        assert_eq!(merged, values);
    }

    #[test]
    fn exceptional_merge_rounding_tracks_first_item_and_dimension() {
        let values = [item("a", 1.0, 2.0, 0.0), item("b", 3.0, f64::NAN, 0.0)];
        assert_eq!(HeuristicPacking::exceptional_merge_rounding(&[], 0.0), None);
        assert_eq!(
            HeuristicPacking::exceptional_merge_rounding(&values, 0.0),
            Some((0, MergeDimension::Width))
        );
        assert_eq!(
            HeuristicPacking::exceptional_merge_rounding(&values, 1.0),
            Some((1, MergeDimension::Height))
        );
        assert_eq!(
            HeuristicPacking::exceptional_merge_rounding(&values[..1], f64::INFINITY),
            None
        );
    }

    #[test]
    fn decreasing_first_fit_preserves_stable_ties_and_positions() {
        let packed = HeuristicPacking::pack(
            &[
                item("first", 5.0, 1.0, 0.0),
                item("second", 5.0, 1.0, 0.0),
                item("small", 1.0, 1.0, 0.0),
            ],
            10.0,
        );
        assert_eq!(
            packed.solution.bins[0]
                .items
                .iter()
                .map(|item| item.item_key.as_str())
                .collect::<Vec<_>>(),
            ["first", "second"]
        );
        assert_eq!(
            packed
                .placements
                .iter()
                .map(|placement| (placement.item.item_key.as_str(), placement.position))
                .collect::<Vec<_>>(),
            [("first", 0.0), ("second", 5.0), ("small", 0.0)]
        );
        assert_eq!(packed.bin_source_indices, [vec![0, 1], vec![2]]);
        assert_eq!(packed.placement_source_indices, [0, 1, 2]);
    }

    #[test]
    fn width_sort_preserves_cpython_reverse_nan_order() {
        let cases = [
            (
                vec![
                    item("nan", f64::NAN, 1.0, 0.0),
                    item("one", 1.0, 1.0, 0.0),
                    item("two", 2.0, 1.0, 0.0),
                ],
                vec!["two", "nan", "one"],
            ),
            (
                vec![
                    item("two", 2.0, 1.0, 0.0),
                    item("nan", f64::NAN, 1.0, 0.0),
                    item("one", 1.0, 1.0, 0.0),
                ],
                vec!["two", "nan", "one"],
            ),
            (
                vec![
                    item("one", 1.0, 1.0, 0.0),
                    item("two", 2.0, 1.0, 0.0),
                    item("nan", f64::NAN, 1.0, 0.0),
                ],
                vec!["two", "nan", "one"],
            ),
            (
                vec![
                    item("inf", f64::INFINITY, 1.0, 0.0),
                    item("nan", f64::NAN, 1.0, 0.0),
                    item("negative_inf", f64::NEG_INFINITY, 1.0, 0.0),
                    item("zero", 0.0, 1.0, 0.0),
                ],
                vec!["zero", "inf", "nan", "negative_inf"],
            ),
        ];

        for (items, expected) in cases {
            let actual = HeuristicPacking::sort_by_width_desc(&items)
                .into_iter()
                .map(|value| value.item_key)
                .collect::<Vec<_>>();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn width_sort_matches_cpython_powersort_for_long_nan_sequences() {
        let items = (0..64)
            .map(|index| {
                item(
                    &format!("{index:02}"),
                    if index % 7 == 3 {
                        f64::NAN
                    } else {
                        ((index * 13) % 11) as f64
                    },
                    1.0,
                    0.0,
                )
            })
            .collect::<Vec<_>>();

        let indexes = HeuristicPacking::sort_by_width_desc(&items)
            .into_iter()
            .map(|value| value.item_key.parse::<usize>().unwrap())
            .collect::<Vec<_>>();

        assert_eq!(
            indexes,
            [
                3, 5, 10, 16, 17, 24, 27, 21, 32, 4, 15, 26, 9, 20, 14, 25, 8, 19, 30, 2, 13, 7,
                18, 1, 12, 23, 6, 0, 11, 22, 31, 29, 28, 38, 45, 49, 43, 37, 48, 42, 52, 54, 53,
                36, 58, 59, 60, 47, 41, 63, 35, 46, 57, 40, 51, 62, 34, 56, 39, 50, 61, 33, 44, 55,
            ]
        );
    }

    #[test]
    fn oversized_item_remains_in_a_new_bin_and_validation_reports_capacity() {
        let packed = HeuristicPacking::pack(&[item("large", 11.0, 1.0, 0.0)], 10.0);
        assert_eq!(packed.solution.bins.len(), 1);
        let validation = HeuristicPacking::validate(&packed.solution, &[], 1e-9);
        assert!(!validation.valid);
        assert_eq!(
            validation.errors[0],
            "Bin 'bin_0' over capacity: 11.00 > 10.00"
        );
    }

    #[test]
    fn validation_checks_constraints_after_packing() {
        let packed =
            HeuristicPacking::pack(&[item("a", 3.0, 1.0, 0.0), item("b", 2.0, 1.0, 0.0)], 10.0);
        let validation =
            HeuristicPacking::validate(&packed.solution, &[exclusion(&["a", "b"])], 1e-9);
        assert!(!validation.valid);
        assert_eq!(
            validation.errors,
            ["Bin 'bin_0': Exclusion violated: ('a', 'b') in same bin"]
        );
    }

    #[test]
    fn weight_limit_uses_cpython_compensated_summation() {
        let bin = PackingBin {
            bin_key: "bin_0".into(),
            capacity: 10.0,
            items: vec![
                item("large", 1.0, 1.0, 1e16),
                item("middle", 1.0, 1.0, 1.0),
                item("negative", 1.0, 1.0, -1e16),
            ],
        };
        let constraint = PackingConstraint {
            constraint_key: "weight".into(),
            constraint_type: PackingConstraintType::WeightLimit,
            item_keys: vec!["large".into(), "middle".into(), "negative".into()],
            max_value: 0.5,
        };
        assert_eq!(
            HeuristicPacking::check_constraint(&bin, &constraint, 1e-9),
            Some("Weight 1.00 exceeds limit 0.50".into())
        );
    }

    #[test]
    fn grouping_uses_unique_identities_like_the_python_set_contract() {
        let bin = PackingBin {
            bin_key: "bin_0".into(),
            capacity: 10.0,
            items: vec![
                item("a", 3.0, 1.0, 0.0),
                item("b", 2.0, 1.0, 0.0),
                item("a", 1.0, 1.0, 0.0),
            ],
        };
        let grouped = PackingConstraint {
            constraint_key: "group".into(),
            constraint_type: PackingConstraintType::ItemGrouping,
            item_keys: vec!["a".into(), "b".into(), "a".into()],
            max_value: 0.0,
        };
        assert_eq!(
            HeuristicPacking::check_constraint(&bin, &grouped, 1e-9),
            None
        );

        let partial = PackingConstraint {
            constraint_key: "group".into(),
            constraint_type: PackingConstraintType::ItemGrouping,
            item_keys: vec!["a".into(), "b".into(), "c".into()],
            max_value: 0.0,
        };
        assert_eq!(
            HeuristicPacking::check_constraint(&bin, &partial, 1e-9).unwrap(),
            "Grouping violated: only frozenset({'a', 'b'}) in bin, expected all of frozenset({'a', 'b', 'c'})"
        );
    }

    #[test]
    fn exclusion_message_uses_python_string_quoting() {
        let bin = PackingBin {
            bin_key: "bin_0".into(),
            capacity: 10.0,
            items: vec![
                item("a'b", 1.0, 1.0, 0.0),
                item("c\"d", 1.0, 1.0, 0.0),
                item("line\nbreak", 1.0, 1.0, 0.0),
            ],
        };
        assert_eq!(
            HeuristicPacking::check_constraint(
                &bin,
                &exclusion(&["a'b", "c\"d", "line\nbreak"]),
                1e-9,
            )
            .unwrap(),
            "Exclusion violated: (\"a'b\", 'c\"d', 'line\\nbreak') in same bin"
        );
    }

    #[test]
    fn complete_execution_retains_context_snapshot_and_merged_solution() {
        let execution = HeuristicPacking::execute(
            [item("old", 1.0, 1.0, 0.0)],
            [item("old", 6.0, 1.0, 0.0), item("other", 5.0, 1.0, 0.0)],
            10.0,
            1e-9,
            1e-9,
            &[],
        )
        .unwrap();
        assert_eq!(execution.registered_items.len(), 2);
        assert_eq!(execution.registered_items[0].item_key, "old");
        assert_eq!(execution.registered_items[0].width, 6.0);
        assert_eq!(execution.solution.bins.len(), 2);
        assert!(execution.validation.valid);
    }
}
