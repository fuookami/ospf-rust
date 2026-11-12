//! 一维启发式装箱的应用语义。 / Application semantics for one-dimensional heuristic packing.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use ospf_rust_core::error::{CoreError, ModelError, Result};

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
    /// 按 Python 原有顺序执行浮点累加。 / Accumulate floats in the original Python order.
    pub fn used_capacity(&self) -> f64 {
        self.items
            .iter()
            .fold(0.0, |total, item| total + item.width)
    }

    /// 保留原有“先截断到零再比较”的剩余容量语义。 /
    /// Preserve the original remaining-capacity semantics, clamped before comparison.
    pub fn remaining_capacity(&self) -> f64 {
        (self.capacity - self.used_capacity()).max(0.0)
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

/// 首次适应装箱及其详细放置。 / First-fit packing with detailed placements.
#[derive(Debug, Clone, PartialEq)]
pub struct PackedItems {
    /// 完整解。 / Complete solution.
    pub solution: PackingSolution,
    /// 按物品处理顺序记录的位置。 / Positions in item-processing order.
    pub placements: Vec<PackingPlacement>,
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

impl HeuristicPacking {
    /// 按身份覆盖并保留首次出现的位置。 / Replace by identity while retaining first-position order.
    pub fn register(
        context_items: impl IntoIterator<Item = PackingItem>,
        request_items: impl IntoIterator<Item = PackingItem>,
    ) -> Vec<PackingItem> {
        let mut registered: Vec<PackingItem> = Vec::new();
        for item in context_items.into_iter().chain(request_items) {
            match registered
                .iter_mut()
                .find(|existing| existing.item_key == item.item_key)
            {
                Some(existing) => *existing = item,
                None => registered.push(item),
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
                let total_weight = group.iter().fold(0.0, |total, item| total + item.weight);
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
        let mut sorted = items.to_vec();
        sorted.sort_by(|left, right| {
            right
                .width
                .partial_cmp(&left.width)
                .unwrap_or(Ordering::Equal)
        });
        sorted
    }

    /// 过滤在容差内可放入指定容量的物品。 / Filter items fitting the capacity within tolerance.
    pub fn filter_fit(items: &[PackingItem], capacity: f64, tolerance: f64) -> Vec<PackingItem> {
        items
            .iter()
            .filter(|item| item.width <= capacity + tolerance)
            .cloned()
            .collect()
    }

    /// 执行稳定降序首次适应，并保留放置位置。 /
    /// Run stable decreasing first-fit while retaining placement positions.
    pub fn pack(items: &[PackingItem], bin_capacity: f64) -> PackedItems {
        if items.is_empty() {
            return PackedItems {
                solution: PackingSolution {
                    solution_key: "empty".into(),
                    bins: Vec::new(),
                    objective_value: 0.0,
                },
                placements: Vec::new(),
            };
        }

        let sorted = Self::sort_by_width_desc(items);
        let mut bins: Vec<PackingBin> = Vec::new();
        let mut placements = Vec::with_capacity(sorted.len());
        for item in sorted {
            let mut placed = false;
            for bin in &mut bins {
                if item.width <= bin.remaining_capacity() + 1e-9 {
                    let position = bin.used_capacity();
                    bin.items.push(item.clone());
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
                placements.push(PackingPlacement {
                    item,
                    bin_key,
                    position: 0.0,
                });
            }
        }

        let objective_value = bins.len() as f64;
        PackedItems {
            solution: PackingSolution {
                solution_key: "ffd_solution".into(),
                bins,
                objective_value,
            },
            placements,
        }
    }

    /// 按容量、重复放置和业务约束的固定顺序验证。 /
    /// Validate in fixed order: capacity, duplicate placement, then business constraints.
    pub fn validate(
        solution: &PackingSolution,
        constraints: &[PackingConstraint],
        tolerance: f64,
    ) -> PackingValidation {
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

        let mut seen = Vec::<String>::new();
        for bin in &solution.bins {
            for item in &bin.items {
                let uid = format!("{}:{}", bin.bin_key, item.item_key);
                if seen.iter().any(|existing| existing == &uid) {
                    errors.push(format!("Duplicate placement: {uid}"));
                }
                seen.push(uid);
            }
        }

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

    /// 检查单条约束，满足时返回 None。 / Check one constraint, returning None when satisfied.
    pub fn check_constraint(
        bin: &PackingBin,
        constraint: &PackingConstraint,
        tolerance: f64,
    ) -> Option<String> {
        match constraint.constraint_type {
            PackingConstraintType::WeightLimit => {
                let total = bin
                    .items
                    .iter()
                    .filter(|item| {
                        constraint
                            .item_keys
                            .iter()
                            .any(|item_key| item_key == &item.item_key)
                    })
                    .fold(0.0, |total, item| total + item.weight);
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
        let merged_items = Self::merge_duplicates(&registered_items, merge_tolerance)?;
        let PackedItems {
            solution,
            placements,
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
    fn merge_keeps_python_boundary_semantics_for_zero_infinite_and_non_finite_tolerance() {
        let values = [item("a", 1.0, 1.0, 0.1), item("b", 1.0, 1.0, 0.2)];

        assert!(HeuristicPacking::merge_duplicates(&[], 0.0)
            .unwrap()
            .is_empty());
        assert!(HeuristicPacking::merge_duplicates(&values, 0.0).is_err());
        assert!(HeuristicPacking::merge_duplicates(&values, f64::NAN).is_err());

        let merged = HeuristicPacking::merge_duplicates(&values, f64::INFINITY).unwrap();
        assert_eq!(merged, values);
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
