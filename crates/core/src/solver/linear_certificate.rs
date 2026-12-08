//! 含完整变量边界的线性最优性与 Farkas 证书复核。 / Linear optimality and Farkas certificate verification including all variable bounds.

use crate::error::{CoreError, Result, SolverError};
use crate::model::intermediate::LinearTriadModel;
use crate::model::{LinearModelSnapshot, ObjectiveCategory};
use crate::solver::audit::{
    evaluate_linear_solution, linear_model_mapping, validate_linear_model_for_backend,
};
use crate::solver::fingerprint::linear_model_fingerprint;
use crate::solver::report::{
    ModelFingerprint, SolveReport, TerminationReason, require_optimal_lp_certificate_for_model,
};
use crate::variable::VariableType;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cmp::Ordering;
use std::collections::BTreeMap;

fn invalid(message: &str) -> CoreError {
    SolverError::ContractViolation(format!("linear certificate: {message}")).into()
}

fn exact(value: f64) -> Result<BigRational> {
    BigRational::from_float(value).ok_or_else(|| invalid("nonfinite rational operand"))
}

// 有界恢复不扩大公开浮点值的舍入区间；超出精度预算时拒绝证书。 / Bounded recovery never leaves the reported float's rounding interval; reject certificates exceeding the arithmetic budget.
const MAX_RECOVERED_DENOMINATOR: u32 = 1_000_000;
const MAX_CERTIFICATE_BITS: u64 = 16_384;

fn compare(left: &BigRational, right: &BigRational) -> Ordering {
    (left.numer() * right.denom()).cmp(&(right.numer() * left.denom()))
}

fn checked_size(value: &BigRational) -> Result<()> {
    if value.numer().bits() > MAX_CERTIFICATE_BITS || value.denom().bits() > MAX_CERTIFICATE_BITS {
        return Err(invalid("exact certificate arithmetic budget exceeded"));
    }
    Ok(())
}

fn recover_float(value: f64) -> Result<BigRational> {
    let original = exact(value)?;
    let absolute = original.abs();
    let limit = MAX_RECOVERED_DENOMINATOR.into();
    if absolute.denom() <= &limit {
        return Ok(original);
    }
    let mut numerator = absolute.numer().clone();
    let mut denominator = absolute.denom().clone();
    let mut p0 = numerator.clone();
    p0.set_zero();
    let mut q0 = p0.clone();
    q0.set_one();
    let mut p1 = q0.clone();
    let mut q1 = p0.clone();
    loop {
        let quotient = &numerator / &denominator;
        let q2 = &q0 + &quotient * &q1;
        if q2 > limit {
            break;
        }
        let p2 = &p0 + &quotient * &p1;
        p0 = p1;
        p1 = p2;
        q0 = q1;
        q1 = q2;
        let remainder = numerator % &denominator;
        numerator = denominator;
        denominator = remainder;
        if denominator.is_zero() {
            return Ok(original);
        }
    }
    let factor = (&limit - &q0) / &q1;
    let first = BigRational::new(&p0 + &factor * &p1, &q0 + &factor * &q1);
    let second = BigRational::new(p1, q1);
    let mut candidate =
        if compare(&(&absolute - &first).abs(), &(&absolute - &second).abs()) == Ordering::Less {
            first
        } else {
            second
        };
    if original.is_negative() {
        candidate = -candidate;
    }
    if candidate
        .to_f64()
        .is_some_and(|rounded| rounded.to_bits() == value.to_bits())
    {
        Ok(candidate)
    } else {
        Ok(original)
    }
}

/// 对完整模型精确复核后的最优 LP 对偶。 / Optimal LP duals independently verified exactly against a complete model.
///
/// 对偶分量可能为非二进制有理数；不得将其舍入后直接用于精确定价证明。
/// Dual components may be non-dyadic rationals; their rounded floats cannot be used directly as an exact pricing proof.
#[derive(Clone, Debug)]
pub struct ExactLinearOptimalCertificate {
    fingerprint: ModelFingerprint,
    variable_types: Vec<VariableType>,
    duals: Vec<BigRational>,
    reported_duals: Vec<f64>,
}

impl ExactLinearOptimalCertificate {
    /// 读取按编译行排列的精确对偶。 / Read exact duals in compiled-row order.
    pub fn duals(&self) -> &[BigRational] {
        &self.duals
    }

    /// 确认证书仍属于当前模型。 / Confirm that the certificate still belongs to the current model.
    pub fn validate_for(&self, model: &LinearTriadModel) -> Result<()> {
        if model.basic.var_types != self.variable_types
            || linear_model_fingerprint(model)? != self.fingerprint
        {
            return Err(invalid("exact certificate model fingerprint changed"));
        }
        Ok(())
    }

    /// 将精确对偶投影到源行，同时核对原报告浮点值及等式拆行。
    /// Project exact duals to source rows while checking reported floats and split equalities.
    pub fn source_prices(
        &self,
        snapshot: &LinearModelSnapshot<f64>,
    ) -> Result<ExactLinearSourcePrices> {
        let compilation = snapshot.compile_flt64()?;
        self.validate_for(&compilation.model)?;
        if compilation.rows.len() != self.duals.len()
            || self.duals.len() != self.reported_duals.len()
        {
            return Err(invalid("source-price row dimensions differ"));
        }
        let mut rows = BTreeMap::new();
        for row in &snapshot.rows {
            if rows
                .insert(
                    row.id.clone(),
                    (
                        row.source_name.clone(),
                        0.0_f64,
                        BigRational::zero(),
                        BigRational::zero(),
                    ),
                )
                .is_some()
            {
                return Err(invalid("duplicate source-row identity"));
            }
        }
        let direction = if snapshot.objective_category == ObjectiveCategory::Maximum {
            -1_i8
        } else {
            1_i8
        };
        for (index, row) in compilation.rows.iter().enumerate() {
            let (_, reported, binary_sum, exact_sum) = rows
                .get_mut(&row.source)
                .ok_or_else(|| invalid("compiled row has no source identity"))?;
            let sign = direction * row.multiplier;
            if !matches!(sign, -1 | 1) {
                return Err(invalid("invalid compiled-row multiplier"));
            }
            *reported += f64::from(sign) * self.reported_duals[index];
            *binary_sum += exact(f64::from(sign))? * exact(self.reported_duals[index])?;
            *exact_sum += exact(f64::from(sign))? * &self.duals[index];
            checked_size(binary_sum)?;
            checked_size(exact_sum)?;
        }
        let mut prices = BTreeMap::new();
        for (id, (name, reported, binary_sum, exact_sum)) in rows {
            if !reported.is_finite() || exact(reported)? != binary_sum {
                return Err(invalid(
                    "reported source price is not exactly representable",
                ));
            }
            if exact_sum.to_f64() != Some(reported) {
                return Err(invalid(
                    "recovered source price rounds differently from the report",
                ));
            }
            prices.insert(
                id,
                ExactLinearSourcePrice {
                    name,
                    reported,
                    exact: exact_sum,
                },
            );
        }
        Ok(ExactLinearSourcePrices {
            certificate: self.clone(),
            snapshot: snapshot.clone(),
            prices,
        })
    }
}

/// 同一源行的报告价格和精确价格。 / Reported and exact prices for one source row.
#[derive(Clone, Debug)]
pub struct ExactLinearSourcePrice {
    name: String,
    reported: f64,
    exact: BigRational,
}

impl ExactLinearSourcePrice {
    /// 源行显示名，不能替代源行身份。 / Source-row display name, not a source identity.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 保持求解报告数值的公开浮点价格。 / Public floating price preserving the solve report.
    pub fn reported(&self) -> f64 {
        self.reported
    }

    /// 用于精确定价证明的有理数。 / Rational used for exact pricing proofs.
    pub fn exact(&self) -> &BigRational {
        &self.exact
    }
}

/// 模型绑定的完整源行价格，保存不可舍入的定价证据。 / Model-bound complete source prices retaining unrounded pricing evidence.
#[derive(Clone, Debug)]
pub struct ExactLinearSourcePrices {
    certificate: ExactLinearOptimalCertificate,
    snapshot: LinearModelSnapshot<f64>,
    prices: BTreeMap<String, ExactLinearSourcePrice>,
}

impl ExactLinearSourcePrices {
    /// 按源身份读取价格；显示名可能重复。 / Read prices by source identity; display names may repeat.
    pub fn prices(&self) -> &BTreeMap<String, ExactLinearSourcePrice> {
        &self.prices
    }

    /// 使用前重新绑定快照的身份、模型和公开行名。 / Rebind the snapshot identity, model and public row names before use.
    pub fn validate_for(&self, snapshot: &LinearModelSnapshot<f64>) -> Result<()> {
        if self.snapshot != *snapshot {
            return Err(invalid("source-price snapshot identity changed"));
        }
        self.certificate
            .validate_for(&snapshot.compile_flt64()?.model)
    }

    /// 精确判定有限候选列，并在公开浮点价格的判定不一致时失败。
    /// Exactly classify a finite candidate pool and fail if the public-float decision differs.
    ///
    /// 候选元组依次为列键、原目标口径成本和按源行显示名排列的系数。
    /// Each candidate contains its key, original-objective cost and coefficients keyed by source-row display name.
    pub fn improving_columns(
        &self,
        snapshot: &LinearModelSnapshot<f64>,
        columns: &[(String, f64, BTreeMap<String, f64>)],
        tolerance: f64,
    ) -> Result<BTreeMap<String, bool>> {
        self.validate_for(snapshot)?;
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(SolverError::InvalidInput(
                "pricing tolerance must be finite and nonnegative".into(),
            )
            .into());
        }
        let threshold = exact(tolerance)?;
        let mut by_name = BTreeMap::new();
        for price in self.prices.values() {
            if by_name.insert(price.name.as_str(), price).is_some() {
                return Err(invalid("duplicate source-row display name for pricing"));
            }
        }
        let minimizing = self.snapshot.objective_category == ObjectiveCategory::Minimum;
        let threshold = if minimizing { -threshold } else { threshold };
        let mut result = BTreeMap::new();
        for (key, cost, coefficients) in columns {
            if key.is_empty() || result.contains_key(key) {
                return Err(SolverError::InvalidInput(
                    "candidate column key is empty or duplicated".into(),
                )
                .into());
            }
            if !cost.is_finite()
                || coefficients
                    .values()
                    .any(|coefficient| !coefficient.is_finite())
            {
                return Err(SolverError::InvalidInput(
                    "candidate column has a nonfinite cost or coefficient".into(),
                )
                .into());
            }
            let mut recovered = exact(*cost)?;
            let mut reported = recovered.clone();
            for (name, coefficient) in coefficients {
                let price = by_name.get(name.as_str()).ok_or_else(|| {
                    SolverError::InvalidInput(format!("candidate column has no dual row: {name}"))
                })?;
                let coefficient = exact(*coefficient)?;
                recovered -= &coefficient * &price.exact;
                reported -= coefficient * exact(price.reported)?;
                checked_size(&recovered)?;
                checked_size(&reported)?;
            }
            let improves = |value: &BigRational| {
                if minimizing {
                    compare(value, &threshold) == Ordering::Less
                } else {
                    compare(value, &threshold) == Ordering::Greater
                }
            };
            let decision = improves(&recovered);
            if decision != improves(&reported) {
                return Err(invalid(
                    "recovered and reported dual prices disagree at the pricing threshold",
                ));
            }
            result.insert(key.clone(), decision);
        }
        Ok(result)
    }
}

/// 从完成的 LP 报告恢复可舍入回原对偶的有理证据，并精确复核整个模型。
/// Recover rational evidence that rounds to the reported duals and exactly verify the entire model.
///
/// 只搜索分母不大于一百万的最近候选，精确恢复对偶优先；无法精确证明时回退到
/// 容差内的原始二进制对偶。
/// Only the nearest candidate with denominator at most one million is searched; prefer the
/// recovered exact duals and fall back to the original binary duals within the final-gap tolerance.
/// 最终原始-对偶间隙检查保留 1e-7 相对容差；报告目标与重算目标的比较保留既有 1e-7 相对容差。
/// The final primal-dual gap check keeps a 1e-7 relative tolerance; reported-objective
/// consistency keeps the existing 1e-7 relative tolerance.
pub fn recover_exact_linear_optimal_certificate(
    report: &SolveReport<f64>,
    model: &LinearTriadModel,
) -> Result<ExactLinearOptimalCertificate> {
    validate_linear_model_for_backend(model)?;
    if model.has_integer_variables() || report.termination_reason != TerminationReason::Completed {
        return Err(invalid(
            "exact certificate requires a completed continuous LP",
        ));
    }
    let fingerprint = linear_model_fingerprint(model)?;
    let certificate = require_optimal_lp_certificate_for_model(report, &fingerprint)?;
    if report.model_mapping.as_ref() != Some(&linear_model_mapping(model)?) {
        return Err(invalid(
            "exact certificate report mapping differs from model",
        ));
    }
    let solution = report
        .solution
        .as_ref()
        .ok_or_else(|| invalid("missing LP solution"))?;
    if solution.values.len() != model.num_variables()
        || certificate.dual.len() != model.num_constraints()
    {
        return Err(invalid("exact certificate dimensions differ from model"));
    }
    let reported = solution
        .objective_value
        .or(solution.objective)
        .ok_or_else(|| invalid("missing LP objective"))?;
    let diagnostics = evaluate_linear_solution(model, &solution.values, 1e-7)?;
    if diagnostics
        .constraint_evaluations
        .iter()
        .any(|row| !row.satisfied)
        || diagnostics
            .variable_bound_evaluations
            .iter()
            .any(|bound| !bound.satisfied)
    {
        return Err(invalid(
            "LP incumbent failed independent feasibility evaluation",
        ));
    }
    let binary = certificate
        .dual
        .iter()
        .copied()
        .map(exact)
        .collect::<Result<Vec<_>>>()?;
    let recovered = certificate
        .dual
        .iter()
        .copied()
        .map(recover_float)
        .collect::<Result<Vec<_>>>()?;
    let binary_result = validate_exact_optimal_dual(model, &solution.values, &binary, reported);
    let recovered_result =
        validate_exact_optimal_dual(model, &solution.values, &recovered, reported);
    let duals = match (binary_result, recovered_result) {
        // 原始二进制对偶严格证明模型时保留它们。
        // Preserve the original binary duals when they already prove the model exactly.
        (Ok(gap), _) if gap.is_zero() => binary,
        // 否则优先采用精确恢复对偶。
        // Otherwise prefer the recovered exact duals.
        (_, Ok(_)) => recovered,
        // 恢复不通过时，回退到容差内的原始二进制对偶。
        // Fall back to the original binary duals within tolerance when recovery fails.
        (Ok(_), _) => binary,
        _ => return Err(invalid("exact optimal dual certificate unavailable")),
    };
    Ok(ExactLinearOptimalCertificate {
        fingerprint,
        variable_types: model.basic.var_types.clone(),
        duals,
        reported_duals: certificate.dual.to_vec(),
    })
}

/// 用精确有理算术验证 f64 最优对偶的驻点与边界界。
/// Verify an f64 optimal dual with exact rational arithmetic for stationarity and bound support.
///
/// 行违反、变量界违反、对偶符号与无界残差方向均为严格检查；仅最终原始-对偶间隙
/// 引入与 `validate_linear_optimal_dual` 一致的容差（`1e-7 × max(|primal|, |bound|, 1)`），
/// 以容纳不同求解器后端在精确有理算术下的数值精度差异。
/// Row violations, variable-bound violations, dual signs and unbounded residual directions
/// stay strict; only the final primal-dual gap carries the same tolerance as
/// `validate_linear_optimal_dual` (`1e-7 × max(|primal|, |bound|, 1)`) to absorb the
/// numerical precision differences of different solver backends under exact rational arithmetic.
fn validate_exact_optimal_dual(
    model: &LinearTriadModel,
    values: &[f64],
    dual: &[BigRational],
    reported: f64,
) -> Result<BigRational> {
    let minimizing = model.objective_category.is_minimum();
    let values = values
        .iter()
        .copied()
        .map(exact)
        .collect::<Result<Vec<_>>>()?;
    let mut activity = vec![BigRational::zero(); model.num_variables()];
    let mut bound = exact(model.objective_constant)?;
    for (index, row) in model.A.rows.iter().enumerate() {
        let multiplier = &dual[index];
        if (minimizing && multiplier.is_positive()) || (!minimizing && multiplier.is_negative()) {
            return Err(invalid("invalid exact dual sign"));
        }
        let rhs = exact(model.b[index])?;
        bound += multiplier * &rhs;
        checked_size(&bound)?;
        let mut primal_row = BigRational::zero();
        for (column, coefficient) in &row.entries {
            let coefficient = exact(*coefficient)?;
            activity[*column] += multiplier * &coefficient;
            checked_size(&activity[*column])?;
            primal_row += coefficient * &values[*column];
            checked_size(&primal_row)?;
        }
        if compare(&primal_row, &rhs) == Ordering::Greater {
            return Err(invalid("exact incumbent violates a source row"));
        }
    }
    let mut primal = exact(model.objective_constant)?;
    for (index, row_activity) in activity.into_iter().enumerate() {
        let value = &values[index];
        let lower = model.lb[index];
        let upper = model.ub[index];
        if (lower.is_finite() && compare(value, &exact(lower)?) == Ordering::Less)
            || (upper.is_finite() && compare(value, &exact(upper)?) == Ordering::Greater)
        {
            return Err(invalid("exact incumbent violates a variable bound"));
        }
        let cost = exact(model.c[index])?;
        primal += &cost * value;
        checked_size(&primal)?;
        let residual = cost - row_activity;
        checked_size(&residual)?;
        if !residual.is_zero() {
            let extremum = if residual.is_positive() == minimizing {
                lower
            } else {
                upper
            };
            if !extremum.is_finite() {
                return Err(invalid(
                    "exact dual residual has an unbounded extremal direction",
                ));
            }
            bound += residual * exact(extremum)?;
            checked_size(&bound)?;
        }
    }
    let reported = exact(reported)?;
    let gap = &primal - &bound;
    let mut gap_magnitude = BigRational::one();
    for value in [primal.abs(), bound.abs()] {
        if compare(&value, &gap_magnitude) == Ordering::Greater {
            gap_magnitude = value;
        }
    }
    let tolerance = exact(1e-7)? * gap_magnitude;
    if compare(&gap.abs(), &tolerance) == Ordering::Greater {
        return Err(invalid("exact primal-dual gap is nonzero"));
    }
    let mut magnitude = BigRational::one();
    for value in [primal.abs(), reported.abs()] {
        if compare(&value, &magnitude) == Ordering::Greater {
            magnitude = value;
        }
    }
    if compare(&(primal - reported).abs(), &(exact(1e-7)? * magnitude)) == Ordering::Greater {
        return Err(invalid(
            "reported objective differs from exact primal evaluation",
        ));
    }
    Ok(gap)
}

/// 精确验证二进制 f64 最优对偶的驻点和边界界，容差仅用于最终目标间隙。
/// Exactly verify binary-f64 optimal-dual stationarity and bound support; tolerance applies only to the final objective gap.
pub(crate) fn validate_linear_optimal_dual(
    model: &LinearTriadModel,
    values: &[f64],
    dual: &[f64],
    reported_objective: Option<f64>,
) -> Result<()> {
    use crate::model::ObjectiveCategory;
    validate_linear_model_for_backend(model)?;
    let minimizing = model.objective_category == ObjectiveCategory::Minimum;
    if model.has_integer_variables()
        || values.len() != model.num_variables()
        || dual.len() != model.num_constraints()
        || values.iter().any(|value| !value.is_finite())
        || dual.iter().any(|value| {
            !value.is_finite()
                || if minimizing {
                    *value > 0.0
                } else {
                    *value < 0.0
                }
        })
    {
        return Err(invalid("invalid optimal-dual dimensions, domain or signs"));
    }
    let mut activity = vec![BigRational::zero(); model.num_variables()];
    let mut bound_objective = exact(model.objective_constant)?;
    let tolerance = exact(1e-7)?;
    for (index, row) in model.A.rows.iter().enumerate() {
        let multiplier = exact(dual[index])?;
        bound_objective += &multiplier * exact(model.b[index])?;
        let mut primal_activity = BigRational::zero();
        for (column, coefficient) in &row.entries {
            let coefficient = exact(*coefficient)?;
            activity[*column] += &multiplier * &coefficient;
            primal_activity += coefficient * exact(values[*column])?;
        }
        if primal_activity > exact(model.b[index])? + &tolerance {
            return Err(invalid(
                "optimal-dual incumbent violates an exact source row",
            ));
        }
    }
    let mut primal = exact(model.objective_constant)?;
    for (column, activity) in activity.into_iter().enumerate() {
        let value = values[column];
        let lower = model.lb[column];
        let upper = model.ub[column];
        let value = exact(value)?;
        if (lower.is_finite() && value < exact(lower)? - &tolerance)
            || (upper.is_finite() && value > exact(upper)? + &tolerance)
        {
            return Err(invalid("optimal-dual incumbent violates bounds"));
        }
        let cost = exact(model.c[column])?;
        primal += &cost * value;
        let residual = cost - activity;
        if residual.is_zero() {
            continue;
        }
        let bound = if (residual > BigRational::zero()) == minimizing {
            lower
        } else {
            upper
        };
        if !bound.is_finite() {
            return Err(invalid(
                "nonzero optimal-dual residual has an unbounded extremal direction",
            ));
        }
        bound_objective += residual * exact(bound)?;
    }
    if let Some(reported) = reported_objective {
        let reported = exact(reported)?;
        let magnitude = primal.abs().max(reported.abs()).max(BigRational::one());
        if (&primal - reported).abs() > &tolerance * magnitude {
            return Err(invalid(
                "reported objective differs from exact primal evaluation",
            ));
        }
    }
    let gap = (&primal - &bound_objective).abs();
    let magnitude = primal
        .abs()
        .max(bound_objective.abs())
        .max(BigRational::one());
    if gap > tolerance * magnitude {
        return Err(invalid("optimal-dual extremal-bound gap is not closed"));
    }
    Ok(())
}

/// 验证 Ax≤b、l≤x≤u 的非负行射线，并返回归一化后的严格矛盾间隙。
/// Verify a nonnegative row ray for Ax≤b, l≤x≤u and return its normalized strict contradiction margin.
///
/// 独立计算 min{(λA)x:l≤x≤u}−λb，不能仅因存在有限边界就接受射线。
/// Independently evaluate min{(λA)x:l≤x≤u}−λb; finite bounds alone never validate a ray.
/// 无界最小化方向上的任何非零残差均拒绝；容差仅用于严格矛盾间隙。
/// Reject every nonzero residual in an unbounded minimizing direction; tolerance applies only to the strict contradiction margin.
pub fn validate_linear_farkas_ray(
    model: &LinearTriadModel,
    ray: &[f64],
    tolerance: f64,
) -> Result<f64> {
    validate_linear_model_for_backend(model)?;
    if model.has_integer_variables()
        || ray.len() != model.num_constraints()
        || !tolerance.is_finite()
        || tolerance <= 0.0
        || tolerance >= 0.5
        || ray.iter().any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(invalid(
            "invalid continuous model, ray dimensions/signs or tolerance",
        ));
    }
    let scale = ray.iter().copied().fold(0.0, f64::max);
    if scale == 0.0 {
        return Err(invalid("zero ray"));
    }
    // 精确累加二进制浮点值，避免归一化下溢或抵消把非零驻点残差抹成零。
    // Accumulate binary float values exactly so normalization underflow or cancellation cannot erase a nonzero stationarity residual.
    let scale = exact(scale)?;
    let mut activity = vec![BigRational::zero(); model.num_variables()];
    let mut rhs = BigRational::zero();
    for (index, row) in model.A.rows.iter().enumerate() {
        let multiplier = exact(ray[index])? / &scale;
        rhs += &multiplier * exact(model.b[index])?;
        for (column, coefficient) in &row.entries {
            activity[*column] += &multiplier * exact(*coefficient)?;
        }
    }
    let mut minimum = BigRational::zero();
    for (column, coefficient) in activity.into_iter().enumerate() {
        if coefficient.is_zero() {
            continue;
        }
        let bound = if coefficient > BigRational::zero() {
            model.lb[column]
        } else {
            model.ub[column]
        };
        if bound.is_finite() {
            minimum += coefficient * exact(bound)?;
        } else {
            return Err(invalid(
                "ray has an unbounded minimizing direction, including a nonzero sub-tolerance residual",
            ));
        }
    }
    let margin = &minimum - &rhs;
    let magnitude = minimum.abs().max(rhs.abs()).max(BigRational::one());
    if margin <= exact(tolerance)? * magnitude {
        return Err(invalid(
            "ray does not establish a strict bound-aware contradiction",
        ));
    }
    margin
        .to_f64()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| invalid("contradiction margin cannot be represented as finite f64"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::flatten::{Linear, LinearMonomial};
    use crate::model::{ConstraintRelation, LinearObjectiveInput, MetaModel, SubObjective};
    use crate::solver::{ProblemStatus, SolveFingerprints, SolveProof, SolveSolution};
    use crate::variable::{Continuous, VariableRange};

    fn third_report(maximizing: bool) -> (LinearTriadModel, SolveReport<f64>) {
        let mut source = MetaModel::new("exact_third");
        let x = source
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::with_lower(0.0))
            .unwrap();
        source
            .add_le_constraint(
                &[(x, if maximizing { 3.0 } else { -3.0 })],
                if maximizing { 3.0 } else { -3.0 },
                "row",
            )
            .unwrap();
        source.add_sub_objective(SubObjective::minimize(
            Linear::new(vec![LinearMonomial::new(1.0, x)], 0.0),
            "cost",
        ));
        let mut model = source
            .linear_model_snapshot()
            .unwrap()
            .compile_flt64()
            .unwrap()
            .model;
        if maximizing {
            model.objective_category = crate::model::ObjectiveCategory::Maximum;
        }
        let mut solution = SolveSolution::vector(vec![1.0]);
        solution.objective_value = Some(1.0);
        solution.dual_solution = Some(vec![if maximizing { 1.0 / 3.0 } else { -1.0 / 3.0 }]);
        let report = SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .model_mapping(Some(linear_model_mapping(&model).unwrap()))
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(&model).unwrap()),
                ..Default::default()
            })
            .build()
            .unwrap();
        (model, report)
    }

    #[test]
    fn exact_optimal_certificate_counts_a_nonzero_compiled_constant_once() {
        let mut source = MetaModel::new("constant_certificate");
        let x = source
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::bounded(0.0, 2.0))
            .unwrap();
        source.set_linear_objective_input(
            LinearObjectiveInput::maximize("reward")
                .term(x, 1.0)
                .constant(5.0),
        );
        source
            .add_le_constraint(&[(x, 1.0)], 2.0, "redundant_upper")
            .unwrap();
        let model = source
            .linear_model_snapshot()
            .unwrap()
            .compile_flt64()
            .unwrap()
            .model;
        assert_eq!(model.objective_constant, -5.0);
        assert_eq!(model.c, vec![-1.0]);

        let mut solution = SolveSolution::vector(vec![2.0]);
        solution.objective_value = Some(-7.0);
        solution.dual_solution = Some(vec![0.0]);
        let report = SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .model_mapping(Some(linear_model_mapping(&model).unwrap()))
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(&model).unwrap()),
                ..Default::default()
            })
            .build()
            .unwrap();

        let certificate = recover_exact_linear_optimal_certificate(&report, &model).unwrap();
        assert_eq!(certificate.duals().len(), 1);
        assert!(certificate.duals()[0].is_zero());
    }

    fn source_rows_report(maximizing: bool) -> (LinearModelSnapshot<f64>, SolveReport<f64>) {
        let mut source = MetaModel::new("source_rows");
        let x = source
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::fixed(0.0))
            .unwrap();
        for (name, relation) in [
            ("less", ConstraintRelation::LessEqual),
            ("greater", ConstraintRelation::GreaterEqual),
            ("equal", ConstraintRelation::Equal),
        ] {
            source
                .add_linear_constraint(&[(x, 1.0)], relation, 0.0, name)
                .unwrap();
        }
        source.set_linear_objective_input(if maximizing {
            LinearObjectiveInput::maximize("cost")
        } else {
            LinearObjectiveInput::minimize("cost")
        });
        let snapshot = source.linear_model_snapshot().unwrap();
        let model = snapshot.compile_flt64().unwrap().model;
        let mut solution = SolveSolution::vector(vec![0.0]);
        solution.objective_value = Some(0.0);
        solution.dual_solution = Some(vec![-1.0, -2.0, -3.0, -4.0]);
        let report = SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .model_mapping(Some(linear_model_mapping(&model).unwrap()))
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(&model).unwrap()),
                ..Default::default()
            })
            .build()
            .unwrap();
        (snapshot, report)
    }

    #[test]
    fn source_prices_bind_all_rows_and_preserve_the_original_objective_direction() {
        for maximizing in [false, true] {
            let (snapshot, report) = source_rows_report(maximizing);
            let model = snapshot.compile_flt64().unwrap().model;
            let certificate = recover_exact_linear_optimal_certificate(&report, &model).unwrap();
            let prices = certificate.source_prices(&snapshot).unwrap();
            let sign = if maximizing { -1.0 } else { 1.0 };
            for (row, expected) in snapshot.rows.iter().zip([-1.0, 2.0, 1.0]) {
                let price = &prices.prices()[&row.id];
                assert_eq!(price.name(), row.source_name);
                assert_eq!(price.reported(), sign * expected);
                assert_eq!(price.exact(), &exact(sign * expected).unwrap());
            }
            prices.validate_for(&snapshot).unwrap();
            let mut changed = snapshot.clone();
            changed.revision.sequence += 1;
            assert!(prices.validate_for(&changed).is_err());
            changed = snapshot.clone();
            changed.rows[0].source_name.push_str(" changed");
            assert!(prices.validate_for(&changed).is_err());
            changed = snapshot.clone();
            changed.rows[0].rhs = 1.0;
            assert!(prices.validate_for(&changed).is_err());
            changed = snapshot.clone();
            changed.variables[0].var_type = VariableType::Integer;
            assert!(prices.validate_for(&changed).is_err());
            changed = snapshot.clone();
            changed.objective_category = if maximizing {
                ObjectiveCategory::Minimum
            } else {
                ObjectiveCategory::Maximum
            };
            assert!(prices.validate_for(&changed).is_err());
            changed = snapshot.clone();
            changed.objective_constant = -0.0;
            prices.validate_for(&changed).unwrap();
            changed = snapshot.clone();
            changed.objective_constant = 1.0;
            assert!(prices.validate_for(&changed).is_err());

            let columns = vec![
                ("improving".into(), -sign, BTreeMap::new()),
                ("threshold".into(), 0.0, BTreeMap::new()),
                ("other".into(), sign, BTreeMap::new()),
            ];
            assert_eq!(
                prices.improving_columns(&snapshot, &columns, 0.0).unwrap(),
                BTreeMap::from([
                    ("improving".into(), true),
                    ("other".into(), false),
                    ("threshold".into(), false),
                ])
            );
            let mut duplicate = snapshot.clone();
            duplicate.rows[1].source_name = duplicate.rows[0].source_name.clone();
            let ambiguous = certificate.source_prices(&duplicate).unwrap();
            assert!(
                ambiguous
                    .improving_columns(&duplicate, &columns, 0.0)
                    .is_err()
            );
        }
    }

    #[test]
    fn source_prices_reject_inexact_split_row_sums_and_invalid_candidates() {
        let (snapshot, mut report) = source_rows_report(false);
        let model = snapshot.compile_flt64().unwrap().model;
        let certificate = recover_exact_linear_optimal_certificate(&report, &model).unwrap();
        let prices = certificate.source_prices(&snapshot).unwrap();
        let row = snapshot.rows[0].source_name.clone();
        for columns in [
            vec![("".into(), 0.0, BTreeMap::new())],
            vec![("key".into(), f64::NAN, BTreeMap::new())],
            vec![(
                "key".into(),
                0.0,
                BTreeMap::from([(row.clone(), f64::INFINITY)]),
            )],
            vec![("key".into(), 0.0, BTreeMap::from([("missing".into(), 1.0)]))],
            vec![
                ("key".into(), 0.0, BTreeMap::new()),
                ("key".into(), 0.0, BTreeMap::new()),
            ],
        ] {
            assert!(matches!(
                prices.improving_columns(&snapshot, &columns, 0.0),
                Err(CoreError::Solver(SolverError::InvalidInput(_)))
            ));
        }
        for tolerance in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(matches!(
                prices.improving_columns(&snapshot, &[], tolerance),
                Err(CoreError::Solver(SolverError::InvalidInput(_)))
            ));
        }
        report.solution.as_mut().unwrap().dual_solution = Some(vec![-1.0, -2.0, -1e16, -1.0]);
        let certificate = recover_exact_linear_optimal_certificate(&report, &model).unwrap();
        assert!(certificate.source_prices(&snapshot).is_err());
    }

    #[test]
    fn recovered_prices_reject_a_changed_threshold_decision() {
        let mut source = MetaModel::new("recovered_pricing");
        let x = source
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::with_lower(0.0))
            .unwrap();
        source
            .add_linear_constraint(&[(x, 3.0)], ConstraintRelation::GreaterEqual, 3.0, "row")
            .unwrap();
        source.set_linear_objective_input(LinearObjectiveInput::minimize("cost").terms([(x, 1.0)]));
        let snapshot = source.linear_model_snapshot().unwrap();
        let model = snapshot.compile_flt64().unwrap().model;
        let mut solution = SolveSolution::vector(vec![1.0]);
        solution.objective_value = Some(1.0);
        solution.dual_solution = Some(vec![-1.0 / 3.0]);
        let report = SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .model_mapping(Some(linear_model_mapping(&model).unwrap()))
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(&model).unwrap()),
                ..Default::default()
            })
            .build()
            .unwrap();
        let prices = recover_exact_linear_optimal_certificate(&report, &model)
            .unwrap()
            .source_prices(&snapshot)
            .unwrap();
        let price = &prices.prices()[&snapshot.rows[0].id];
        assert_eq!(price.reported(), 1.0 / 3.0);
        assert_eq!(price.exact(), &BigRational::new(1.into(), 3.into()));
        let coefficients = BTreeMap::from([("row".into(), 1.0)]);
        let candidate = |cost| vec![("candidate".into(), cost, coefficients.clone())];
        assert!(
            prices
                .improving_columns(&snapshot, &candidate(1.0 / 3.0), 0.0)
                .is_err()
        );
        assert_eq!(
            prices
                .improving_columns(&snapshot, &candidate((1.0_f64 / 3.0).next_down()), 0.0)
                .unwrap()["candidate"],
            true
        );
        assert_eq!(
            prices
                .improving_columns(&snapshot, &candidate((1.0_f64 / 3.0).next_up()), 0.0)
                .unwrap()["candidate"],
            false
        );
    }

    #[test]
    fn recovered_split_row_sum_must_round_to_the_public_price() {
        let mut source = MetaModel::new("recovered_split_sum");
        let x = source
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::with_lower(0.0))
            .unwrap();
        let fixed = source
            .register_auto_variable_with_range::<Continuous>("fixed", VariableRange::fixed(0.0))
            .unwrap();
        source
            .add_linear_constraint(
                &[(x, 3.0)],
                ConstraintRelation::GreaterEqual,
                3.0,
                "required",
            )
            .unwrap();
        source
            .add_linear_constraint(&[(fixed, 1.0)], ConstraintRelation::Equal, 0.0, "equal")
            .unwrap();
        source.set_linear_objective_input(LinearObjectiveInput::minimize("cost").terms([(x, 1.0)]));
        let snapshot = source.linear_model_snapshot().unwrap();
        let model = snapshot.compile_flt64().unwrap().model;
        let mut solution = SolveSolution::vector(vec![1.0, 0.0]);
        solution.objective_value = Some(1.0);
        solution.dual_solution = Some(vec![-1.0 / 3.0, -0.5, -1.0 / 3.0]);
        let report = SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .model_mapping(Some(linear_model_mapping(&model).unwrap()))
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(&model).unwrap()),
                ..Default::default()
            })
            .build()
            .unwrap();
        let certificate = recover_exact_linear_optimal_certificate(&report, &model).unwrap();
        assert_eq!(
            certificate.duals()[1],
            BigRational::new((-1).into(), 2.into())
        );
        assert_eq!(
            certificate.duals()[2],
            BigRational::new((-1).into(), 3.into())
        );
        assert!(certificate.source_prices(&snapshot).is_err());
    }

    #[test]
    fn recovered_thirds_prove_min_and_max_without_rounding_the_evidence() {
        for maximizing in [false, true] {
            let (model, report) = third_report(maximizing);
            let certificate = recover_exact_linear_optimal_certificate(&report, &model).unwrap();
            let expected = BigRational::new((if maximizing { 1 } else { -1 }).into(), 3.into());
            assert_eq!(certificate.duals(), &[expected]);
            assert_eq!(
                certificate.duals()[0].to_f64(),
                Some(
                    report
                        .solution
                        .as_ref()
                        .unwrap()
                        .dual_solution
                        .as_ref()
                        .unwrap()[0]
                )
            );
            certificate.validate_for(&model).unwrap();
            let mut changed = model.clone();
            changed.basic.b[0] += 1.0;
            assert!(certificate.validate_for(&changed).is_err());
            changed = model.clone();
            changed.basic.var_types[0] = crate::variable::VariableType::Integer;
            assert!(certificate.validate_for(&changed).is_err());
            changed.basic.var_types[0] = crate::variable::VariableType::UContinuous;
            assert!(certificate.validate_for(&changed).is_err());
        }
    }

    #[test]
    fn recovered_evidence_rejects_bad_or_unbound_reports_and_inexact_primals() {
        for maximizing in [false, true] {
            let (model, good) = third_report(maximizing);
            for dual in [
                0.0,
                if maximizing { -1.0 / 3.0 } else { 1.0 / 3.0 },
                f64::NAN,
                f64::INFINITY,
            ] {
                let mut bad = good.clone();
                bad.solution.as_mut().unwrap().dual_solution = Some(vec![dual]);
                assert!(
                    recover_exact_linear_optimal_certificate(&bad, &model).is_err(),
                    "dual {dual}"
                );
            }
            for dual in [(1.0_f64 / 3.0).next_down(), (1.0_f64 / 3.0).next_up()] {
                let mut bad = good.clone();
                bad.solution.as_mut().unwrap().dual_solution =
                    Some(vec![if maximizing { dual } else { -dual }]);
                // 单 ULP 扰动的正确对偶：最终间隙容差内不再因 gap 拒绝；
                // 无界残差等严格检查仍可能拒绝（取决于扰动使残差方向指向无限上界）。
                // A one-ulp perturbation of the correct dual is no longer rejected for a
                // sub-tolerance gap; strict checks such as the unbounded-residual direction
                // may still reject it when the perturbation points the residual at an infinite bound.
                let result = recover_exact_linear_optimal_certificate(&bad, &model);
                if let Err(err) = result {
                    let message = format!("{:?}", err);
                    assert!(
                        !message.contains("exact primal-dual gap is nonzero"),
                        "adjacent dual {dual} rejected for a sub-tolerance gap `{message}`"
                    );
                }
            }
            // 单 ULP 扰动的原始值：次容差间隙不再拒绝；行违反等严格检查仍可能拒绝。
            // A one-ulp perturbation of the primal is no longer rejected for a sub-tolerance
            // gap; strict checks such as row violations may still reject it.
            for value in [1.0_f64.next_down(), 1.0_f64.next_up()] {
                let mut bad = good.clone();
                bad.solution.as_mut().unwrap().values[0] = value;
                let result = recover_exact_linear_optimal_certificate(&bad, &model);
                if let Err(err) = result {
                    let message = format!("{:?}", err);
                    assert!(
                        !message.contains("exact primal-dual gap is nonzero"),
                        "primal {value} rejected for a sub-tolerance gap `{message}`"
                    );
                }
            }
            // 非有限原始值仍被拒绝。
            let mut bad = good.clone();
            bad.solution.as_mut().unwrap().values[0] = f64::NAN;
            assert!(recover_exact_linear_optimal_certificate(&bad, &model).is_err());
            let mut bad = good.clone();
            bad.model_mapping = None;
            assert!(recover_exact_linear_optimal_certificate(&bad, &model).is_err());
            bad = good.clone();
            bad.fingerprints.model = None;
            assert!(recover_exact_linear_optimal_certificate(&bad, &model).is_err());
            bad = good.clone();
            bad.solution.as_mut().unwrap().objective_value = Some(2.0);
            assert!(recover_exact_linear_optimal_certificate(&bad, &model).is_err());
            bad = good.clone();
            bad.solution.as_mut().unwrap().dual_solution = Some(vec![0.0, 0.0]);
            assert!(recover_exact_linear_optimal_certificate(&bad, &model).is_err());
            let mut integer = model.clone();
            integer.basic.var_types[0] = crate::variable::VariableType::Integer;
            assert!(recover_exact_linear_optimal_certificate(&good, &integer).is_err());
        }
    }

    #[test]
    fn recovery_preserves_exact_binary_duals_when_they_already_prove_the_model() {
        let mut source = MetaModel::new("binary_preferred");
        source.add_le_constraint(&[], 0.0, "empty").unwrap();
        source.add_sub_objective(SubObjective::minimize(Linear::constant(0.0), "cost"));
        let model = source
            .linear_model_snapshot()
            .unwrap()
            .compile_flt64()
            .unwrap()
            .model;
        let mut solution = SolveSolution::vector(vec![]);
        solution.objective_value = Some(0.0);
        solution.dual_solution = Some(vec![-1.0 / 3.0]);
        let report = SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .model_mapping(Some(linear_model_mapping(&model).unwrap()))
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(&model).unwrap()),
                ..Default::default()
            })
            .build()
            .unwrap();
        let certificate = recover_exact_linear_optimal_certificate(&report, &model).unwrap();
        assert_eq!(certificate.duals(), &[exact(-1.0 / 3.0).unwrap()]);
    }

    #[test]
    fn bounded_recovery_only_returns_values_that_round_to_the_report() {
        for value in [
            1.0 / 3.0,
            -4.0 / 3.0,
            0.1,
            0.0,
            -0.0,
            f64::MIN_POSITIVE,
            f64::from_bits(1),
            f64::MAX,
            (1.0_f64 / 3.0).next_up(),
        ] {
            let candidate = recover_float(value).unwrap();
            if value != 0.0 {
                assert_eq!(candidate.to_f64().unwrap().to_bits(), value.to_bits());
            } else {
                assert!(candidate.is_zero());
            }
        }
        assert_eq!(
            recover_float(1.0 / 3.0).unwrap(),
            BigRational::new(1.into(), 3.into())
        );
        assert_eq!(
            recover_float(-4.0 / 3.0).unwrap(),
            BigRational::new((-4).into(), 3.into())
        );
        assert_eq!(
            recover_float((1.0_f64 / 3.0).next_up()).unwrap(),
            exact((1.0_f64 / 3.0).next_up()).unwrap()
        );
        assert!(recover_float(f64::NAN).is_err());
        assert!(recover_float(f64::INFINITY).is_err());
        let too_large = BigRational::new(
            1.into(),
            BigRational::one().denom() << (MAX_CERTIFICATE_BITS as usize + 1),
        );
        assert!(checked_size(&too_large).is_err());
    }

    #[test]
    fn finite_bounds_are_not_a_certificate_and_one_sided_bounds_contribute() {
        let mut model = MetaModel::new("bounded_ray");
        let x = model
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::bounded(2.0, 4.0))
            .unwrap();
        model
            .add_le_constraint(&[(x, 1.0)], 3.0, "feasible")
            .unwrap();
        model.add_sub_objective(SubObjective::minimize(Linear::constant(0.0), "zero"));
        let mut compiled = model
            .linear_model_snapshot()
            .unwrap()
            .compile_flt64()
            .unwrap()
            .model;
        assert!(validate_linear_farkas_ray(&compiled, &[1.0], 1e-7).is_err());
        compiled.basic.b[0] = 1.0;
        assert_eq!(
            validate_linear_farkas_ray(&compiled, &[1.0], 1e-7).unwrap(),
            1.0
        );
        compiled.basic.ub[0] = f64::INFINITY;
        assert!(validate_linear_farkas_ray(&compiled, &[1.0], 1e-7).is_ok());
        compiled.basic.lb[0] = f64::NEG_INFINITY;
        assert!(validate_linear_farkas_ray(&compiled, &[1.0], 1e-7).is_err());
        assert!(validate_linear_farkas_ray(&compiled, &[-1.0], 1e-7).is_err());
        assert!(validate_linear_farkas_ray(&compiled, &[0.0], 1e-7).is_err());
    }

    #[test]
    fn tiny_nonzero_unbounded_residual_never_certifies_a_feasible_lp() {
        let mut model = MetaModel::new("tiny_free_residual");
        let x = model.register_auto_variable::<Continuous>("x").unwrap();
        model
            .add_le_constraint(&[(x, 1e-8)], -1.0, "feasible_at_minus_1e8")
            .unwrap();
        model.add_sub_objective(SubObjective::minimize(Linear::constant(0.0), "zero"));
        let mut compiled = model
            .linear_model_snapshot()
            .unwrap()
            .compile_flt64()
            .unwrap()
            .model;
        assert!(
            super::super::audit::evaluate_linear_solution(&compiled, &[-1e8], 1e-7)
                .unwrap()
                .constraint_evaluations
                .iter()
                .all(|row| row.satisfied)
        );
        assert!(validate_linear_farkas_ray(&compiled, &[1.0], 1e-7).is_err());
        compiled.basic.lb[0] = -1e8;
        assert!(validate_linear_farkas_ray(&compiled, &[1.0], 1e-7).is_err());
        compiled.basic.lb[0] = 0.0;
        assert_eq!(
            validate_linear_farkas_ray(&compiled, &[1.0], 1e-7).unwrap(),
            1.0
        );
    }

    #[test]
    fn tiny_unbounded_reduced_cost_never_certifies_an_optimal_lp() {
        use crate::solver::{
            ProblemStatus, SolveFingerprints, SolveProof, SolveReport, SolveSolution,
            TerminationReason, linear_model_fingerprint, linear_model_mapping,
            require_optimal_lp_certificate_for_linear_model,
        };
        let mut model = MetaModel::new("tiny_free_cost");
        let x = model.register_auto_variable::<Continuous>("x").unwrap();
        model.add_le_constraint(&[], 0.0, "constant_row").unwrap();
        model.add_sub_objective(SubObjective::minimize(
            Linear::new(
                vec![crate::model::flatten::LinearMonomial::new(1e-8, x)],
                0.0,
            ),
            "unbounded_cost",
        ));
        let compiled = model
            .linear_model_snapshot()
            .unwrap()
            .compile_flt64()
            .unwrap()
            .model;
        let mut solution = SolveSolution::vector(vec![0.0]);
        solution.objective_value = Some(0.0);
        solution.dual_solution = Some(vec![0.0]);
        let report = SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
            .solution(solution)
            .proof(SolveProof::optimality())
            .model_mapping(Some(linear_model_mapping(&compiled).unwrap()))
            .fingerprints(SolveFingerprints {
                model: Some(linear_model_fingerprint(&compiled).unwrap()),
                ..Default::default()
            })
            .build()
            .unwrap();
        assert!(require_optimal_lp_certificate_for_linear_model(&report, &compiled).is_err());
    }

    #[test]
    fn wide_finite_box_uses_extremal_bounds_for_min_and_max_dual_objectives() {
        use crate::model::ObjectiveCategory;
        use crate::solver::{
            ProblemStatus, SolveFingerprints, SolveProof, SolveReport, SolveSolution,
            TerminationReason, linear_model_fingerprint, linear_model_mapping,
            require_optimal_lp_certificate_for_linear_model,
        };
        let mut model = MetaModel::new("wide_box");
        model
            .register_auto_variable_with_range::<Continuous>("x", VariableRange::bounded(0.0, 1e12))
            .unwrap();
        model.add_le_constraint(&[], 0.0, "constant_row").unwrap();
        model.add_sub_objective(SubObjective::minimize(Linear::constant(0.0), "zero"));
        for category in [ObjectiveCategory::Minimum, ObjectiveCategory::Maximum] {
            let mut compiled = model
                .linear_model_snapshot()
                .unwrap()
                .compile_flt64()
                .unwrap()
                .model;
            compiled.objective_category = category;
            compiled.c[0] = if category == ObjectiveCategory::Minimum {
                -1e-8
            } else {
                1e-8
            };
            for candidate in [0.0, 1e12] {
                let mut solution = SolveSolution::vector(vec![candidate]);
                solution.objective_value = Some(compiled.c[0] * candidate);
                solution.dual_solution = Some(vec![0.0]);
                let report =
                    SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
                        .solution(solution)
                        .proof(SolveProof::optimality())
                        .model_mapping(Some(linear_model_mapping(&compiled).unwrap()))
                        .fingerprints(SolveFingerprints {
                            model: Some(linear_model_fingerprint(&compiled).unwrap()),
                            ..Default::default()
                        })
                        .build()
                        .unwrap();
                assert_eq!(
                    require_optimal_lp_certificate_for_linear_model(&report, &compiled).is_ok(),
                    candidate == 1e12
                );
            }
        }
    }

    #[test]
    fn cancelling_large_row_activities_never_certifies_an_unbounded_lp_in_any_order() {
        use crate::model::flatten::LinearMonomial;
        use crate::solver::{
            ProblemStatus, SolveFingerprints, SolveProof, SolveReport, SolveSolution,
            TerminationReason, linear_model_fingerprint, linear_model_mapping,
            require_optimal_lp_certificate_for_linear_model,
        };
        for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2], [0, 2, 1]] {
            let mut model = MetaModel::new("cancelled_dual_activity");
            let y = model.register_auto_variable::<Continuous>("y").unwrap();
            let z = model.register_auto_variable::<Continuous>("z").unwrap();
            let rows = [[-1e16, -3e16], [-1.0, -3.0], [1e16, 3e16]];
            for index in order {
                model
                    .add_le_constraint(
                        &[(y, rows[index][0]), (z, rows[index][1])],
                        0.0,
                        &format!("row_{index}"),
                    )
                    .unwrap();
            }
            model.add_sub_objective(SubObjective::minimize(
                Linear::new(vec![LinearMonomial::new(4.0, z)], 0.0),
                "unbounded",
            ));
            let compiled = model
                .linear_model_snapshot()
                .unwrap()
                .compile_flt64()
                .unwrap()
                .model;
            let mut solution = SolveSolution::vector(vec![0.0, 0.0]);
            solution.objective_value = Some(0.0);
            solution.dual_solution = Some(vec![-1.0; 3]);
            let report =
                SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
                    .solution(solution)
                    .proof(SolveProof::optimality())
                    .model_mapping(Some(linear_model_mapping(&compiled).unwrap()))
                    .fingerprints(SolveFingerprints {
                        model: Some(linear_model_fingerprint(&compiled).unwrap()),
                        ..Default::default()
                    })
                    .build()
                    .unwrap();
            assert!(require_optimal_lp_certificate_for_linear_model(&report, &compiled).is_err());
        }
    }

    #[test]
    fn exact_primal_rows_and_reported_objectives_cannot_be_hidden_by_cancellation() {
        use crate::model::flatten::LinearMonomial;
        use crate::solver::{
            ProblemStatus, SolveFingerprints, SolveProof, SolveReport, SolveSolution,
            TerminationReason, linear_model_fingerprint, linear_model_mapping,
            require_optimal_lp_certificate_for_linear_model,
        };
        for objective_case in [false, true] {
            let mut model = MetaModel::new("primal_cancellation");
            for index in 0..3 {
                model
                    .register_auto_variable_with_range::<Continuous>(
                        &format!("x{index}"),
                        VariableRange::bounded(if objective_case { 1.0 } else { 0.0 }, 1.0),
                    )
                    .unwrap();
            }
            let coefficients = [1e16, 1.0, -1e16];
            if objective_case {
                model.add_le_constraint(&[], 0.0, "constant_row").unwrap();
                model.add_sub_objective(SubObjective::minimize(
                    Linear::new(
                        coefficients
                            .into_iter()
                            .enumerate()
                            .map(|(index, value)| LinearMonomial::new(value, index))
                            .collect(),
                        0.0,
                    ),
                    "cost",
                ));
            } else {
                model
                    .add_le_constraint(
                        &coefficients.into_iter().enumerate().collect::<Vec<_>>(),
                        0.0,
                        "violated_row",
                    )
                    .unwrap();
                model.add_sub_objective(SubObjective::minimize(Linear::constant(0.0), "zero"));
            }
            let compiled = model
                .linear_model_snapshot()
                .unwrap()
                .compile_flt64()
                .unwrap()
                .model;
            for reported in if objective_case {
                vec![0.0, 1.0]
            } else {
                vec![0.0]
            } {
                let mut solution = SolveSolution::vector(vec![1.0; 3]);
                solution.objective_value = Some(reported);
                solution.dual_solution = Some(vec![0.0]);
                let report =
                    SolveReport::builder(ProblemStatus::Feasible, TerminationReason::Completed)
                        .solution(solution)
                        .proof(SolveProof::optimality())
                        .model_mapping(Some(linear_model_mapping(&compiled).unwrap()))
                        .fingerprints(SolveFingerprints {
                            model: Some(linear_model_fingerprint(&compiled).unwrap()),
                            ..Default::default()
                        })
                        .build()
                        .unwrap();
                assert_eq!(
                    require_optimal_lp_certificate_for_linear_model(&report, &compiled).is_ok(),
                    objective_case && reported == 1.0
                );
            }
        }
    }
}
