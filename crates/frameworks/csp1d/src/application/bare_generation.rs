//! Python 兼容的裸值切割方案生成 / Bare-value cutting-plan generation for Python compatibility
//!
//! 本模块承接现有 Python 生成器的公开业务语义。它只处理已归一化的裸 `f64`
//! 长度和整数数量；物理量、单位和模型装配仍由领域层负责。
//! This module preserves the public business semantics of the existing Python
//! generators. It handles normalized bare `f64` lengths and integer quantities;
//! the domain layer remains responsible for physical units and model assembly.

use std::collections::HashSet;

use num_bigint::BigInt;
use num_traits::{FromPrimitive, One, ToPrimitive, Zero};

use crate::{Csp1dError, Csp1dResult};

/// 裸值产品输入 / Bare-value product input
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationProduct {
    /// 产品身份 / Product identity
    pub product_key: String,
    /// 产品长度 / Product length
    pub product_length: f64,
    /// 单个方案中的最大数量 / Maximum quantity in one plan
    pub max_quantity: BigInt,
}

/// 产品数量约束 / Product quantity constraint
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareProductConstraint {
    /// 产品身份 / Product identity
    pub product_key: String,
    /// 最小数量 / Minimum quantity
    pub min_quantity: BigInt,
    /// 最大数量 / Maximum quantity
    pub max_quantity: BigInt,
}

impl BareProductConstraint {
    /// 判断约束是否主动生效 / Check whether the constraint is active
    pub fn is_active(&self) -> bool {
        self.min_quantity > BigInt::zero()
    }

    /// 返回数量上下界 / Return the quantity lower and upper bounds
    pub fn quantity_range(&self) -> (&BigInt, &BigInt) {
        (&self.min_quantity, &self.max_quantity)
    }

    /// 判断数量是否满足闭区间约束 / Check whether a quantity satisfies the closed range
    pub fn is_satisfied_by(&self, quantity: &BigInt) -> bool {
        &self.min_quantity <= quantity && quantity <= &self.max_quantity
    }
}

/// 裸值生成约束 / Bare-value generation constraints
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationConstraints {
    /// 最大刀数；非正值表示不限制 / Maximum knife count; non-positive means unlimited
    pub max_knife_count: BigInt,
    /// 长度比较精度 / Length comparison precision
    pub precision: f64,
    /// DFS 最大深度 / Maximum DFS depth
    pub max_depth: BigInt,
    /// 最大方案数 / Maximum plan count
    pub max_solutions: BigInt,
    /// 产品约束 / Product constraints
    pub product_constraints: Vec<BareProductConstraint>,
}

/// 裸值长度剪枝配置 / Bare-value length-pruning policy
#[derive(Debug, Clone, PartialEq)]
pub struct BareGenerationLengthPruning {
    /// 原材料总长度 / Total material length
    pub material_length: f64,
    /// 最小可接受余料长度 / Minimum acceptable waste length
    pub min_waste_length: f64,
    /// 长度比较精度 / Length comparison precision
    pub precision: f64,
}

impl BareGenerationLengthPruning {
    /// 判断剩余长度是否应剪枝 / Whether the remaining length should be pruned
    pub fn should_prune(&self, remaining_length: f64) -> bool {
        remaining_length < self.min_waste_length - self.precision
    }

    /// 判断剩余长度能否容纳产品 / Whether a product fits the remaining length
    pub fn can_fit_product(&self, remaining_length: f64, product_length: f64) -> bool {
        remaining_length >= product_length - self.precision
    }

    /// 计算切割后的剩余长度 / Calculate the remaining length after a cut
    pub fn remaining_after_cut(&self, remaining_length: f64, cut_length: f64) -> f64 {
        remaining_length - cut_length
    }

    /// 计算材料利用率 / Calculate material utilization
    pub fn utilization_ratio(&self, used_length: f64) -> f64 {
        if self.material_length <= self.precision {
            return 0.0;
        }
        used_length / self.material_length
    }
}

/// 裸值刀数剪枝配置 / Bare-value knife-count pruning policy
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareGenerationKnifePruning {
    /// 最大允许刀数；非正值表示不限制 / Maximum knife count; non-positive means unlimited
    pub max_knife_count: BigInt,
}

impl BareGenerationKnifePruning {
    /// 判断当前刀数是否应剪枝 / Whether the current knife count should be pruned
    pub fn should_prune(&self, current_knife_count: &BigInt) -> bool {
        self.max_knife_count > BigInt::zero() && current_knife_count > &self.max_knife_count
    }

    /// 计算剩余可用刀数 / Calculate the remaining available knives
    pub fn remaining_knives(&self, current_knife_count: &BigInt) -> BigInt {
        if self.max_knife_count <= BigInt::zero() {
            return BigInt::zero();
        }
        let remaining = &self.max_knife_count - current_knife_count;
        std::cmp::max(remaining, BigInt::zero())
    }

    /// 判断能否增加指定数量的切割 / Whether the requested cuts can be added
    pub fn can_add_cuts(&self, current_knife_count: &BigInt, additional_cuts: &BigInt) -> bool {
        self.max_knife_count <= BigInt::zero()
            || current_knife_count + additional_cuts <= self.max_knife_count
    }
}

impl Default for BareGenerationConstraints {
    fn default() -> Self {
        Self {
            max_knife_count: BigInt::zero(),
            precision: 1e-8,
            max_depth: BigInt::from(100),
            max_solutions: BigInt::from(10_000),
            product_constraints: Vec::new(),
        }
    }
}

/// 单个切割方案中的有序产品数量 / Ordered product quantities in one cutting plan
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BareCuttingPlan {
    /// 按首次插入顺序保存的产品数量 / Product quantities in first-insertion order
    pub items: Vec<(String, BigInt)>,
}

/// 收集结果及本次新增数量 / Collection result and the number added by this call
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BareCuttingPlanCollection {
    /// 按首次出现顺序保存的去重方案 / Deduplicated plans in first-seen order
    pub plans: Vec<BareCuttingPlan>,
    /// 本次调用新增的方案数 / Number of plans added by this call
    pub added_count: usize,
}

impl BareCuttingPlan {
    /// 从全零数量组合创建非空方案 / Build a non-empty plan from a quantity combination
    fn from_quantities(products: &[BareGenerationProduct], quantities: &[BigInt]) -> Option<Self> {
        let mut items = Vec::new();
        for (product, quantity) in products.iter().zip(quantities) {
            if quantity > &BigInt::zero() {
                set_plan_quantity(&mut items, &product.product_key, quantity.clone());
            }
        }
        (!items.is_empty()).then_some(Self { items })
    }

    /// 合并重复键以构建方案去重键 / Merge duplicate keys to build a plan-deduplication key
    pub fn canonical_pattern(&self) -> Vec<(String, BigInt)> {
        normalize_items(&self.items)
    }

    /// 为保留调用方对象身份返回 CPython 稳定排序后的输入下标 / Return CPython-stably sorted input indices so the caller can retain object identity
    pub fn canonical_indices(items: &[(String, BigInt)]) -> Vec<usize> {
        let mut indices = (0..items.len()).collect::<Vec<_>>();
        indices.sort_by(|&left, &right| items[left].0.cmp(&items[right].0));
        indices
    }

    /// 返回首个指定产品的数量 / Return the first quantity for a product
    pub fn quantity_of(&self, product_key: &str) -> Option<&BigInt> {
        self.items
            .iter()
            .find(|(key, _)| key == product_key)
            .map(|(_, quantity)| quantity)
    }

    /// 判断方案是否包含指定产品 / Whether the plan contains a product
    pub fn contains_product(&self, product_key: &str) -> bool {
        self.quantity_of(product_key).is_some()
    }

    /// 按存储顺序汇总全部数量 / Sum all quantities in storage order
    pub fn total_quantity(&self) -> BigInt {
        total_quantity(&self.items)
    }
}

/// 按存储顺序汇总产品数量 / Sum product quantities in storage order
fn total_quantity(items: &[(String, BigInt)]) -> BigInt {
    items
        .iter()
        .fold(BigInt::zero(), |total, (_, quantity)| total + quantity)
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

    /// 保留重复对并返回产品键排序后的输入下标 / Retain duplicate pairs and return input indices sorted by product key
    pub fn canonical_pattern(items: &[(String, BigInt)]) -> Vec<(String, BigInt)> {
        let indices = BareCuttingPlan::canonical_indices(items);
        indices
            .into_iter()
            .map(|index| items[index].clone())
            .collect()
    }

    /// 按首次出现顺序收集并去重方案 / Collect and deduplicate plans in first-seen order
    pub fn collect(
        existing_plans: &[BareCuttingPlan],
        candidates: &[BareCuttingPlan],
    ) -> Vec<BareCuttingPlan> {
        Self::collect_with_count(existing_plans, candidates).plans
    }

    /// 收集方案并返回本次新增数量 / Collect plans and return the number added by this call
    pub fn collect_with_count(
        existing_plans: &[BareCuttingPlan],
        candidates: &[BareCuttingPlan],
    ) -> BareCuttingPlanCollection {
        let mut collector = PlanCollector::new(existing_plans, None, true);
        let previous_count = collector.plans.len();
        for candidate in candidates {
            collector.try_collect(candidate.clone());
        }
        let plans = collector.finish();
        BareCuttingPlanCollection {
            added_count: plans.len() - previous_count,
            plans,
        }
    }

    /// 判断调用方提供的长度是否为零 / Test whether the caller-provided length is zero
    pub fn length_is_zero(length: usize) -> bool {
        length == 0
    }
}

struct PlanCollector {
    plans: Vec<BareCuttingPlan>,
    seen: HashSet<Vec<(String, BigInt)>>,
    max_solutions: Option<BigInt>,
}

impl PlanCollector {
    fn new(
        existing_plans: &[BareCuttingPlan],
        max_solutions: Option<BigInt>,
        merge_duplicate_keys: bool,
    ) -> Self {
        let plans = if merge_duplicate_keys {
            existing_plans.to_vec()
        } else {
            deduplicate_plans(existing_plans)
        };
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
        self.max_solutions.as_ref().is_some_and(|maximum| {
            BigInt::from(self.plans.len()).cmp(maximum) != std::cmp::Ordering::Less
        })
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

fn deduplicate_plans(plans: &[BareCuttingPlan]) -> Vec<BareCuttingPlan> {
    let mut seen = HashSet::new();
    plans
        .iter()
        .filter(|plan| seen.insert(plan.canonical_pattern()))
        .cloned()
        .collect()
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
    let mut collector = PlanCollector::new(
        existing_plans,
        Some(constraints.max_solutions.clone()),
        true,
    );
    for product in products {
        if product.product_length <= 0.0 {
            continue;
        }
        let max_by_length = step_index(material_length / product.product_length)?;
        let mut effective_max = std::cmp::min(product.max_quantity.clone(), max_by_length);
        let (mut min_quantity, constrained_max) = constraints
            .product_constraints
            .iter()
            .find(|constraint| constraint.product_key == product.product_key)
            .map_or((BigInt::one(), effective_max.clone()), |constraint| {
                (
                    std::cmp::max(constraint.min_quantity.clone(), BigInt::one()),
                    constraint.max_quantity.clone(),
                )
            });
        effective_max = std::cmp::min(effective_max, constrained_max);
        min_quantity = std::cmp::max(min_quantity, BigInt::one());

        let mut quantity = min_quantity;
        while quantity <= effective_max {
            if collector.limit_reached() {
                return Ok(collector.finish());
            }
            collector.try_collect(BareCuttingPlan {
                items: vec![(product.product_key.clone(), quantity.clone())],
            });
            quantity += BigInt::one();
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
        let min_quantity =
            constraint.map_or_else(BigInt::zero, |constraint| constraint.min_quantity.clone());
        let mut effective_max = std::cmp::min(
            product.max_quantity.clone(),
            constraint.map_or_else(
                || product.max_quantity.clone(),
                |constraint| constraint.max_quantity.clone(),
            ),
        );
        if product.product_length > 0.0 {
            effective_max = std::cmp::min(
                effective_max,
                step_index(material_length / product.product_length)?,
            );
        }
        ranges.push((min_quantity, effective_max));
    }

    let mut collector = PlanCollector::new(
        existing_plans,
        Some(constraints.max_solutions.clone()),
        true,
    );
    let mut quantities = vec![BigInt::zero(); products.len()];
    enumerate_full_sum(
        material_length,
        products,
        &ranges,
        0,
        &mut quantities,
        &mut collector,
    )?;
    Ok(collector.finish())
}

fn enumerate_full_sum(
    material_length: f64,
    products: &[BareGenerationProduct],
    ranges: &[(BigInt, BigInt)],
    index: usize,
    quantities: &mut [BigInt],
    collector: &mut PlanCollector,
) -> Csp1dResult<()> {
    if collector.limit_reached() {
        return Ok(());
    }
    if index == ranges.len() {
        let mut total_length = 0.0;
        for (product, quantity) in products.iter().zip(quantities.iter()) {
            total_length += product.product_length * quantity_to_f64(quantity)?;
        }
        if total_length <= material_length
            && let Some(plan) = BareCuttingPlan::from_quantities(products, quantities)
        {
            collector.try_collect(plan);
        }
        return Ok(());
    }
    let (minimum, maximum) = &ranges[index];
    let mut quantity = minimum.clone();
    while quantity.cmp(maximum) != std::cmp::Ordering::Greater {
        if collector.limit_reached() {
            return Ok(());
        }
        quantities[index] = quantity.clone();
        enumerate_full_sum(
            material_length,
            products,
            ranges,
            index + 1,
            quantities,
            collector,
        )?;
        quantity += BigInt::one();
    }
    Ok(())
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
        let effective_max = std::cmp::min(
            std::cmp::min(product.max_quantity.clone(), max_by_length),
            constraint.map_or_else(
                || product.max_quantity.clone(),
                |constraint| constraint.max_quantity.clone(),
            ),
        );
        let min_quantity =
            constraint.map_or_else(BigInt::zero, |constraint| constraint.min_quantity.clone());
        entries.push((product, min_quantity, effective_max));
    }

    let mut collector = PlanCollector::new(
        existing_plans,
        Some(constraints.max_solutions.clone()),
        true,
    );
    let mut plan = Vec::new();
    search_n_sum(
        &entries,
        0,
        material_length,
        0,
        constraints.precision,
        &mut plan,
        &mut collector,
    )?;
    Ok(collector.finish())
}

fn search_n_sum(
    entries: &[(&BareGenerationProduct, BigInt, BigInt)],
    index: usize,
    remaining_length: f64,
    used_products: usize,
    precision: f64,
    plan: &mut Vec<(String, BigInt)>,
    collector: &mut PlanCollector,
) -> Csp1dResult<()> {
    if collector.limit_reached() {
        return Ok(());
    }
    if index >= entries.len() {
        if used_products >= 2 {
            collector.try_collect(BareCuttingPlan {
                items: plan.clone(),
            });
        }
        return Ok(());
    }
    let (product, minimum, maximum) = &entries[index];
    let mut quantity = minimum.clone();
    while quantity.cmp(maximum) != std::cmp::Ordering::Greater {
        let needed = product.product_length * quantity_to_f64(&quantity)?;
        let cannot_fit_remaining = remaining_length
            .partial_cmp(&(needed - precision))
            .is_none_or(|ordering| ordering == std::cmp::Ordering::Less);
        if quantity > BigInt::zero() && cannot_fit_remaining {
            break;
        }
        if collector.limit_reached() {
            return Ok(());
        }
        if quantity > BigInt::zero() {
            set_plan_quantity(plan, &product.product_key, quantity.clone());
            search_n_sum(
                entries,
                index + 1,
                remaining_length - needed,
                used_products + 1,
                precision,
                plan,
                collector,
            )?;
            remove_plan_quantity(plan, &product.product_key);
        } else {
            search_n_sum(
                entries,
                index + 1,
                remaining_length,
                used_products,
                precision,
                plan,
                collector,
            )?;
        }
        quantity += BigInt::one();
    }
    Ok(())
}

fn generate_dfs(
    material_length: f64,
    products: &[BareGenerationProduct],
    constraints: &BareGenerationConstraints,
    existing_plans: &[BareCuttingPlan],
) -> Csp1dResult<Vec<BareCuttingPlan>> {
    let mut collector = PlanCollector::new(
        existing_plans,
        Some(constraints.max_solutions.clone()),
        true,
    );
    let mut plan = Vec::new();
    let mut current_cuts = BigInt::zero();
    search_dfs(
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
    remaining_length: f64,
    products: &[BareGenerationProduct],
    product_index: usize,
    plan: &mut Vec<(String, BigInt)>,
    current_cuts: &mut BigInt,
    depth: i64,
    constraints: &BareGenerationConstraints,
    collector: &mut PlanCollector,
) -> Csp1dResult<()> {
    if BigInt::from(depth) >= constraints.max_depth {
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
    let minimum =
        constraint.map_or_else(BigInt::zero, |constraint| constraint.min_quantity.clone());
    let maximum = std::cmp::min(
        product.max_quantity.clone(),
        constraint.map_or_else(
            || product.max_quantity.clone(),
            |constraint| constraint.max_quantity.clone(),
        ),
    );
    let mut quantity = minimum;
    while quantity <= maximum {
        let needed = product.product_length * quantity_to_f64(&quantity)?;
        let cannot_fit_remaining = remaining_length
            .partial_cmp(&(needed - constraints.precision))
            .is_none_or(|ordering| ordering == std::cmp::Ordering::Less);
        if quantity > BigInt::zero() && cannot_fit_remaining {
            break;
        }
        let next_cuts = current_cuts.clone() + &quantity;
        if quantity > BigInt::zero()
            && constraints.max_knife_count > BigInt::zero()
            && next_cuts > constraints.max_knife_count
        {
            break;
        }

        if quantity > BigInt::zero() {
            set_plan_quantity(plan, &product.product_key, quantity.clone());
        } else {
            remove_plan_quantity(plan, &product.product_key);
        }
        let previous_cuts = current_cuts.clone();
        *current_cuts = next_cuts;
        search_dfs(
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

        quantity += BigInt::one();
    }

    remove_plan_quantity(plan, &product.product_key);
    search_dfs(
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

fn collect_dfs_plan(plan: &[(String, BigInt)], collector: &mut PlanCollector) {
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

fn normalize_items(items: &[(String, BigInt)]) -> Vec<(String, BigInt)> {
    let mut normalized = Vec::with_capacity(items.len());
    for (key, quantity) in items {
        set_plan_quantity(&mut normalized, key, quantity.clone());
    }
    normalized.sort_by(|(left, _), (right, _)| left.cmp(right));
    normalized
}

fn set_plan_quantity(items: &mut Vec<(String, BigInt)>, key: &str, quantity: BigInt) {
    if let Some((_, current)) = items.iter_mut().find(|(current, _)| current == key) {
        *current = quantity;
    } else {
        items.push((key.to_string(), quantity));
    }
}

fn remove_plan_quantity(items: &mut Vec<(String, BigInt)>, key: &str) {
    if let Some(index) = items.iter().position(|(current, _)| current == key) {
        items.remove(index);
    }
}

fn quantity_to_f64(quantity: &BigInt) -> Csp1dResult<f64> {
    quantity
        .to_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| Csp1dError::IntegerFloatOverflow {
            message: "int too large to convert to float".to_string(),
        })
}

/// Python `step_index` 的逐分支实现 / Branch-for-branch implementation of Python `step_index`
fn step_index(ratio: f64) -> Csp1dResult<BigInt> {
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
    BigInt::from_f64(selected).ok_or_else(|| Csp1dError::InvalidInput {
        message: "步进数量无法转换为整数 / Step quantity cannot be converted to an integer"
            .to_string(),
    })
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

/// 返回可通过协切过滤的方案下标 / Return indices of plans that pass co-cut filtering
///
/// `None` 表示调用方必须原样返回输入；`Some(indices)` 表示按原顺序保留指定条目。
/// `None` means the caller must return the input unchanged; `Some(indices)` means
/// retain the selected entries in their original order.
pub fn compatible_costar_plan_indices(
    plans: &[BareCuttingPlan],
    costars: &[(String, String, bool)],
    rest_width: Option<f64>,
) -> Option<Vec<usize>> {
    if rest_width.is_some_and(|width| width <= 0.0) || costars.is_empty() {
        return None;
    }
    Some(
        plans
            .iter()
            .enumerate()
            .filter(|(_, plan)| {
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
            .map(|(index, _)| index)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(key: &str, length: f64, max_quantity: i64) -> BareGenerationProduct {
        BareGenerationProduct {
            product_key: key.to_string(),
            product_length: length,
            max_quantity: max_quantity.into(),
        }
    }

    fn quantities(plans: &[BareCuttingPlan], key: &str) -> Vec<BigInt> {
        plans
            .iter()
            .filter_map(|plan| {
                plan.items
                    .iter()
                    .find(|(current, _)| current == key)
                    .map(|(_, quantity)| quantity.clone())
            })
            .collect()
    }

    #[test]
    fn canonical_plan_queries_preserve_first_match_and_storage_order() {
        let plan = BareCuttingPlan {
            items: vec![
                ("b".to_string(), 5.into()),
                ("a".to_string(), 3.into()),
                ("a".to_string(), 7.into()),
            ],
        };

        assert_eq!(plan.quantity_of("a"), Some(&BigInt::from(3)));
        assert_eq!(plan.quantity_of("missing"), None);
        assert!(plan.contains_product("b"));
        assert!(!plan.contains_product("missing"));
        assert_eq!(plan.total_quantity(), BigInt::from(15));
    }

    #[test]
    fn canonical_indices_preserve_duplicates_and_input_order_for_equal_keys() {
        let items = vec![
            ("b".to_string(), 5.into()),
            ("a".to_string(), 3.into()),
            ("a".to_string(), 7.into()),
        ];

        assert_eq!(BareCuttingPlan::canonical_indices(&items), vec![1, 2, 0]);
    }

    #[test]
    fn canonical_pattern_preserves_duplicate_pairs_after_stable_sort() {
        let items = vec![
            ("b".to_string(), 5.into()),
            ("a".to_string(), 3.into()),
            ("a".to_string(), 7.into()),
        ];

        assert_eq!(
            BareCuttingPlanGenerator::canonical_pattern(&items),
            vec![
                ("a".to_string(), 3.into()),
                ("a".to_string(), 7.into()),
                ("b".to_string(), 5.into()),
            ]
        );
    }

    #[test]
    fn collection_merges_duplicate_keys_for_deduplication_but_returns_original_pairs() {
        let plans = vec![
            BareCuttingPlan {
                items: vec![("b".to_string(), 2.into()), ("a".to_string(), 1.into())],
            },
            BareCuttingPlan {
                items: vec![("a".to_string(), 1.into()), ("b".to_string(), 2.into())],
            },
            BareCuttingPlan {
                items: vec![("c".to_string(), 3.into())],
            },
        ];

        assert_eq!(
            BareCuttingPlanGenerator::collect(&[], &plans),
            vec![plans[0].clone(), plans[2].clone()]
        );
        assert_eq!(plans[0].canonical_pattern(), plans[1].canonical_pattern());
    }

    #[test]
    fn collection_reports_only_new_plans() {
        let existing = vec![BareCuttingPlan {
            items: vec![("b".to_string(), 2.into()), ("a".to_string(), 1.into())],
        }];
        let candidates = vec![
            BareCuttingPlan {
                items: vec![("a".to_string(), 1.into()), ("b".to_string(), 2.into())],
            },
            BareCuttingPlan {
                items: vec![("c".to_string(), 3.into())],
            },
            BareCuttingPlan {
                items: vec![("c".to_string(), 3.into())],
            },
        ];

        let result = BareCuttingPlanGenerator::collect_with_count(&existing, &candidates);
        assert_eq!(result.added_count, 1);
        assert_eq!(result.plans.len(), 2);
        assert_eq!(result.plans[1].items, vec![("c".to_string(), 3.into())]);
        assert!(BareCuttingPlanGenerator::length_is_zero(0));
        assert!(!BareCuttingPlanGenerator::length_is_zero(1));
    }

    #[test]
    fn n_same_preserves_input_order_and_quantity_bounds() {
        let products = vec![product("p1", 20.0, 7), product("p2", 30.0, 3)];
        let constraints = BareGenerationConstraints {
            product_constraints: vec![BareProductConstraint {
                product_key: "p1".to_string(),
                min_quantity: 2.into(),
                max_quantity: 4.into(),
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
                    items: vec![("p1".to_string(), 2.into())]
                },
                BareCuttingPlan {
                    items: vec![("p1".to_string(), 3.into())]
                },
                BareCuttingPlan {
                    items: vec![("p1".to_string(), 4.into())]
                },
                BareCuttingPlan {
                    items: vec![("p2".to_string(), 1.into())]
                },
                BareCuttingPlan {
                    items: vec![("p2".to_string(), 2.into())]
                },
                BareCuttingPlan {
                    items: vec![("p2".to_string(), 3.into())]
                },
            ]
        );
    }

    #[test]
    fn dfs_keeps_the_knife_limit_inclusive_and_honors_depth() {
        let products = vec![product("p1", 20.0, 5)];
        let constraints = BareGenerationConstraints {
            max_knife_count: 5.into(),
            max_depth: 10.into(),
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
        assert_eq!(
            quantities,
            vec![1.into(), 2.into(), 3.into(), 4.into(), 5.into()]
        );

        let no_depth = BareGenerationConstraints {
            max_depth: 0.into(),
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
        assert!(keys.contains(&vec![
            ("a".to_string(), 1.into()),
            ("b".to_string(), 1.into())
        ]));
    }

    #[test]
    fn step_index_absorbs_near_integer_noise_and_truncates_fractions() {
        assert_eq!(step_index(0.3 / 0.1).unwrap(), BigInt::from(3));
        assert_eq!(step_index(60.0 + 1e-8).unwrap(), BigInt::from(60));
        assert_eq!(step_index(2.5).unwrap(), BigInt::from(2));
        assert_eq!(step_index(-2.5).unwrap(), BigInt::from(-2));
        assert!(step_index(1e30).unwrap() > BigInt::from(i64::MAX));
        assert!(step_index(f64::NAN).is_err());
    }

    #[test]
    fn generation_accepts_quantities_and_limits_beyond_i64() {
        let first = (BigInt::one() << 70usize) + BigInt::from(5);
        let second = (BigInt::one() << 71usize) + BigInt::from(9);
        let first_max = &first + BigInt::one();
        let second_max = &second + BigInt::one();
        let products = vec![
            BareGenerationProduct {
                product_key: "p1".to_string(),
                product_length: 1.0,
                max_quantity: first_max.clone(),
            },
            BareGenerationProduct {
                product_key: "p2".to_string(),
                product_length: 1.0,
                max_quantity: second_max.clone(),
            },
        ];
        let constraints = BareGenerationConstraints {
            max_knife_count: &first + &second,
            max_depth: BigInt::one() << 70usize,
            max_solutions: BigInt::one() << 71usize,
            product_constraints: vec![
                BareProductConstraint {
                    product_key: "p1".to_string(),
                    min_quantity: first.clone(),
                    max_quantity: first_max,
                },
                BareProductConstraint {
                    product_key: "p2".to_string(),
                    min_quantity: second.clone(),
                    max_quantity: second_max,
                },
            ],
            ..BareGenerationConstraints::default()
        };

        for strategy in [
            BareCuttingPlanStrategy::Dfs,
            BareCuttingPlanStrategy::FullSum,
            BareCuttingPlanStrategy::NSame,
            BareCuttingPlanStrategy::NSum,
        ] {
            let plans =
                BareCuttingPlanGenerator::generate(1e30, &products, strategy, &constraints, &[])
                    .unwrap();
            assert!(!plans.is_empty());
            assert!(
                plans
                    .iter()
                    .flat_map(|plan| &plan.items)
                    .all(|(_, quantity)| { quantity > &BigInt::from(i64::MAX) })
            );
            assert!(plans.iter().any(|plan| {
                plan.items
                    .iter()
                    .any(|(key, quantity)| key == "p1" && quantity == &first)
            }));
            assert!(plans.iter().any(|plan| {
                plan.items
                    .iter()
                    .any(|(key, quantity)| key == "p2" && quantity == &second)
            }));
        }
    }

    #[test]
    fn generation_reports_quantities_outside_the_finite_float_domain() {
        let huge = BigInt::one() << 1_100usize;
        let products = vec![BareGenerationProduct {
            product_key: "p1".to_string(),
            product_length: 1.0,
            max_quantity: huge.clone(),
        }];
        let constraints = BareGenerationConstraints {
            max_depth: BigInt::from(10),
            max_solutions: BigInt::from(1),
            product_constraints: vec![BareProductConstraint {
                product_key: "p1".to_string(),
                min_quantity: huge.clone(),
                max_quantity: huge,
            }],
            ..BareGenerationConstraints::default()
        };

        let error = BareCuttingPlanGenerator::generate(
            f64::MAX,
            &products,
            BareCuttingPlanStrategy::Dfs,
            &constraints,
            &[],
        )
        .unwrap_err();
        assert!(matches!(
            error,
            Csp1dError::IntegerFloatOverflow { message }
                if message == "int too large to convert to float"
        ));
    }

    #[test]
    fn costar_filter_preserves_nonpositive_rest_width_and_input_order() {
        let plans = vec![
            BareCuttingPlan {
                items: vec![("A".to_string(), 2.into()), ("C".to_string(), 1.into())],
            },
            BareCuttingPlan {
                items: vec![("A".to_string(), 2.into()), ("B".to_string(), 3.into())],
            },
        ];
        let costars = vec![("A".to_string(), "B".to_string(), false)];
        assert_eq!(fill_costars(&plans, &costars, Some(0.0)), plans);
        assert_eq!(fill_costars(&plans, &costars, None), vec![plans[0].clone()]);
        assert_eq!(
            compatible_costar_plan_indices(&plans, &costars, Some(0.0)),
            None
        );
        assert_eq!(
            compatible_costar_plan_indices(&plans, &costars, None),
            Some(vec![0])
        );
    }

    #[test]
    fn length_pruning_preserves_python_float_boundaries() {
        let pruning = BareGenerationLengthPruning {
            material_length: 100.0,
            min_waste_length: 5.0,
            precision: 1e-8,
        };
        assert!(pruning.should_prune(4.999));
        assert!(!pruning.should_prune(5.0));
        assert!(pruning.can_fit_product(20.0, 20.0));
        assert!(!pruning.can_fit_product(19.999, 20.0));
        assert_eq!(pruning.remaining_after_cut(100.0, 30.0), 70.0);
        assert_eq!(pruning.utilization_ratio(80.0), 0.8);

        let zero = BareGenerationLengthPruning {
            material_length: 0.0,
            min_waste_length: 0.0,
            precision: 1e-8,
        };
        assert_eq!(zero.utilization_ratio(10.0), 0.0);

        let nan = BareGenerationLengthPruning {
            material_length: f64::NAN,
            min_waste_length: f64::NAN,
            precision: f64::NAN,
        };
        assert!(!nan.should_prune(f64::NAN));
        assert!(!nan.can_fit_product(f64::NAN, f64::NAN));
        assert!(nan.utilization_ratio(1.0).is_nan());
    }

    #[test]
    fn knife_pruning_accepts_exact_limits_and_arbitrary_precision() {
        let wide = BigInt::one() << 100usize;
        let pruning = BareGenerationKnifePruning {
            max_knife_count: wide.clone(),
        };
        assert!(!pruning.should_prune(&wide));
        assert!(pruning.should_prune(&(&wide + BigInt::one())));
        assert_eq!(pruning.remaining_knives(&BigInt::zero()), wide);
        assert!(pruning.can_add_cuts(&(&wide - BigInt::one()), &BigInt::one()));
        assert!(!pruning.can_add_cuts(&wide, &BigInt::one()));

        let unlimited = BareGenerationKnifePruning {
            max_knife_count: BigInt::zero(),
        };
        assert!(!unlimited.should_prune(&(BigInt::one() << 1_000usize)));
        assert_eq!(unlimited.remaining_knives(&BigInt::one()), BigInt::zero());
        assert!(unlimited.can_add_cuts(
            &(BigInt::one() << 1_000usize),
            &(BigInt::one() << 1_000usize),
        ));
    }

    #[test]
    fn product_constraint_preserves_activity_range_and_satisfaction() {
        let huge = BigInt::one() << 1_000usize;
        let constraint = BareProductConstraint {
            product_key: "p1".to_string(),
            min_quantity: huge.clone(),
            max_quantity: huge.clone() + BigInt::one(),
        };

        assert!(constraint.is_active());
        assert_eq!(
            constraint.quantity_range(),
            (&constraint.min_quantity, &constraint.max_quantity)
        );
        assert!(!constraint.is_satisfied_by(&(&huge - BigInt::one())));
        assert!(constraint.is_satisfied_by(&huge));
        assert!(constraint.is_satisfied_by(&(&huge + BigInt::one())));
        assert!(!constraint.is_satisfied_by(&(&huge + BigInt::from(2))));

        let inactive = BareProductConstraint {
            product_key: String::new(),
            min_quantity: BigInt::zero(),
            max_quantity: BigInt::zero(),
        };
        assert!(!inactive.is_active());
        assert!(inactive.is_satisfied_by(&BigInt::zero()));
    }
}
