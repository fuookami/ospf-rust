use num_rational::BigRational;
use num_traits::{FromPrimitive, One, ToPrimitive};
use ospf_rust_core::error::{CoreError, ModelError, Result};
use ospf_rust_core::model::LinearModelValue;
use ospf_rust_framework_bpp::infrastructure::PackingValueAdapter;
use ospf_rust_quantities::quantity::Quantity;
use ospf_rust_quantities::unit::{Kilogram, Meter, UnitTrait};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn invalid(message: impl Into<String>) -> CoreError {
    ModelError::InvalidConstraint(message.into()).into()
}

pub(super) fn checked<V: LinearModelValue>(value: V) -> Result<V> {
    if value.is_finite_value() {
        Ok(value)
    } else {
        Err(invalid("nonfinite BPP1D value"))
    }
}

pub(super) fn scalar<V: LinearModelValue + FromPrimitive + ToPrimitive>(value: u64) -> Result<V> {
    V::from_u64(value)
        .filter(|converted| converted.to_u64() == Some(value))
        .ok_or_else(|| invalid("BPP1D count is not exactly representable in the model domain"))
}

pub(super) fn scale<V: LinearModelValue>(value: &V, mut count: u64) -> Result<V> {
    let mut result = V::zero();
    let mut factor = value.clone();
    while count != 0 {
        if count & 1 != 0 {
            result = checked(result + factor.clone())?;
        }
        count >>= 1;
        if count != 0 {
            factor = checked(factor.clone() + factor)?;
        }
    }
    Ok(result)
}

/// Candidate arithmetic that uses exact binary values for floating domains.
/// 候选算术；浮点域使用精确二进制值，其他数值域使用原域运算。
#[derive(Debug, Clone)]
pub(super) struct ExactPackingValue<V: LinearModelValue> {
    native: V,
    exact: Option<BigRational>,
}

impl<V> ExactPackingValue<V>
where
    V: LinearModelValue + One,
{
    /// Validate an input value and retain its exact binary interpretation when available.
    /// 校验输入值，并在可用时保留其精确二进制解释。
    pub(super) fn new(value: V) -> Result<Self> {
        let native = checked(value)?;
        let exact = native.exact_binary_value();
        Ok(Self { native, exact })
    }

    /// Typed zero with the same exact/native domain semantics as input values.
    /// 与输入值采用相同精确／原域语义的类型化零。
    pub(super) fn zero() -> Self {
        let native = V::zero();
        let exact = native.exact_binary_value();
        Self { native, exact }
    }

    /// Add two values without changing floating-domain accumulation semantics.
    /// 相加两个值，同时保持浮点域累积语义。
    pub(super) fn add(&self, right: &Self) -> Result<Self> {
        let exact = match (&self.exact, &right.exact) {
            (Some(left), Some(right)) => Some(left + right),
            (None, None) => None,
            _ => {
                return Err(invalid(
                    "BPP1D exact and native arithmetic domains cannot be mixed",
                ));
            }
        };
        let native = if exact.is_some() {
            self.native.clone() + right.native.clone()
        } else {
            checked(self.native.clone() + right.native.clone())?
        };
        Ok(Self { native, exact })
    }

    /// Subtract two values with exact floating-domain bookkeeping.
    /// 相减两个值，并对浮点域使用精确保留。
    pub(super) fn sub(&self, right: &Self) -> Result<Self> {
        let exact = match (&self.exact, &right.exact) {
            (Some(left), Some(right)) => Some(left - right),
            (None, None) => None,
            _ => {
                return Err(invalid(
                    "BPP1D exact and native arithmetic domains cannot be mixed",
                ));
            }
        };
        let native = if exact.is_some() {
            self.native.clone() - right.native.clone()
        } else {
            checked(self.native.clone() - right.native.clone())?
        };
        Ok(Self { native, exact })
    }

    /// Multiply by an exact unsigned count.
    /// 以精确无符号件数进行乘法。
    pub(super) fn scale(&self, count: u64) -> Result<Self> {
        let factor = BigRational::from_integer(count.into());
        let exact = self.exact.as_ref().map(|value| value * &factor);
        let native = match &exact {
            Some(_) => {
                let mut total = V::zero();
                let mut addend = self.native.clone();
                let mut count = count;
                while count != 0 {
                    if count & 1 != 0 {
                        total = total + addend.clone();
                    }
                    count >>= 1;
                    if count != 0 {
                        addend = addend.clone() + addend;
                    }
                }
                total
            }
            None => scale(&self.native, count)?,
        };
        Ok(Self { native, exact })
    }

    /// Exact domain comparison, never falling back from a floating rational.
    /// 精确域比较，发生浮点有理值时不回退到浮点比较。
    pub(super) fn cmp(&self, right: &Self) -> Result<Ordering> {
        match (&self.exact, &right.exact) {
            (Some(left), Some(right)) => Ok(left.cmp(right)),
            (None, None) => self
                .native
                .partial_cmp(&right.native)
                .ok_or_else(|| invalid("BPP1D values are not orderable")),
            _ => Err(invalid(
                "BPP1D exact and native arithmetic domains cannot be mixed",
            )),
        }
    }

    /// Check equality in the exact domain when the value type has one.
    /// 数值类型具有精确域时按精确域检查相等。
    pub(super) fn equal(&self, right: &Self) -> Result<bool> {
        Ok(self.cmp(right)? == Ordering::Equal)
    }

    /// Check `self < right`.
    /// 检查 `self < right`。
    pub(super) fn less(&self, right: &Self) -> Result<bool> {
        Ok(self.cmp(right)? == Ordering::Less)
    }

    /// Check `self <= right`.
    /// 检查 `self <= right`。
    pub(super) fn less_equal(&self, right: &Self) -> Result<bool> {
        Ok(self.cmp(right)? != Ordering::Greater)
    }

    /// Check `self > right`.
    /// 检查 `self > right`。
    pub(super) fn greater(&self, right: &Self) -> Result<bool> {
        Ok(self.cmp(right)? == Ordering::Greater)
    }

    /// Borrow the native value used by the public result boundary.
    /// 借用公共结果边界使用的原数值。
    pub(super) fn native(&self) -> &V {
        &self.native
    }

    /// Reject a derived value that cannot be represented losslessly in the native output domain.
    /// 拒绝无法无损写入原数值输出域的派生值。
    pub(super) fn ensure_lossless(&self) -> Result<()> {
        if checked(self.native.clone()).is_err() {
            return Err(invalid(
                "BPP1D derived value cannot be represented finitely in the output domain",
            ));
        }
        if let Some(exact) = &self.exact
            && self.native.exact_binary_value().as_ref() != Some(exact)
        {
            return Err(invalid(
                "BPP1D derived value cannot be represented losslessly in the output domain",
            ));
        }
        Ok(())
    }
}

/// 精确需求物品；身份不因尺寸相同而合并。 / Exact-demand item; equal dimensions never merge identities.
#[derive(Debug, Clone)]
pub struct Item<V, L: UnitTrait, W: UnitTrait> {
    /// 物品身份。 / Item identity.
    pub id: String,
    /// 单件长度。 / Piece length.
    pub length: Quantity<V, L>,
    /// 单件重量。 / Piece weight.
    pub weight: Quantity<V, W>,
    /// 精确件数。 / Exact demand.
    pub amount: u64,
    /// 单件物料贡献。 / Per-piece material contributions.
    pub materials: BTreeMap<String, u64>,
}

/// 箱型与可选有限库存。 / Bin type with optional finite inventory.
#[derive(Debug, Clone)]
pub struct BinType<V, L: UnitTrait, W: UnitTrait> {
    /// 箱型身份。 / Bin-type identity.
    pub id: String,
    /// 长度容量。 / Length capacity.
    pub length: Quantity<V, L>,
    /// 重量容量。 / Weight capacity.
    pub max_weight: Quantity<V, W>,
    /// 正有限成本。 / Positive finite cost.
    pub cost: V,
    /// 可用箱数；None 表示无限。 / Available bins; None means unlimited.
    pub inventory: Option<u64>,
}

/// 可复用组合列，以箱型和逐物品件数稳定去重。 / Reusable pattern, deduplicated by bin type and item counts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackingPattern {
    /// 箱型身份。 / Bin-type identity.
    pub bin_type_id: String,
    /// 非零物品件数。 / Nonzero piece counts.
    pub amounts: BTreeMap<String, u64>,
}

impl PackingPattern {
    /// 无歧义稳定组合键。 / Unambiguous stable composition key.
    pub fn key(&self) -> String {
        format!(
            "{}:{}|{}",
            self.bin_type_id.len(),
            self.bin_type_id,
            self.amounts
                .iter()
                .map(|(id, count)| format!("{}:{id}={count}", id.len()))
                .collect::<Vec<_>>()
                .join(";")
        )
    }
}

/// 装箱目标；长度按声明模型单位计算。 / Packing objective; length uses the declared model unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackingObjective {
    /// 最少箱数。 / Minimum number of bins.
    BinCount,
    /// 最小消耗箱长。 / Minimum consumed bin length.
    ConsumedLength,
    /// 最小成本。 / Minimum cost.
    Cost,
}

/// 一维装箱输入，间距仅位于相邻物品之间。 / One-dimensional input, with gaps only between adjacent pieces.
#[derive(Debug, Clone)]
pub struct PackingProblem<V, L: UnitTrait, W: UnitTrait> {
    /// 需求。 / Demands.
    pub items: Vec<Item<V, L, W>>,
    /// 箱型。 / Bin types.
    pub bin_types: Vec<BinType<V, L, W>>,
    /// 相邻件间距，无尾间距。 / Inter-piece gap, without a trailing gap.
    pub spacing: Quantity<V, L>,
    /// 长度归一单位。 / Length normalization unit.
    pub length_unit: L,
    /// 重量归一单位。 / Weight normalization unit.
    pub weight_unit: W,
    /// 目标口径。 / Objective metric.
    pub objective: PackingObjective,
}

/// 已在原数值域归一和验证的问题，不能绕过构造校验。
/// A problem normalized and validated in its native value domain, without unchecked construction.
#[derive(Debug, Clone)]
pub struct PackingContext<V, L: UnitTrait, W: UnitTrait> {
    pub(super) problem: PackingProblem<V, L, W>,
}

impl<V, L, W> PackingContext<V, L, W>
where
    V: LinearModelValue + One,
    L: UnitTrait + Clone,
    W: UnitTrait + Clone,
{
    /// 显式归一长度和重量，原输入与外部模型均不修改。
    /// Normalize length and weight explicitly, leaving the input and external models untouched.
    pub fn new(
        mut problem: PackingProblem<V, L, W>,
        length_adapter: &dyn PackingValueAdapter<V, L>,
        weight_adapter: &dyn PackingValueAdapter<V, W>,
    ) -> Result<Self> {
        if problem.length_unit.dimension_symbol() != Meter.dimension_symbol()
            || problem.weight_unit.dimension_symbol() != Kilogram.dimension_symbol()
        {
            return Err(invalid("BPP1D requires physical length and mass units"));
        }
        let item_ids = problem
            .items
            .iter()
            .map(|item| &item.id)
            .collect::<BTreeSet<_>>();
        let bin_ids = problem
            .bin_types
            .iter()
            .map(|bin| &bin.id)
            .collect::<BTreeSet<_>>();
        if item_ids.len() != problem.items.len()
            || item_ids.iter().any(|id| id.trim().is_empty())
            || problem.bin_types.is_empty()
            || bin_ids.len() != problem.bin_types.len()
            || bin_ids.iter().any(|id| id.trim().is_empty())
        {
            return Err(invalid("invalid BPP1D item or bin identities"));
        }
        problem.spacing = Quantity::new(
            checked(length_adapter.quantity(&problem.spacing, &problem.length_unit)?)?,
            problem.length_unit.clone(),
        );
        if problem.spacing.value < V::zero() {
            return Err(invalid("negative BPP1D spacing"));
        }
        for item in &mut problem.items {
            item.length = Quantity::new(
                checked(length_adapter.quantity(&item.length, &problem.length_unit)?)?,
                problem.length_unit.clone(),
            );
            item.weight = Quantity::new(
                checked(weight_adapter.quantity(&item.weight, &problem.weight_unit)?)?,
                problem.weight_unit.clone(),
            );
            if item.length.value <= V::zero() || item.weight.value < V::zero() {
                return Err(invalid("invalid BPP1D item dimensions"));
            }
        }
        for bin in &mut problem.bin_types {
            bin.length = Quantity::new(
                checked(length_adapter.quantity(&bin.length, &problem.length_unit)?)?,
                problem.length_unit.clone(),
            );
            bin.max_weight = Quantity::new(
                checked(weight_adapter.quantity(&bin.max_weight, &problem.weight_unit)?)?,
                problem.weight_unit.clone(),
            );
            if bin.length.value <= V::zero()
                || bin.max_weight.value < V::zero()
                || !bin.cost.is_finite_value()
                || bin.cost <= V::zero()
            {
                return Err(invalid("invalid BPP1D bin capacity or cost"));
            }
        }
        Ok(Self { problem })
    }

    /// 已归一的不可变输入。 / Immutable normalized input.
    pub fn problem(&self) -> &PackingProblem<V, L, W> {
        &self.problem
    }

    /// 校验组合容量、引用及需求上界，不展开大件数。 / Check pattern capacity, references and demand bounds without expanding large counts.
    pub fn validate_pattern(&self, pattern: &PackingPattern) -> Result<()> {
        let bin = self
            .problem
            .bin_types
            .iter()
            .find(|bin| bin.id == pattern.bin_type_id)
            .ok_or_else(|| invalid("unknown BPP1D pattern bin"))?;
        if pattern.amounts.is_empty() {
            return Err(invalid("empty BPP1D pattern"));
        }
        let mut pieces = 0u64;
        let mut length = ExactPackingValue::zero();
        let mut weight = ExactPackingValue::zero();
        for (id, count) in &pattern.amounts {
            let item = self
                .problem
                .items
                .iter()
                .find(|item| item.id == *id)
                .ok_or_else(|| invalid("unknown BPP1D pattern item"))?;
            if *count == 0 || *count > item.amount {
                return Err(invalid("invalid BPP1D pattern count"));
            }
            pieces = pieces
                .checked_add(*count)
                .ok_or_else(|| invalid("BPP1D piece count overflow"))?;
            length =
                length.add(&ExactPackingValue::new(item.length.value.clone())?.scale(*count)?)?;
            weight =
                weight.add(&ExactPackingValue::new(item.weight.value.clone())?.scale(*count)?)?;
        }
        length = length.add(
            &ExactPackingValue::new(self.problem.spacing.value.clone())?
                .scale(pieces.saturating_sub(1))?,
        )?;
        if length.greater(&ExactPackingValue::new(bin.length.value.clone())?)?
            || weight.greater(&ExactPackingValue::new(bin.max_weight.value.clone())?)?
        {
            return Err(invalid("BPP1D pattern exceeds bin capacity"));
        }
        Ok(())
    }

    /// 统一目标系数。 / Unified objective coefficient.
    pub fn pattern_cost(&self, pattern: &PackingPattern) -> Result<V> {
        let bin = self
            .problem
            .bin_types
            .iter()
            .find(|bin| bin.id == pattern.bin_type_id)
            .ok_or_else(|| invalid("unknown BPP1D pattern bin"))?;
        Ok(match self.problem.objective {
            PackingObjective::BinCount => V::one(),
            PackingObjective::ConsumedLength => bin.length.value.clone(),
            PackingObjective::Cost => bin.cost.clone(),
        })
    }
}
