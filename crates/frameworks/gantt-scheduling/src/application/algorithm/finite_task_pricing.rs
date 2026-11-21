//! 有限任务候选的公开浮点价格比较。 / Reported-float price comparison for finite task candidates.

use num_rational::BigRational;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

/// 有限任务候选定价失败。 / Failure when pricing finite task candidates.
#[derive(Debug, PartialEq, Eq)]
pub enum FiniteTaskPricingError {
    /// 容差不是有限非负数。 / Tolerance is not finite and nonnegative.
    InvalidTolerance,
    /// 候选键为空或重复。 / A candidate key is empty or duplicated.
    EmptyOrDuplicateKey,
    /// 候选系数所需的源行没有价格。 / A candidate coefficient has no corresponding source-row price.
    MissingDualRow(String),
    /// 参与计算的数值不是有限数。 / An operand used in the calculation is nonfinite.
    NonFiniteOperand,
}

fn exact(value: f64) -> Result<BigRational, FiniteTaskPricingError> {
    BigRational::from_float(value).ok_or(FiniteTaskPricingError::NonFiniteOperand)
}

/// 以二进制浮点值的精确有理表示判断最小化候选是否严格改善。
/// Classify minimizing candidates strictly using the exact rational values of the reported floats.
///
/// 该入口不校验证书，不能代替模型绑定的精确定价证明。
/// This entry point does not validate a certificate and cannot replace model-bound exact pricing evidence.
pub fn classify_finite_task_columns(
    columns: &[(String, f64, BTreeMap<String, f64>)],
    dual_values: &HashMap<String, f64>,
    tolerance: f64,
) -> Result<BTreeMap<String, bool>, FiniteTaskPricingError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(FiniteTaskPricingError::InvalidTolerance);
    }
    let threshold = -exact(tolerance)?;
    let mut result = BTreeMap::new();
    for (key, cost, coefficients) in columns {
        if key.is_empty() || result.contains_key(key) {
            return Err(FiniteTaskPricingError::EmptyOrDuplicateKey);
        }
        let mut reduced_cost = exact(*cost)?;
        for (row, coefficient) in coefficients {
            let dual = dual_values
                .get(row)
                .ok_or_else(|| FiniteTaskPricingError::MissingDualRow(row.clone()))?;
            reduced_cost -= exact(*coefficient)? * exact(*dual)?;
        }
        let comparison = (reduced_cost.numer() * threshold.denom())
            .cmp(&(threshold.numer() * reduced_cost.denom()));
        result.insert(key.clone(), comparison == Ordering::Less);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_threshold_and_sorted_keys() {
        let columns = vec![
            (
                "less".into(),
                0.5_f64.next_down(),
                BTreeMap::from([("row".into(), 1.0)]),
            ),
            ("equal".into(), 0.5, BTreeMap::from([("row".into(), 1.0)])),
            (
                "greater".into(),
                0.5_f64.next_up(),
                BTreeMap::from([("row".into(), 1.0)]),
            ),
        ];
        let decisions =
            classify_finite_task_columns(&columns, &HashMap::from([("row".into(), 1.0)]), 0.5)
                .unwrap();
        assert_eq!(
            decisions,
            BTreeMap::from([
                ("equal".into(), false),
                ("greater".into(), false),
                ("less".into(), true),
            ])
        );
    }

    #[test]
    fn preserves_validation_order() {
        let missing_and_nonfinite = vec![(
            "candidate".into(),
            0.0,
            BTreeMap::from([("z".into(), f64::NAN), ("a".into(), f64::INFINITY)]),
        )];
        assert_eq!(
            classify_finite_task_columns(&missing_and_nonfinite, &HashMap::new(), f64::NAN),
            Err(FiniteTaskPricingError::InvalidTolerance)
        );
        assert_eq!(
            classify_finite_task_columns(&missing_and_nonfinite, &HashMap::new(), 0.0),
            Err(FiniteTaskPricingError::MissingDualRow("a".into()))
        );
        let nonfinite_cost = vec![(
            "candidate".into(),
            f64::NAN,
            BTreeMap::from([("a".into(), 1.0)]),
        )];
        assert_eq!(
            classify_finite_task_columns(&nonfinite_cost, &HashMap::new(), 0.0),
            Err(FiniteTaskPricingError::NonFiniteOperand)
        );
        let duplicate = vec![
            ("c".into(), 0.0, BTreeMap::new()),
            ("c".into(), f64::NAN, BTreeMap::new()),
        ];
        assert_eq!(
            classify_finite_task_columns(&duplicate, &HashMap::new(), 0.0),
            Err(FiniteTaskPricingError::EmptyOrDuplicateKey)
        );
    }

    #[test]
    fn ignores_unused_nonfinite_duals() {
        let columns = vec![("candidate".into(), -1.0, BTreeMap::new())];
        let duals = HashMap::from([("unused".into(), f64::NAN)]);
        assert_eq!(
            classify_finite_task_columns(&columns, &duals, -0.0).unwrap(),
            BTreeMap::from([("candidate".into(), true)])
        );
    }
}
