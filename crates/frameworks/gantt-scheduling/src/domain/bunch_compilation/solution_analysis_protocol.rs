//! 束编组解分析的宿主对象协议 / Host-object protocols for bunch-compilation analysis.
//!
//! 本模块负责保留旧 Python 对象的属性、迭代、映射、数值和全局名称协议；
//! 容量索引、需求汇总、可行性、利用率与质量决策全部由 Rust 执行。
//! This module preserves legacy Python attribute, iteration, mapping, numeric and
//! global-name protocols while Rust owns capacity indexing, demand aggregation,
//! feasibility, utilization and quality decisions.

use num_bigint::BigInt;

use crate::domain::task_compilation::context_model::ContextModelBackend;

/// 解分析所需的扩展宿主协议。
/// Extended host protocols required by solution analysis.
pub trait SolutionAnalysisBackend: ContextModelBackend {
    /// 读取字段，仅在字段缺失时使用宿主默认对象 / Read an attribute and use the host default only when it is absent.
    fn attr_or(
        &self,
        object: &Self::Object,
        name: &str,
        default: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主真值协议求值 / Evaluate a value using the host truth protocol.
    fn truth(&self, value: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主协议比较小于 / Compare less-than using the host protocol.
    fn less(&self, left: &Self::Object, right: &Self::Object) -> Result<bool, Self::Error>;
    /// 按宿主数值协议相减 / Subtract using the host numeric protocol.
    fn subtract(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 按宿主数值协议相除 / Divide using the host numeric protocol.
    fn divide(
        &self,
        left: &Self::Object,
        right: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    /// 创建宿主布尔值 / Create a host boolean.
    fn boolean(&self, value: bool) -> Result<Self::Object, Self::Error>;
}

fn mapping_set<B: SolutionAnalysisBackend>(
    backend: &B,
    mapping: &B::Object,
    key: &B::Object,
    value: &B::Object,
) -> Result<(), B::Error> {
    let method = backend.attr(mapping, "__setitem__")?;
    backend.call(&method, &[key.clone(), value.clone()], &[])?;
    Ok(())
}

fn mapping_get<B: SolutionAnalysisBackend>(
    backend: &B,
    mapping: &B::Object,
    key: &B::Object,
    default: &B::Object,
) -> Result<B::Object, B::Error> {
    let method = backend.attr(mapping, "get")?;
    backend.call(&method, &[key.clone(), default.clone()], &[])
}

fn mapping_get_required<B: SolutionAnalysisBackend>(
    backend: &B,
    mapping: &B::Object,
    key: &B::Object,
) -> Result<B::Object, B::Error> {
    let method = backend.attr(mapping, "get")?;
    backend.call(&method, std::slice::from_ref(key), &[])
}

fn mapping_setdefault<B: SolutionAnalysisBackend>(
    backend: &B,
    mapping: &B::Object,
    key: &B::Object,
    value: &B::Object,
) -> Result<B::Object, B::Error> {
    let method = backend.attr(mapping, "setdefault")?;
    backend.call(&method, &[key.clone(), value.clone()], &[])
}

fn append<B: SolutionAnalysisBackend>(
    backend: &B,
    sequence: &B::Object,
    value: &B::Object,
) -> Result<(), B::Error> {
    let method = backend.attr(sequence, "append")?;
    backend.call(&method, std::slice::from_ref(value), &[])?;
    Ok(())
}

struct BunchIndexes<O> {
    capacities: O,
    demands: O,
}

fn index_by_bunch<B: SolutionAnalysisBackend>(
    backend: &B,
    aggregation: &B::Object,
    zero: &B::Object,
) -> Result<BunchIndexes<B::Object>, B::Error> {
    let capacities_raw = backend.attr_or_none(aggregation, "capacities")?;
    let assignments_raw = backend.attr_or_none(aggregation, "assignments")?;
    let capacities = backend.mapping()?;
    let demands = backend.mapping()?;

    if backend.is_none(&capacities_raw) || backend.is_none(&assignments_raw) {
        let bunch_keys = backend.attr(aggregation, "bunch_keys")?;
        for bunch_key in backend.iter(&bunch_keys)? {
            let bunch_key = bunch_key?;
            let total_demand = backend.attr(aggregation, "total_demand_for_bunch")?;
            let demand = backend.call(&total_demand, std::slice::from_ref(&bunch_key), &[])?;
            mapping_set(backend, &demands, &bunch_key, &demand)?;

            let get_capacity = backend.attr(aggregation, "get_capacity")?;
            let capacity = backend.call(&get_capacity, std::slice::from_ref(&bunch_key), &[])?;
            if !backend.is_none(&capacity) {
                mapping_set(backend, &capacities, &bunch_key, &capacity)?;
            }
        }
        return Ok(BunchIndexes {
            capacities,
            demands,
        });
    }

    for capacity in backend.iter(&capacities_raw)? {
        let capacity = capacity?;
        let bunch_key = backend.attr_or_none(&capacity, "bunch_key")?;
        if !backend.is_none(&bunch_key) {
            mapping_setdefault(backend, &capacities, &bunch_key, &capacity)?;
        }
    }

    for assignment in backend.iter(&assignments_raw)? {
        let assignment = assignment?;
        let bunch_key = backend.attr_or_none(&assignment, "bunch_key")?;
        if backend.is_none(&bunch_key) {
            continue;
        }
        let amount = backend.attr_or(&assignment, "demand", zero)?;
        let previous = mapping_get(backend, &demands, &bunch_key, zero)?;
        let total = backend.add(&previous, &amount)?;
        mapping_set(backend, &demands, &bunch_key, &total)?;
    }

    Ok(BunchIndexes {
        capacities,
        demands,
    })
}

fn call_global<B: SolutionAnalysisBackend>(
    backend: &B,
    namespace: &B::Object,
    name: &str,
    values: &[B::Object],
) -> Result<B::Object, B::Error> {
    let callable = backend.global(namespace, name)?;
    backend.call(&callable, values, &[])
}

fn construct_quality<B: SolutionAnalysisBackend>(
    backend: &B,
    namespace: &B::Object,
    values: &[(&str, B::Object)],
) -> Result<B::Object, B::Error> {
    let constructor = backend.global(namespace, "SolutionQuality")?;
    backend.call(&constructor, &[], values)
}

/// 分析束编组解质量 / Analyze bunch-compilation solution quality.
pub fn analyze_quality<B: SolutionAnalysisBackend>(
    backend: &B,
    aggregation: &B::Object,
    tolerance: &B::Object,
    zero: &B::Object,
    one: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let bunch_keys = backend.attr(aggregation, "bunch_keys")?;
    if !backend.truth(&bunch_keys)? {
        return construct_quality(backend, namespace, &[]);
    }

    let indexes = index_by_bunch(backend, aggregation, zero)?;
    let utilizations = backend.list()?;
    let mut count = 0usize;
    for bunch_key in backend.iter(&bunch_keys)? {
        let bunch_key = bunch_key?;
        let demand = mapping_get(backend, &indexes.demands, &bunch_key, zero)?;
        append(backend, &utilizations, &demand)?;
        count += 1;
    }
    let utilizations = backend.tuple(
        backend
            .iter(&utilizations)?
            .collect::<Result<Vec<_>, _>>()?,
    )?;

    let total = call_global(
        backend,
        namespace,
        "sum",
        std::slice::from_ref(&utilizations),
    )?;
    let length = backend.integer(&BigInt::from(count))?;
    let average = backend.divide(&total, &length)?;
    let minimum = call_global(
        backend,
        namespace,
        "min",
        std::slice::from_ref(&utilizations),
    )?;
    let maximum = call_global(
        backend,
        namespace,
        "max",
        std::slice::from_ref(&utilizations),
    )?;
    let spread = backend.subtract(&maximum, &minimum)?;
    let denominator = call_global(
        backend,
        namespace,
        "max",
        &[average.clone(), tolerance.clone()],
    )?;
    let ratio = backend.divide(&spread, &denominator)?;
    let balance = backend.subtract(one, &ratio)?;
    let upper_clamped = call_global(backend, namespace, "min", &[one.clone(), balance])?;
    let balance = call_global(backend, namespace, "max", &[zero.clone(), upper_clamped])?;

    construct_quality(
        backend,
        namespace,
        &[
            ("total_bunches", backend.integer(&BigInt::from(count))?),
            ("average_utilization", average),
            ("min_utilization", minimum),
            ("max_utilization", maximum),
            ("balance_score", balance),
        ],
    )
}

fn construct_report<B: SolutionAnalysisBackend>(
    backend: &B,
    namespace: &B::Object,
    values: &[(&str, B::Object)],
) -> Result<B::Object, B::Error> {
    let constructor = backend.global(namespace, "FeasibilityReport")?;
    backend.call(&constructor, &[], values)
}

/// 检查束编组解的容量可行性 / Check capacity feasibility for a bunch solution.
pub fn check_feasibility<B: SolutionAnalysisBackend>(
    backend: &B,
    aggregation: &B::Object,
    tolerance: &B::Object,
    zero: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let indexes = index_by_bunch(backend, aggregation, zero)?;
    let bunch_keys = backend.attr(aggregation, "bunch_keys")?;
    let overloaded = backend.list()?;
    let mut capacity_violations = 0usize;
    let mut demand_violations = 0usize;

    for bunch_key in backend.iter(&bunch_keys)? {
        let bunch_key = bunch_key?;
        let capacity = mapping_get_required(backend, &indexes.capacities, &bunch_key)?;
        if backend.is_none(&capacity) {
            continue;
        }
        let demand = mapping_get(backend, &indexes.demands, &bunch_key, zero)?;

        let maximum = backend.attr(&capacity, "max_capacity")?;
        let threshold = backend.add(&maximum, tolerance)?;
        if backend.greater(&demand, &threshold)? {
            capacity_violations += 1;
            append(backend, &overloaded, &bunch_key)?;
        }

        let remaining = backend.attr(&capacity, "remaining_capacity")?;
        let threshold = backend.add(&remaining, tolerance)?;
        if backend.greater(&demand, &threshold)? {
            demand_violations += 1;
        }
    }

    let overloaded = backend.tuple(backend.iter(&overloaded)?.collect::<Result<Vec<_>, _>>()?)?;
    construct_report(
        backend,
        namespace,
        &[
            (
                "is_feasible",
                backend.boolean(capacity_violations == 0 && demand_violations == 0)?,
            ),
            (
                "capacity_violations",
                backend.integer(&BigInt::from(capacity_violations))?,
            ),
            (
                "demand_violations",
                backend.integer(&BigInt::from(demand_violations))?,
            ),
            ("overloaded_bunches", overloaded),
        ],
    )
}

/// 计算每个束编组的利用率 / Compute utilization for every bunch.
pub fn compute_utilization<B: SolutionAnalysisBackend>(
    backend: &B,
    aggregation: &B::Object,
    zero: &B::Object,
    one: &B::Object,
    namespace: &B::Object,
) -> Result<B::Object, B::Error> {
    let result = backend.mapping()?;
    let indexes = index_by_bunch(backend, aggregation, zero)?;
    let bunch_keys = backend.attr(aggregation, "bunch_keys")?;

    for bunch_key in backend.iter(&bunch_keys)? {
        let bunch_key = bunch_key?;
        let capacity = mapping_get_required(backend, &indexes.capacities, &bunch_key)?;
        let utilization = if backend.is_none(&capacity) {
            zero.clone()
        } else {
            let maximum = backend.attr(&capacity, "max_capacity")?;
            if backend.greater(&maximum, zero)? {
                let demand = mapping_get(backend, &indexes.demands, &bunch_key, zero)?;
                let quotient = backend.divide(&demand, &maximum)?;
                call_global(backend, namespace, "min", &[one.clone(), quotient])?
            } else {
                zero.clone()
            }
        };
        mapping_set(backend, &result, &bunch_key, &utilization)?;
    }
    Ok(result)
}
