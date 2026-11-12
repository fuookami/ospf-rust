//! Python 兼容的裸值切割方案生成 / Bare-value cutting-plan generation for Python compatibility
//!
//! 本模块承接现有 Python 生成器的公开业务语义。它只处理已归一化的裸 `f64`
//! 长度和整数数量；物理量、单位和模型装配仍由领域层负责。
//! This module preserves the public business semantics of the existing Python
//! generators. It handles normalized bare `f64` lengths and integer quantities;
//! the domain layer remains responsible for physical units and model assembly.

use std::collections::HashSet;

use crate::{Csp1dError, Csp1dResult};

/// 裸值产品输入 / Bare-value product input
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationProduct {
    /// 产品身份 / Product identity
    pub product_key: String,
    /// 产品长度 / Product length
    pub product_length: f64,
    /// 单个方案中的最大数量 / Maximum quantity in one plan
    pub max_quantity: i64,
}

/// 产品数量约束 / Product quantity constraint
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareProductConstraint {
    /// 产品身份 / Product identity
    pub product_key: String,
    /// 最小数量 / Minimum quantity
    pub min_quantity: i64,
    /// 最大数量 / Maximum quantity
    pub max_quantity: i64,
}

/// 裸值生成约束 / Bare-value generation constraints
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationConstraints {
    /// 最大刀数；非正值表示不限制 / Maximum knife count; non-positive means unlimited
    pub max_knife_count: i64,
    /// 长度比较精度 / Length comparison precision
    pub precision: f64,
    /// DFS 最大深度 / Maximum DFS depth
    pub max_depth: i64,
    /// 最大方案数 / Maximum plan count
    pub max_solutions: i64,
    /// 产品约束 / Product constraints
    pub product_constraints: Vec<BareProductConstraint>,
}

impl Default for BareGenerationConstraints {
    fn default() -> Self {
        Self {
            max_knife_count: 0,
            precision: 1e-8,
            max_depth: 100,
            max_solutions: 10_000,
            product_constraints: Vec::new(),
        }
    }
}

/// 单个切割方案中的有序产品数量 / Ordered product quantities in one cutting plan
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BareCuttingPlan {
    /// 按首次插入顺序保存的产品数量 / Product quantities in first-insertion order
    pub items: Vec<(String, i64)>,
}

impl BareCuttingPlan {
    /// 从全零数量组合创建非空方案 / Build a non-empty plan from a quantity combination
    fn from_quantities(products: &[BareGenerationProduct], quantities: &[i64]) -> Option<Self> {
        let mut items = Vec::new();
        for (product, quantity) in products.iter().zip(quantities) {
            if *quantity > 0 {
                set_plan_quantity(&mut items, &product.product_key, *quantity);
            }
        }
        (!items.is_empty()).then_some(Self { items })
    }

    /// Python 规范键对应的产品数量对 / Product-quantity pairs corresponding to the Python canonical key
    pub fn canonical_pattern(&self) -> Vec<(String, i64)> {
        let mut pattern = self.items.clone();
        pattern.sort_by(|left, right| left.0.cmp(&right.0));
        pattern
    }
}

/// Python 兼容生成策略 / Python-compatible generation strategy
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BareCuttingPlanStrategy {
    /// 深度优先搜索 / Depth-first search
    Dfs,
    /// 全组合穷举 / Exhaustive combination search
    FullSum,
    /// 单产品方案 / Same-product plans
    NSame,
    /// 多产品组合 / Multi-product combinations
    NSum,
}

/// 裸值切割方案生成器 / Bare-value cutting-plan generator
pub struct BareCuttingPlanGenerator;

impl BareCuttingPlanGenerator {
    /// 按指定策略生成方案 / Generate plans with the selected strategy
    pub fn generate(
        material_length: f64,
        products: &[BareGenerationProduct],
        strategy: BareCuttingPlanStrategy,
        constraints: &BareGenerationConstraints,
        existing_plans: &[BareCuttingPlan],
    ) -> Csp1dResult<Vec<BareCuttingPlan>> {
        match strategy {
            BareCuttingPlanStrategy::Dfs => {
                generate_dfs(material_length, products, constraints, existing_plans)
            }
            BareCuttingPlanStrategy::FullSum => {
                generate_full_sum(material_length, products, constraints, existing_plans)
            }
            BareCuttingPlanStrategy::NSame => {
                generate_n_same(material_length, products, constraints, existing_plans)
            }
            BareCuttingPlanStrategy::NSum => {
                generate_n_sum(material_length, products, constraints, existing_plans)
            }
        }
    }

    /// 把方案规范化为产品键排序后的数量对 / Canonicalize a plan into key-sorted product-quantity pairs
    pub fn canonical_pattern(items: &[(String, i64)]) -> Vec<(String, i64)> {
        let mut pattern = normalize_items(items);
        pattern.sort_by(|left, right| left.0.cmp(&right.0));
        pattern
    }

    /// 按首次出现顺序收集并去重方案 / Collect and deduplicate plans in first-seen order
    pub fn collect(
        existing_plans: &[BareCuttingPlan],
        candidates: &[BareCuttingPlan],
    ) -> Vec<BareCuttingPlan> {
        let mut collector = PlanCollector::new(existing_plans, i64::MAX);
        for candidate in candidates {
            collector.try_collect(candidate.clone());
        }
        collector.finish()
    }
}

struct PlanCollector {
    plans: Vec<BareCuttingPlan>,
    seen: HashSet<Vec<(String, i64)>>,
    max_solutions: i64,
}

impl PlanCollector {
    fn new(existing_plans: &[BareCuttingPlan], max_solutions: i64) -> Self {
        let plans = existing_plans.to_vec();
        let seen = plans
            .iter()
            .map(BareCuttingPlan::canonical_pattern)
            .collect();
        Self {
            plans,
            seen,
            max_solutions,
        }
    }

    fn limit_reached(&self) -> bool {
        self.plans.len() as i64 >= self.max_solutions
    }

    fn try_collect(&mut self, plan: BareCuttingPlan) {
        let key = plan.canonical_pattern();
        if self.seen.insert(key) {
            self.plans.push(plan);
        }
    }

    fn finish(self) -> Vec<BareCuttingPlan> {
        self.plans
    }
}

fn generate_n_same(
    material_length: f64,
    products: &[BareGenerationProduct],
    constraints: &BareGenerationConstraints,
    existing_plans: &[BareCuttingPlan],
) -> Csp1dResult<Vec<BareCuttingPlan>> {
    if products.is_empty() {
        return Ok(Vec::new());
    }
    let mut collector = PlanCollector::new(existing_plans, constraints.max_solutions);
    for product in products {
        if product.product_length <= 0.0 {
            continue;
        }
        let max_by_length = step_index(material_length / product.product_length)?;
        let mut effective_max = product.max_quantity.min(max_by_length);
        let (mut min_quantity, constrained_max) = constraints
            .product_constraints
            .iter()
            .find(|constraint| constraint.product_key == product.product_key)
            .map_or((1, effective_max), |constraint| {
                (constraint.min_quantity.max(1), constraint.max_quantity)
            });
        effective_max = effective_max.min(constrained_max);
        min_quantity = min_quantity.max(1);

        let mut quantity = min_quantity;
        while quantity <= effective_max {
            if collector.limit_reached() {
                return Ok(collector.finish());
            }
            collector.try_collect(BareCuttingPlan {
                items: vec![(product.product_key.clone(), quantity)],
            });
            let Some(next) = quantity.checked_add(1) else {
                break;
            };
            quantity = next;
        }
    }
    Ok(collector.finish())
}

fn generate_full_sum(
    material_length: f64,
    products: &[BareGenerationProduct],
    constraints: &BareGenerationConstraints,
    existing_plans: &[BareCuttingPlan],
) -> Csp1dResult<Vec<BareCuttingPlan>> {
    if products.is_empty() {
        return Ok(Vec::new());
    }
    let mut ranges = Vec::with_capacity(products.len());
    for product in products {
        let constraint = constraint_for(constraints, &product.product_key);
        let min_quantity = constraint.map_or(0, |constraint| constraint.min_quantity);
        let mut effective_max = product
            .max_quantity
            .min(constraint.map_or(product.max_quantity, |constraint| constraint.max_quantity));
        if product.product_length > 0.0 {
            effective_max =
                effective_max.min(step_index(material_length / product.product_length)?);
        }
        ranges.push((min_quantity, effective_max));
    }

    let mut collector = PlanCollector::new(existing_plans, constraints.max_solutions);
    let mut quantities = vec![0; products.len()];
    enumerate_full_sum(
        material_length,
        products,
        &ranges,
        0,
        &mut quantities,
        &mut collector,
    );
    Ok(collector.finish())
}

fn enumerate_full_sum(
    material_length: f64,
    products: &[BareGenerationProduct],
    ranges: &[(i64, i64)],
    index: usize,
    quantities: &mut [i64],
    collector: &mut PlanCollector,
) {
    if collector.limit_reached() {
        return;
    }
    if index == ranges.len() {
        let total_length = products
            .iter()
            .zip(quantities.iter())
            .fold(0.0, |total, (product, quantity)| {
                total + product.product_length * *quantity as f64
            });
        if total_length <= material_length {
            if let Some(plan) = BareCuttingPlan::from_quantities(products, quantities) {
                collector.try_collect(plan);
            }
        }
        return;
    }
    let (minimum, maximum) = ranges[index];
    let mut quantity = minimum;
    while quantity <= maximum {
        if collector.limit_reached() {
            return;
        }
        quantities[index] = quantity;
        enumerate_full_sum(
            material_length,
            products,
            ranges,
            index + 1,
            quantities,
            collector,
        );
        let Some(next) = quantity.checked_add(1) else {
            break;
        };
        quantity = next;
    }
}

fn generate_n_sum(
    material_length: f64,
    products: &[BareGenerationProduct],
    constraints: &BareGenerationConstraints,
    existing_plans: &[BareCuttingPlan],
) -> Csp1dResult<Vec<BareCuttingPlan>> {
    if products.len() < 2 {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for product in products {
        if product.product_length <= 0.0 {
            continue;
        }
        let constraint = constraint_for(constraints, &product.product_key);
        let max_by_length = step_index(material_length / product.product_length)?;
        let effective_max = product
            .max_quantity
            .min(max_by_length)
            .min(constraint.map_or(product.max_quantity, |constraint| constraint.max_quantity));
        let min_quantity = constraint.map_or(0, |constraint| constraint.min_quantity);
        entries.push((product, min_quantity, effective_max));
    }

    let mut collector = PlanCollector::new(existing_plans, constraints.max_solutions);
    let mut plan = Vec::new();
    search_n_sum(
        material_length,
        &entries,
        0,
        material_length,
        0,
        constraints.precision,
        &mut plan,
        &mut collector,
    );
    Ok(collector.finish())
}

fn search_n_sum(
    material_length: f64,
    entries: &[(&BareGenerationProduct, i64, i64)],
    index: usize,
    remaining_length: f64,
    used_products: usize,
    precision: f64,
    plan: &mut Vec<(String, i64)>,
    collector: &mut PlanCollector,
) {
    if collector.limit_reached() {
        return;
    }
    if index >= entries.len() {
        if used_products >= 2 {
            collector.try_collect(BareCuttingPlan {
                items: plan.clone(),
            });
        }
        return;
    }
    let (product, minimum, maximum) = entries[index];
    let mut quantity = minimum;
    while quantity <= maximum {
        let needed = product.product_length * quantity as f64;
        if quantity > 0 && !(remaining_length >= needed - precision) {
            break;
        }
        if collector.limit_reached() {
            return;
        }
        if quantity > 0 {
            set_plan_quantity(plan, &product.product_key, quantity);
            search_n_sum(
                material_length,
                entries,
                index + 1,
                remaining_length - needed,
                used_products + 1,
                precision,
                plan,
                collector,
            );
            remove_plan_quantity(plan, &product.product_key);
        } else {
            search_n_sum(
                material_length,
                entries,
                index + 1,
                remaining_length,
                used_products,
                precision,
                plan,
                collector,
            );
        }
        let Some(next) = quantity.checked_add(1) else {
            break;
        };
        quantity = next;
    }
}

fn generate_dfs(
    material_length: f64,
    products: &[BareGenerationProduct],
    constraints: &BareGenerationConstraints,
    existing_plans: &[BareCuttingPlan],
) -> Csp1dResult<Vec<BareCuttingPlan>> {
    let mut collector = PlanCollector::new(existing_plans, constraints.max_solutions);
    let mut plan = Vec::new();
    let mut current_cuts = 0i64;
    search_dfs(
        material_length,
        material_length,
        products,
        0,
        &mut plan,
        &mut current_cuts,
        0,
        constraints,
        &mut collector,
    )?;
    Ok(collector.finish())
}

#[allow(clippy::too_many_arguments)]
fn search_dfs(
    material_length: f64,
    remaining_length: f64,
    products: &[BareGenerationProduct],
    product_index: usize,
    plan: &mut Vec<(String, i64)>,
    current_cuts: &mut i64,
    depth: i64,
    constraints: &BareGenerationConstraints,
    collector: &mut PlanCollector,
) -> Csp1dResult<()> {
    if depth >= constraints.max_depth {
        collect_dfs_plan(plan, collector);
        return Ok(());
    }
    if collector.limit_reached() {
        return Ok(());
    }
    if product_index >= products.len() {
        collect_dfs_plan(plan, collector);
        return Ok(());
    }

    let product = &products[product_index];
    let constraint = constraint_for(constraints, &product.product_key);
    let minimum = constraint.map_or(0, |constraint| constraint.min_quantity);
    let maximum = product
        .max_quantity
        .min(constraint.map_or(product.max_quantity, |constraint| constraint.max_quantity));
    let mut quantity = minimum;
    while quantity <= maximum {
        let needed = product.product_length * quantity as f64;
        if quantity > 0 && !(remaining_length >= needed - constraints.precision) {
            break;
        }
        let next_cuts =
            current_cuts
                .checked_add(quantity)
                .ok_or_else(|| Csp1dError::InvalidInput {
                    message: "切割数量超出整数范围 / Cut quantity exceeds the integer range"
                        .to_string(),
                })?;
        if quantity > 0
            && constraints.max_knife_count > 0
            && next_cuts > constraints.max_knife_count
        {
            break;
        }

        if quantity > 0 {
            set_plan_quantity(plan, &product.product_key, quantity);
        } else {
            remove_plan_quantity(plan, &product.product_key);
        }
        let previous_cuts = *current_cuts;
        *current_cuts = next_cuts;
        search_dfs(
            material_length,
            remaining_length - needed,
            products,
            product_index + 1,
            plan,
            current_cuts,
            depth + 1,
            constraints,
            collector,
        )?;
        *current_cuts = previous_cuts;

        let Some(next) = quantity.checked_add(1) else {
            break;
        };
        quantity = next;
    }

    remove_plan_quantity(plan, &product.product_key);
    search_dfs(
        material_length,
        remaining_length,
        products,
        product_index + 1,
        plan,
        current_cuts,
        depth + 1,
        constraints,
        collector,
    )
}

fn collect_dfs_plan(plan: &[(String, i64)], collector: &mut PlanCollector) {
    if !plan.is_empty() {
        collector.try_collect(BareCuttingPlan {
            items: plan.to_vec(),
        });
    }
}

fn constraint_for<'a>(
    constraints: &'a BareGenerationConstraints,
    product_key: &str,
) -> Option<&'a BareProductConstraint> {
    constraints
        .product_constraints
        .iter()
        .find(|constraint| constraint.product_key == product_key)
}

fn normalize_items(items: &[(String, i64)]) -> Vec<(String, i64)> {
    let mut normalized = Vec::with_capacity(items.len());
    for (key, quantity) in items {
        set_plan_quantity(&mut normalized, key, *quantity);
    }
    normalized
}

fn set_plan_quantity(items: &mut Vec<(String, i64)>, key: &str, quantity: i64) {
    if let Some((_, current)) = items.iter_mut().find(|(current, _)| current == key) {
        *current = quantity;
    } else {
        items.push((key.to_string(), quantity));
    }
}

fn remove_plan_quantity(items: &mut Vec<(String, i64)>, key: &str) {
    if let Some(index) = items.iter().position(|(current, _)| current == key) {
        items.remove(index);
    }
}

/// Python `step_index` 的逐分支实现 / Branch-for-branch implementation of Python `step_index`
fn step_index(ratio: f64) -> Csp1dResult<i64> {
    if !ratio.is_finite() {
        return Err(Csp1dError::InvalidInput {
            message:
                "材料长度与产品长度的比值必须有限 / Material-to-product length ratio must be finite"
                    .to_string(),
        });
    }
    let nearest = ratio.round_ties_even();
    let selected = if (ratio - nearest).abs() <= 1e-9 * ratio.abs().max(1.0) {
        nearest
    } else {
        ratio.trunc()
    };
    if selected < i64::MIN as f64 || selected > i64::MAX as f64 {
        return Err(Csp1dError::InvalidInput {
            message: "步进数量超出整数范围 / Step quantity exceeds the integer range".to_string(),
        });
    }
    Ok(selected as i64)
}

/// 过滤包含不兼容协切关系的裸值方案 / Filter bare plans containing incompatible co-cut pairs
pub fn fill_costars(
    plans: &[BareCuttingPlan],
    costars: &[(String, String, bool)],
    rest_width: Option<f64>,
) -> Vec<BareCuttingPlan> {
    if rest_width.is_some_and(|width| width <= 0.0) || costars.is_empty() {
        return plans.to_vec();
    }
    plans
        .iter()
        .filter(|plan| {
            let product_keys = plan
                .items
                .iter()
                .map(|(key, _)| key.as_str())
                .collect::<HashSet<_>>();
            costars.iter().all(|(left, right, compatible)| {
                *compatible
                    || !product_keys.contains(left.as_str())
                    || !product_keys.contains(right.as_str())
            })
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(key: &str, length: f64, max_quantity: i64) -> BareGenerationProduct {
        BareGenerationProduct {
            product_key: key.to_string(),
            product_length: length,
            max_quantity,
        }
    }

    fn quantities(plans: &[BareCuttingPlan], key: &str) -> Vec<i64> {
        plans
            .iter()
            .filter_map(|plan| {
                plan.items
                    .iter()
                    .find(|(current, _)| current == key)
                    .map(|(_, quantity)| *quantity)
            })
            .collect()
    }

    #[test]
    fn n_same_preserves_input_order_and_quantity_bounds() {
        let products = vec![product("p1", 20.0, 7), product("p2", 30.0, 3)];
        let constraints = BareGenerationConstraints {
            product_constraints: vec![BareProductConstraint {
                product_key: "p1".to_string(),
                min_quantity: 2,
                max_quantity: 4,
            }],
            ..BareGenerationConstraints::default()
        };
        let plans = BareCuttingPlanGenerator::generate(
            100.0,
            &products,
            BareCuttingPlanStrategy::NSame,
            &constraints,
            &[],
        )
        .unwrap();
        assert_eq!(
            plans,
            vec![
                BareCuttingPlan {
                    items: vec![("p1".to_string(), 2)]
                },
                BareCuttingPlan {
                    items: vec![("p1".to_string(), 3)]
                },
                BareCuttingPlan {
                    items: vec![("p1".to_string(), 4)]
                },
                BareCuttingPlan {
                    items: vec![("p2".to_string(), 1)]
                },
                BareCuttingPlan {
                    items: vec![("p2".to_string(), 2)]
                },
                BareCuttingPlan {
                    items: vec![("p2".to_string(), 3)]
                },
            ]
        );
    }

    #[test]
    fn dfs_keeps_the_knife_limit_inclusive_and_honors_depth() {
        let products = vec![product("p1", 20.0, 5)];
        let constraints = BareGenerationConstraints {
            max_knife_count: 5,
            max_depth: 10,
            ..BareGenerationConstraints::default()
        };
        let plans = BareCuttingPlanGenerator::generate(
            100.0,
            &products,
            BareCuttingPlanStrategy::Dfs,
            &constraints,
            &[],
        )
        .unwrap();
        let mut quantities = quantities(&plans, "p1");
        quantities.sort_unstable();
        assert_eq!(quantities, vec![1, 2, 3, 4, 5]);

        let no_depth = BareGenerationConstraints {
            max_depth: 0,
            ..BareGenerationConstraints::default()
        };
        assert!(
            BareCuttingPlanGenerator::generate(
                100.0,
                &products,
                BareCuttingPlanStrategy::Dfs,
                &no_depth,
                &[],
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn n_sum_requires_two_distinct_entry_positions() {
        let products = vec![product("p1", 20.0, 3), product("p2", 30.0, 2)];
        let plans = BareCuttingPlanGenerator::generate(
            100.0,
            &products,
            BareCuttingPlanStrategy::NSum,
            &BareGenerationConstraints::default(),
            &[],
        )
        .unwrap();
        assert!(!plans.is_empty());
        assert!(plans.iter().all(|plan| plan.items.len() >= 2));
    }

    #[test]
    fn full_sum_deduplicates_canonical_patterns_in_first_seen_order() {
        let products = vec![
            product("b", 30.0, 1),
            product("a", 20.0, 1),
            product("b", 30.0, 1),
        ];
        let plans = BareCuttingPlanGenerator::generate(
            100.0,
            &products,
            BareCuttingPlanStrategy::FullSum,
            &BareGenerationConstraints::default(),
            &[],
        )
        .unwrap();
        let keys = plans
            .iter()
            .map(BareCuttingPlan::canonical_pattern)
            .collect::<HashSet<_>>();
        assert_eq!(keys.len(), plans.len());
        assert!(keys.contains(&vec![("a".to_string(), 1), ("b".to_string(), 1)]));
    }

    #[test]
    fn step_index_absorbs_near_integer_noise_and_truncates_fractions() {
        assert_eq!(step_index(0.3 / 0.1).unwrap(), 3);
        assert_eq!(step_index(60.0 + 1e-8).unwrap(), 60);
        assert_eq!(step_index(2.5).unwrap(), 2);
        assert_eq!(step_index(-2.5).unwrap(), -2);
        assert!(step_index(f64::NAN).is_err());
    }

    #[test]
    fn costar_filter_preserves_nonpositive_rest_width_and_input_order() {
        let plans = vec![
            BareCuttingPlan {
                items: vec![("A".to_string(), 2), ("C".to_string(), 1)],
            },
            BareCuttingPlan {
                items: vec![("A".to_string(), 2), ("B".to_string(), 3)],
            },
        ];
        let costars = vec![("A".to_string(), "B".to_string(), false)];
        assert_eq!(fill_costars(&plans, &costars, Some(0.0)), plans);
        assert_eq!(fill_costars(&plans, &costars, None), vec![plans[0].clone()]);
    }
}
