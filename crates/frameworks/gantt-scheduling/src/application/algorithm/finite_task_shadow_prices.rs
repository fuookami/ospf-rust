//! 有限任务池的源行对偶提取。 / Source-row dual extraction for a finite task pool.

use std::collections::{BTreeMap, HashMap, HashSet};

use ospf_rust_framework::solver::column_generation_solver::LinearDualSolution;

use crate::domain::task_compilation::{
    BasicTaskCompilationContext, IterativeTaskCompilationContext,
};

/// 求解前已验证导出所需结构的快照。 / Pre-solve snapshot whose export structure was validated.
#[derive(Clone, Debug)]
pub struct FiniteTaskShadowSnapshot {
    /// 求解变量的原有顺序。 / Original solve-variable order.
    pub variables: Vec<String>,
    /// 源约束的原有顺序。 / Original source-constraint order.
    pub rows: Vec<String>,
    /// 原模型目标方向。 / Original objective direction.
    pub sense: String,
    /// 原模型目标常数。 / Original objective constant.
    pub constant: f64,
}

/// 价格提取失败，保留证书提供方的原始错误。 / Extraction failure retaining the provider's original error.
#[derive(Debug, PartialEq)]
pub enum FiniteTaskShadowError<E> {
    /// 当前源约束存在同名行。 / Current source rows contain duplicate names.
    DuplicateSource,
    /// 证书提供方失败。 / Certificate provider failed.
    Source(E),
    /// 原模型不是最小化目标。 / The original objective is not minimizing.
    Sense(String),
    /// 导出变量名重复。 / Exported variable name is duplicated.
    DuplicateVariable(String),
    /// 导出约束名重复。 / Exported constraint name is duplicated.
    DuplicateRow(String),
    /// 解向量长度不匹配。 / Solution-vector length differs from the variable count.
    ValueCount,
    /// 证书中的源行不在导出快照中。 / Certificate source rows are absent from the export.
    UnknownDualRows(Vec<String>),
}

/// 对偶向量与源约束行的对应错误。 / Errors relating dual values to source-constraint rows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskShadowRowError {
    /// 显式源索引重复。 / Explicit source indices are duplicated.
    DuplicateIndices,
    /// 源索引、行名与对偶值的数量不同。 / Index, row-name and dual-value counts differ.
    CountMismatch,
    /// 行名重复或未出现在源索引中。 / Row names are duplicated or absent from the source indices.
    InvalidNames,
}

/// 按显式行顺序关联对偶并提取任务价格；未指定行顺序时直接使用原索引。
/// Associate duals in explicit row order and extract task prices; without row names, use the original indices.
pub fn extract_task_shadow_prices_flt64(
    task_count: usize,
    dual_values: Vec<f64>,
    constraint_name_to_index: HashMap<String, usize>,
    row_names: Option<Vec<String>>,
) -> Result<BTreeMap<usize, f64>, TaskShadowRowError> {
    let indices = match row_names {
        Some(names) => {
            if constraint_name_to_index
                .values()
                .copied()
                .collect::<HashSet<_>>()
                .len()
                != constraint_name_to_index.len()
            {
                return Err(TaskShadowRowError::DuplicateIndices);
            }
            if constraint_name_to_index.len() != dual_values.len()
                || names.len() != dual_values.len()
            {
                return Err(TaskShadowRowError::CountMismatch);
            }
            let mut dense = HashMap::with_capacity(names.len());
            for (position, name) in names.into_iter().enumerate() {
                if !constraint_name_to_index.contains_key(&name)
                    || dense.insert(name, position).is_some()
                {
                    return Err(TaskShadowRowError::InvalidNames);
                }
            }
            dense
        }
        None => constraint_name_to_index,
    };
    Ok(task_prices_from_indices(task_count, dual_values, indices))
}

fn task_prices_from_indices(
    task_count: usize,
    dual_values: Vec<f64>,
    indices: HashMap<String, usize>,
) -> BTreeMap<usize, f64> {
    let context = BasicTaskCompilationContext::new(task_count, 0, false, false);
    context
        .extract_shadow_price(&LinearDualSolution::new(dual_values, vec![]), &indices)
        .into_iter()
        .collect()
}

/// 已读取的源行对偶及其对应的导出行顺序。 / Collected source duals and their export-row order.
#[derive(Clone, Debug)]
pub struct PreparedFiniteTaskShadowPrices {
    rows: Vec<String>,
    source_prices: Vec<(String, f64)>,
}

impl PreparedFiniteTaskShadowPrices {
    /// 返回导出行名，供宿主在未显式指定任务数时使用原有字符串协议推断。 / Export row names for host-compatible task-count inference when no count was supplied.
    pub fn row_names(&self) -> &[String] {
        &self.rows
    }

    /// 按原源约束顺序返回完整对偶。 / Return all duals in original source-constraint order.
    pub fn source_prices(&self) -> &[(String, f64)] {
        &self.source_prices
    }

    /// 校验源行均属于求解前快照。 / Validate that source rows belong to the pre-solve snapshot.
    pub fn validate_source_rows(&self) -> Result<(), Vec<String>> {
        let row_names: HashSet<&str> = self.rows.iter().map(String::as_str).collect();
        let mut unknown: Vec<String> = self
            .source_prices
            .iter()
            .filter(|(name, _)| !row_names.contains(name.as_str()))
            .map(|(name, _)| name.clone())
            .collect();
        unknown.sort();
        if unknown.is_empty() {
            Ok(())
        } else {
            Err(unknown)
        }
    }

    /// 使用任务编译上下文提取有序任务价格。 / Extract ordered task prices through the task-compilation context.
    pub fn task_prices(&self, task_count: usize) -> Result<Vec<(String, f64)>, Vec<String>> {
        self.validate_source_rows()?;
        let by_name: HashMap<&str, f64> = self
            .source_prices
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .collect();
        let mut indices = HashMap::with_capacity(self.rows.len());
        let mut values = Vec::with_capacity(self.rows.len());
        for (index, name) in self.rows.iter().enumerate() {
            indices.insert(name.clone(), index);
            values.push(by_name.get(name.as_str()).copied().unwrap_or(0.0));
        }
        Ok(task_prices_from_indices(task_count, values, indices)
            .into_iter()
            .map(|(index, price)| (format!("task_compilation_{index}"), price))
            .collect())
    }
}

/// 先读取当前源行证书，再按旧顺序检查求解前快照和解向量。 / Read current source certificates before validating the pre-solve snapshot and solution vector in their legacy order.
pub fn prepare_finite_task_shadow_prices<E>(
    snapshot: &FiniteTaskShadowSnapshot,
    source_rows: &[(String, String)],
    value_count: usize,
    mut source_price: impl FnMut(&str) -> Result<f64, E>,
) -> Result<PreparedFiniteTaskShadowPrices, FiniteTaskShadowError<E>> {
    let mut source_names = HashSet::with_capacity(source_rows.len());
    let mut source_prices = Vec::with_capacity(source_rows.len());
    for (identity, name) in source_rows {
        if !source_names.insert(name.as_str()) {
            return Err(FiniteTaskShadowError::DuplicateSource);
        }
        let value = source_price(identity).map_err(FiniteTaskShadowError::Source)?;
        source_prices.push((name.clone(), value));
    }

    if snapshot.sense != "minimize" {
        return Err(FiniteTaskShadowError::Sense(snapshot.sense.clone()));
    }
    let mut variables = HashSet::with_capacity(snapshot.variables.len());
    for name in &snapshot.variables {
        if !variables.insert(name.as_str()) {
            return Err(FiniteTaskShadowError::DuplicateVariable(name.clone()));
        }
    }
    let mut row_names = HashSet::with_capacity(snapshot.rows.len());
    for name in &snapshot.rows {
        if !row_names.insert(name.as_str()) {
            return Err(FiniteTaskShadowError::DuplicateRow(name.clone()));
        }
    }
    if value_count != snapshot.variables.len() {
        return Err(FiniteTaskShadowError::ValueCount);
    }
    Ok(PreparedFiniteTaskShadowPrices {
        rows: snapshot.rows.clone(),
        source_prices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_row_names_align_sparse_indices_to_dual_order() {
        let rows = HashMap::from([
            ("task_compilation_0".into(), 9),
            ("task_compilation_1".into(), 3),
        ]);
        assert_eq!(
            extract_task_shadow_prices_flt64(
                2,
                vec![20.0, 10.0],
                rows,
                Some(vec![
                    "task_compilation_1".into(),
                    "task_compilation_0".into()
                ]),
            ),
            Ok(BTreeMap::from([(0, 10.0), (1, 20.0)]))
        );
    }

    #[test]
    fn named_row_validation_keeps_error_order() {
        let duplicates = HashMap::from([("a".into(), 4), ("b".into(), 4)]);
        assert_eq!(
            extract_task_shadow_prices_flt64(0, vec![1.0], duplicates, Some(vec!["x".into()])),
            Err(TaskShadowRowError::DuplicateIndices)
        );
        let indices = HashMap::from([("a".into(), 4), ("b".into(), 7)]);
        assert_eq!(
            extract_task_shadow_prices_flt64(0, vec![1.0], indices.clone(), Some(vec!["x".into()])),
            Err(TaskShadowRowError::CountMismatch)
        );
        assert_eq!(
            extract_task_shadow_prices_flt64(
                0,
                vec![1.0, 2.0],
                indices,
                Some(vec!["a".into(), "x".into()]),
            ),
            Err(TaskShadowRowError::InvalidNames)
        );
    }

    #[test]
    fn unnamed_rows_preserve_shared_and_out_of_range_indices() {
        let rows = HashMap::from([
            ("task_compilation_0".into(), 0),
            ("task_compilation_1".into(), 0),
            ("task_compilation_2".into(), 3),
        ]);
        assert_eq!(
            extract_task_shadow_prices_flt64(3, vec![3.0], rows, None),
            Ok(BTreeMap::from([(0, 3.0), (1, 3.0)]))
        );
    }

    fn snapshot() -> FiniteTaskShadowSnapshot {
        FiniteTaskShadowSnapshot {
            variables: vec!["x".into(), "y".into()],
            rows: vec![
                "task_compilation_10".into(),
                "other".into(),
                "task_compilation_2".into(),
                "task_compilation_1".into(),
            ],
            sense: "minimize".into(),
            constant: 0.0,
        }
    }

    #[test]
    fn preserves_source_order_and_extracts_numeric_task_order() {
        let mut snapshot = snapshot();
        snapshot.constant = 7.5;
        let rows = vec![
            ("i10".into(), "task_compilation_10".into()),
            ("i1".into(), "task_compilation_1".into()),
            ("other".into(), "other".into()),
            ("i2".into(), "task_compilation_2".into()),
        ];
        let prepared = prepare_finite_task_shadow_prices(&snapshot, &rows, 2, |id| {
            Ok::<_, ()>(match id {
                "i10" => 10.0,
                "i1" => 1.0,
                "i2" => f64::EPSILON,
                _ => 3.0,
            })
        })
        .unwrap();
        assert_eq!(
            prepared.source_prices()[0],
            ("task_compilation_10".into(), 10.0)
        );
        assert_eq!(
            prepared.source_prices()[1],
            ("task_compilation_1".into(), 1.0)
        );
        assert_eq!(
            prepared.task_prices(11).unwrap(),
            vec![
                ("task_compilation_1".into(), 1.0),
                ("task_compilation_10".into(), 10.0)
            ]
        );
        assert_eq!(
            prepared.task_prices(2).unwrap(),
            vec![("task_compilation_1".into(), 1.0)]
        );
    }

    #[test]
    fn source_errors_and_duplicates_precede_snapshot_validation() {
        let mut invalid = snapshot();
        invalid.sense = "maximize".into();
        let rows = vec![("a".into(), "other".into()), ("b".into(), "other".into())];
        let mut calls = Vec::new();
        let duplicate = prepare_finite_task_shadow_prices(&invalid, &rows, 0, |id| {
            calls.push(id.to_owned());
            Ok::<_, &str>(1.0)
        });
        assert!(matches!(
            duplicate,
            Err(FiniteTaskShadowError::DuplicateSource)
        ));
        assert_eq!(calls, ["a"]);
        let source =
            prepare_finite_task_shadow_prices(&invalid, &rows, 0, |_| Err::<f64, _>("stale"));
        assert!(matches!(
            source,
            Err(FiniteTaskShadowError::Source("stale"))
        ));
    }

    #[test]
    fn snapshot_and_solution_checks_preserve_their_order() {
        let mut invalid = snapshot();
        invalid.sense = "maximize".into();
        invalid.variables.push("x".into());
        let check = |state: &FiniteTaskShadowSnapshot, count| {
            prepare_finite_task_shadow_prices(state, &[], count, |_| Ok::<_, ()>(0.0))
        };
        assert!(matches!(
            check(&invalid, 0),
            Err(FiniteTaskShadowError::Sense(_))
        ));
        invalid.sense = "minimize".into();
        assert!(matches!(
            check(&invalid, 0),
            Err(FiniteTaskShadowError::DuplicateVariable(_))
        ));
        invalid.variables.pop();
        assert!(matches!(
            check(&invalid, 0),
            Err(FiniteTaskShadowError::ValueCount)
        ));
    }

    #[test]
    fn missing_source_row_defaults_to_zero_but_unknown_rows_fail_sorted() {
        let prepared =
            prepare_finite_task_shadow_prices(&snapshot(), &[], 2, |_| Ok::<_, ()>(0.0)).unwrap();
        assert!(prepared.task_prices(11).unwrap().is_empty());
        let rows = vec![("z".into(), "z".into()), ("a".into(), "a".into())];
        let result =
            prepare_finite_task_shadow_prices(&snapshot(), &rows, 2, |_| Ok::<_, ()>(1.0)).unwrap();
        assert_eq!(
            result.validate_source_rows(),
            Err(vec!["a".into(), "z".into()])
        );
        assert_eq!(result.task_prices(11), Err(vec!["a".into(), "z".into()]));
    }
}
