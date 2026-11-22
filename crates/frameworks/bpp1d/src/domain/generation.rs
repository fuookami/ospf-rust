use super::model::{ExactPackingValue, invalid};
use super::{PackingContext, PackingPattern};
use num_traits::One;
use ospf_rust_core::error::Result;
use ospf_rust_core::model::LinearModelValue;
use ospf_rust_quantities::unit::UnitTrait;
use std::collections::{BTreeMap, BTreeSet};

/// 可替换候选接收策略；完整性仅对同一策略有效。 / Replaceable acceptance policy; completeness is scoped to this same policy.
pub trait PatternPolicy {
    /// 校验业务候选；错误不能被当作普通拒绝吞掉。 / Check a business candidate; errors must not be swallowed as rejection.
    fn accept(&self, pattern: &PackingPattern) -> Result<bool>;
}

/// 接收所有领域可行列。 / Accept every domain-feasible pattern.
#[derive(Debug, Clone, Copy, Default)]
pub struct AcceptAllPatterns;

impl PatternPolicy for AcceptAllPatterns {
    fn accept(&self, _: &PackingPattern) -> Result<bool> {
        Ok(true)
    }
}

/// 有界搜索预算。 / Bounded search budgets.
#[derive(Debug, Clone, Copy)]
pub struct PatternGenerationConfig {
    /// 最大保留列数。 / Maximum retained patterns.
    pub max_patterns: usize,
    /// 最大访问节点数。 / Maximum visited nodes.
    pub max_nodes: usize,
}

impl Default for PatternGenerationConfig {
    fn default() -> Self {
        Self {
            max_patterns: 10_000,
            max_nodes: 100_000,
        }
    }
}

/// 候选及精确截断状态。 / Candidates with explicit truncation state.
#[derive(Debug, Clone)]
pub struct PatternGenerationResult {
    /// 去重可行列。 / Deduplicated feasible patterns.
    pub patterns: Vec<PackingPattern>,
    /// 是否穷尽全部库存可用箱型的策略可行组合。 / Whether all policy-feasible compositions of available bin types were exhausted.
    pub complete: bool,
    /// 访问节点数。 / Visited nodes.
    pub visited_nodes: usize,
}

struct SearchNode<V: LinearModelValue> {
    index: usize,
    used: ExactPackingValue<V>,
    weight: ExactPackingValue<V>,
    count: u64,
    occupied: bool,
}

impl<V, L, W> PackingContext<V, L, W>
where
    V: LinearModelValue + One,
    L: UnitTrait + Clone,
    W: UnitTrait + Clone,
{
    /// 迭代深搜避免物品种类导致调用栈溢出；所有节点均计入预算。
    /// Iterative DFS avoids item-count stack overflow; every visited node consumes budget.
    pub fn generate_patterns(
        &self,
        config: PatternGenerationConfig,
        policy: &dyn PatternPolicy,
    ) -> Result<PatternGenerationResult> {
        self.generate_patterns_with_control(config, policy, || true)
    }

    /// 使用节点级控制执行候选搜索；控制失败返回当前明确标记为不完整的候选。
    /// Run candidate search with node-level control; a stopped control returns explicitly incomplete candidates.
    pub(crate) fn generate_patterns_with_control<F>(
        &self,
        config: PatternGenerationConfig,
        policy: &dyn PatternPolicy,
        mut keep_going: F,
    ) -> Result<PatternGenerationResult>
    where
        F: FnMut() -> bool,
    {
        if config.max_nodes == 0 || config.max_patterns == 0 {
            return Err(invalid("BPP1D search budgets must be positive"));
        }
        let items = self
            .problem
            .items
            .iter()
            .filter(|item| item.amount > 0)
            .collect::<Vec<_>>();
        let lengths = items
            .iter()
            .map(|item| ExactPackingValue::new(item.length.value.clone()))
            .collect::<Result<Vec<_>>>()?;
        let weights = items
            .iter()
            .map(|item| ExactPackingValue::new(item.weight.value.clone()))
            .collect::<Result<Vec<_>>>()?;
        let spacing = ExactPackingValue::new(self.problem.spacing.value.clone())?;
        let mut patterns = BTreeSet::new();
        let mut visited_nodes = 0;
        for bin in self
            .problem
            .bin_types
            .iter()
            .filter(|bin| bin.inventory != Some(0))
        {
            // DFS 回到某层后会覆盖该层以下的计数，无需复制分支状态。 / DFS overwrites descendant counts after backtracking, avoiding branch-state copies.
            let mut amounts = vec![0; items.len()];
            let mut occupied_items = Vec::<usize>::new();
            let mut stack = vec![SearchNode {
                index: 0,
                used: ExactPackingValue::zero(),
                weight: ExactPackingValue::zero(),
                count: 0,
                occupied: false,
            }];
            while let Some(node) = stack.pop() {
                if !keep_going() {
                    return Ok(PatternGenerationResult {
                        patterns: patterns.into_iter().collect(),
                        complete: false,
                        visited_nodes,
                    });
                }
                if visited_nodes == config.max_nodes || patterns.len() == config.max_patterns {
                    return Ok(PatternGenerationResult {
                        patterns: patterns.into_iter().collect(),
                        complete: false,
                        visited_nodes,
                    });
                }
                visited_nodes += 1;
                if node.index == items.len() {
                    if node.occupied {
                        // 只在公开候选边界物化业务键。 / Materialize business keys only at the candidate boundary.
                        let mut pattern_amounts = BTreeMap::new();
                        for &index in &occupied_items {
                            pattern_amounts.insert(items[index].id.clone(), amounts[index]);
                        }
                        let pattern = PackingPattern {
                            bin_type_id: bin.id.clone(),
                            amounts: pattern_amounts,
                        };
                        self.validate_pattern(&pattern)?;
                        if policy.accept(&pattern)? {
                            patterns.insert(pattern);
                        }
                    }
                    continue;
                }
                let item = items[node.index];
                let count = node.count;
                amounts[node.index] = count;
                while occupied_items
                    .last()
                    .is_some_and(|&index| index >= node.index)
                {
                    occupied_items.pop();
                }
                if count > 0 {
                    occupied_items.push(node.index);
                }
                if count < item.amount {
                    let used = if node.occupied {
                        node.used.add(&spacing)?.add(&lengths[node.index])?
                    } else {
                        node.used.add(&lengths[node.index])?
                    };
                    let weight = node.weight.add(&weights[node.index])?;
                    if used.less_equal(&ExactPackingValue::new(bin.length.value.clone())?)?
                        && weight
                            .less_equal(&ExactPackingValue::new(bin.max_weight.value.clone())?)?
                    {
                        stack.push(SearchNode {
                            index: node.index,
                            used,
                            weight,
                            count: count + 1,
                            occupied: true,
                        });
                    }
                }
                stack.push(SearchNode {
                    index: node.index + 1,
                    count: 0,
                    ..node
                });
            }
        }
        Ok(PatternGenerationResult {
            patterns: patterns.into_iter().collect(),
            complete: true,
            visited_nodes,
        })
    }

    /// 降序首次／最佳适应初始列；独立件数预算，不声称覆盖全部候选或库存可行。
    /// FFD/BFD seed columns, with a separate expansion budget and no completeness or inventory-feasibility claim.
    pub fn initial_patterns(
        &self,
        best_fit: bool,
        expansion_limit: u64,
        policy: &dyn PatternPolicy,
    ) -> Result<Vec<PackingPattern>> {
        self.initial_patterns_with_control(best_fit, expansion_limit, policy, || true)
    }

    /// 使用节点级控制生成初始列；停止时只返回调用前已经形成的部分集合。
    /// Generate seed columns with node-level control; a stop returns only the partial set formed before it.
    pub(crate) fn initial_patterns_with_control<F>(
        &self,
        best_fit: bool,
        expansion_limit: u64,
        policy: &dyn PatternPolicy,
        mut keep_going: F,
    ) -> Result<Vec<PackingPattern>>
    where
        F: FnMut() -> bool,
    {
        let total = self
            .problem
            .items
            .iter()
            .try_fold(0u64, |sum, item| sum.checked_add(item.amount))
            .ok_or_else(|| invalid("BPP1D seed expansion overflow"))?;
        if total > expansion_limit {
            return Err(invalid("BPP1D seed expansion budget exceeded"));
        }
        let mut items = self.problem.items.iter().collect::<Vec<_>>();
        items.sort_by(|a, b| {
            b.length
                .value
                .partial_cmp(&a.length.value)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.id.cmp(&b.id))
        });
        let mut result = BTreeSet::new();
        for bin in self
            .problem
            .bin_types
            .iter()
            .filter(|bin| bin.inventory != Some(0))
        {
            if !keep_going() {
                return Ok(result.into_iter().collect());
            }
            let mut packed: Vec<(PackingPattern, ExactPackingValue<V>, ExactPackingValue<V>)> =
                Vec::new();
            for item in &items {
                if !keep_going() {
                    return Ok(result.into_iter().collect());
                }
                let item_length = ExactPackingValue::new(item.length.value.clone())?;
                let item_weight = ExactPackingValue::new(item.weight.value.clone())?;
                let bin_length = ExactPackingValue::new(bin.length.value.clone())?;
                let bin_weight = ExactPackingValue::new(bin.max_weight.value.clone())?;
                if item.amount == 0
                    || item_length.greater(&bin_length)?
                    || item_weight.greater(&bin_weight)?
                {
                    continue;
                }
                let singleton = PackingPattern {
                    bin_type_id: bin.id.clone(),
                    amounts: BTreeMap::from([(item.id.clone(), 1)]),
                };
                if policy.accept(&singleton)? {
                    result.insert(singleton);
                }
                for _ in 0..item.amount {
                    if !keep_going() {
                        return Ok(result.into_iter().collect());
                    }
                    let mut selected: Option<usize> = None;
                    for (index, (_, used, weight)) in packed.iter().enumerate() {
                        let candidate = used
                            .add(&ExactPackingValue::new(self.problem.spacing.value.clone())?)?
                            .add(&item_length)?;
                        let candidate_weight = weight.add(&item_weight)?;
                        let better = match selected {
                            None => true,
                            Some(previous) => best_fit && used.greater(&packed[previous].1)?,
                        };
                        if candidate.less_equal(&bin_length)?
                            && candidate_weight.less_equal(&bin_weight)?
                            && better
                        {
                            selected = Some(index);
                        }
                    }
                    if let Some(index) = selected {
                        let (pattern, used, weight) = &mut packed[index];
                        *pattern.amounts.entry(item.id.clone()).or_default() += 1;
                        *used = used
                            .add(&ExactPackingValue::new(self.problem.spacing.value.clone())?)?
                            .add(&item_length)?;
                        *weight = weight.add(&item_weight)?;
                    } else {
                        packed.push((
                            PackingPattern {
                                bin_type_id: bin.id.clone(),
                                amounts: BTreeMap::from([(item.id.clone(), 1)]),
                            },
                            item_length.clone(),
                            item_weight.clone(),
                        ));
                    }
                }
            }
            for (pattern, _, _) in packed {
                self.validate_pattern(&pattern)?;
                if policy.accept(&pattern)? {
                    result.insert(pattern);
                }
            }
        }
        Ok(result.into_iter().collect())
    }
}

#[cfg(test)]
struct LegacySearchNode<V: LinearModelValue> {
    index: usize,
    used: ExactPackingValue<V>,
    weight: ExactPackingValue<V>,
    amounts: BTreeMap<String, u64>,
}

#[cfg(test)]
impl<V, L, W> PackingContext<V, L, W>
where
    V: LinearModelValue + One,
    L: UnitTrait + Clone,
    W: UnitTrait + Clone,
{
    pub(crate) fn generate_patterns_reference(
        &self,
        config: PatternGenerationConfig,
        policy: &dyn PatternPolicy,
    ) -> Result<PatternGenerationResult> {
        if config.max_nodes == 0 || config.max_patterns == 0 {
            return Err(invalid("BPP1D search budgets must be positive"));
        }
        let items = self
            .problem
            .items
            .iter()
            .filter(|item| item.amount > 0)
            .collect::<Vec<_>>();
        let mut patterns = BTreeSet::new();
        let mut visited_nodes = 0;
        for bin in self
            .problem
            .bin_types
            .iter()
            .filter(|bin| bin.inventory != Some(0))
        {
            let mut stack = vec![LegacySearchNode {
                index: 0,
                used: ExactPackingValue::zero(),
                weight: ExactPackingValue::zero(),
                amounts: BTreeMap::new(),
            }];
            while let Some(node) = stack.pop() {
                if visited_nodes == config.max_nodes || patterns.len() == config.max_patterns {
                    return Ok(PatternGenerationResult {
                        patterns: patterns.into_iter().collect(),
                        complete: false,
                        visited_nodes,
                    });
                }
                visited_nodes += 1;
                if node.index == items.len() {
                    if !node.amounts.is_empty() {
                        let pattern = PackingPattern {
                            bin_type_id: bin.id.clone(),
                            amounts: node.amounts,
                        };
                        self.validate_pattern(&pattern)?;
                        if policy.accept(&pattern)? {
                            patterns.insert(pattern);
                        }
                    }
                    continue;
                }
                let item = items[node.index];
                let count = node.amounts.get(&item.id).copied().unwrap_or(0);
                if count < item.amount {
                    let used = if node.amounts.is_empty() {
                        node.used
                            .add(&ExactPackingValue::new(item.length.value.clone())?)?
                    } else {
                        node.used
                            .add(&ExactPackingValue::new(self.problem.spacing.value.clone())?)?
                            .add(&ExactPackingValue::new(item.length.value.clone())?)?
                    };
                    let weight = node
                        .weight
                        .add(&ExactPackingValue::new(item.weight.value.clone())?)?;
                    if used.less_equal(&ExactPackingValue::new(bin.length.value.clone())?)?
                        && weight
                            .less_equal(&ExactPackingValue::new(bin.max_weight.value.clone())?)?
                    {
                        let mut amounts = node.amounts.clone();
                        amounts.insert(item.id.clone(), count + 1);
                        stack.push(LegacySearchNode {
                            index: node.index,
                            used,
                            weight,
                            amounts,
                        });
                    }
                }
                stack.push(LegacySearchNode {
                    index: node.index + 1,
                    ..node
                });
            }
        }
        Ok(PatternGenerationResult {
            patterns: patterns.into_iter().collect(),
            complete: true,
            visited_nodes,
        })
    }
}
