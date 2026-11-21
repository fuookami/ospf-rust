//! CSP1D 裸值材料模型 / Bare-value CSP1D material models
//!
//! 本模块承接 Python 公共材料模型的领域判断和整数数量算术。
//! This module owns domain predicates and integer-quantity arithmetic used by
//! the Python public material models.

use std::error::Error;
use std::fmt::{Display, Formatter};

use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use ospf_rust_framework::python_sort::{PythonSortable, python_list_sort};

/// 非负数量算术操作 / Non-negative quantity arithmetic operation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BareQuantityArithmeticOperation {
    /// 加法 / Addition
    Add,
    /// 减法 / Subtraction
    Subtract,
    /// 乘法 / Multiplication
    Multiply,
}

impl BareQuantityArithmeticOperation {
    /// 从公开操作名解析 / Parse a public operation name
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "add" => Some(Self::Add),
            "subtract" => Some(Self::Subtract),
            "multiply" => Some(Self::Multiply),
            _ => None,
        }
    }

    /// Python 公共错误消息中的运算符 / Operator in the Python public error message
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
        }
    }

    /// Python 公共错误消息中的中文名称 / Chinese operation name in the Python public error message
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::Add => "加法",
            Self::Subtract => "减法",
            Self::Multiply => "乘法",
        }
    }

    /// Python 公共错误消息中的英文名称 / English operation name in the Python public error message
    pub fn english_name(self) -> &'static str {
        match self {
            Self::Add => "Addition",
            Self::Subtract => "Subtraction",
            Self::Multiply => "Multiplication",
        }
    }
}

/// 数量算术错误 / Quantity arithmetic error
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BareQuantityArithmeticError {
    /// 未知操作 / Unknown operation
    UnknownOperation(String),
    /// 运算结果为负数 / The operation result is negative
    NegativeResult {
        /// 操作 / Operation
        operation: BareQuantityArithmeticOperation,
        /// 左操作数 / Left operand
        lhs: BigInt,
        /// 右操作数 / Right operand
        rhs: BigInt,
    },
}

impl Display for BareQuantityArithmeticError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownOperation(operation) => write!(
                formatter,
                "未知 CSP1D 数量算术操作 / Unknown CSP1D quantity arithmetic operation: {operation}"
            ),
            Self::NegativeResult {
                operation,
                lhs,
                rhs,
            } => write!(
                formatter,
                "{}结果为负数: {lhs} {} {rhs} / {} result is negative: {lhs} {} {rhs}",
                operation.chinese_name(),
                operation.symbol(),
                operation.english_name(),
                operation.symbol(),
            ),
        }
    }
}

impl Error for BareQuantityArithmeticError {}

/// 执行现有 Python 公共数量算术语义。 / Apply the existing Python public quantity-arithmetic semantics.
///
/// 输入使用任意精度整数；只有最终结果不得为负数，因此不会发生机器整数溢出。
/// Inputs use arbitrary-precision integers; only the final result must be
/// non-negative, so machine-integer overflow cannot occur.
pub fn apply_bare_quantity_arithmetic(
    operation: &str,
    lhs: BigInt,
    rhs: BigInt,
) -> Result<BigInt, BareQuantityArithmeticError> {
    let operation = BareQuantityArithmeticOperation::from_name(operation)
        .ok_or_else(|| BareQuantityArithmeticError::UnknownOperation(operation.into()))?;
    let result = match operation {
        BareQuantityArithmeticOperation::Add => &lhs + &rhs,
        BareQuantityArithmeticOperation::Subtract => &lhs - &rhs,
        BareQuantityArithmeticOperation::Multiply => &lhs * &rhs,
    };
    if result < BigInt::zero() {
        return Err(BareQuantityArithmeticError::NegativeResult {
            operation,
            lhs,
            rhs,
        });
    }
    Ok(result)
}

/// CSP1D 领域策略的裸值快照 / Bare-value snapshot of the CSP1D domain policy
#[derive(Debug, Clone, PartialEq)]
pub struct BareCsp1dDomainPolicy {
    /// 宽度比较容差 / Width comparison tolerance
    pub width_tolerance: f64,
    /// 最小余料宽度 / Minimum waste width
    pub min_waste_width: f64,
    /// 单方案最大产品种类 / Maximum product types per plan
    pub max_products_per_plan: BigInt,
    /// 单产品最大数量 / Maximum quantity per product
    pub max_quantity_per_product: BigInt,
    /// 是否允许零余料 / Whether zero waste is allowed
    pub allow_zero_waste: bool,
}

impl Default for BareCsp1dDomainPolicy {
    fn default() -> Self {
        Self {
            width_tolerance: 1e-6,
            min_waste_width: 1e-8,
            max_products_per_plan: BigInt::from(100),
            max_quantity_per_product: BigInt::from(1000),
            allow_zero_waste: true,
        }
    }
}

impl BareCsp1dDomainPolicy {
    /// 严格策略 / Strict policy
    pub fn strict() -> Self {
        Self {
            width_tolerance: 1e-9,
            min_waste_width: 1e-10,
            max_products_per_plan: BigInt::from(50),
            max_quantity_per_product: BigInt::from(500),
            allow_zero_waste: true,
        }
    }

    /// 宽松策略 / Relaxed policy
    pub fn relaxed() -> Self {
        Self {
            width_tolerance: 1e-4,
            min_waste_width: 1e-6,
            max_products_per_plan: BigInt::from(200),
            max_quantity_per_product: BigInt::from(2000),
            allow_zero_waste: true,
        }
    }

    /// 判断余料是否视为零 / Check whether waste is considered zero
    pub fn is_waste_zero(&self, waste: f64) -> bool {
        waste.abs() < self.min_waste_width
    }

    /// 判断两个宽度在容差内相等 / Check whether two widths are equal within tolerance
    pub fn is_width_equal(&self, lhs: f64, rhs: f64) -> bool {
        (lhs - rhs).abs() < self.width_tolerance
    }

    /// 验证产品数量 / Validate a product quantity
    pub fn validate_quantity(&self, quantity: &BigInt) -> bool {
        quantity > &BigInt::zero() && quantity <= &self.max_quantity_per_product
    }

    /// 验证产品种类数 / Validate a product-type count
    pub fn validate_product_count(&self, count: &BigInt) -> bool {
        count > &BigInt::zero() && count <= &self.max_products_per_plan
    }
}

/// 材料名称与宽度的裸值转换快照 / Bare-value material-name and width conversion snapshot
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BareDomainValueConversion {
    /// 宽度与索引对，保持材料排序 / Width-index pairs in material order
    pub width_to_index: Vec<(f64, BigInt)>,
    /// 名称与宽度对，保持材料排序 / Name-width pairs in material order
    pub name_to_width: Vec<(String, f64)>,
}

#[derive(Debug, Clone)]
struct MaterialWidthSortItem {
    width: f64,
    input_index: usize,
}

impl PythonSortable for MaterialWidthSortItem {
    fn python_less(&self, right: &Self) -> bool {
        self.width < right.width
    }
}

/// 按宽度返回 CPython 稳定排序后的原始下标。 /
/// Return original indices after a CPython-stable sort by width.
pub fn material_order_by_width(widths: &[f64]) -> Vec<usize> {
    let mut items = widths
        .iter()
        .copied()
        .enumerate()
        .map(|(input_index, width)| MaterialWidthSortItem { width, input_index })
        .collect::<Vec<_>>();
    python_list_sort(&mut items);
    items.into_iter().map(|item| item.input_index).collect()
}

/// 返回首个固定容差内匹配宽度的位置。 /
/// Return the position of the first width match within the fixed tolerance.
pub fn material_width_position(widths: &[f64], width: f64) -> Option<usize> {
    widths
        .iter()
        .position(|candidate| (candidate - width).abs() < 1e-8)
}

/// 返回有效材料索引的位置 / Return the position for a valid material index
pub fn material_name_position(length: usize, index: &BigInt) -> Option<usize> {
    if index < &BigInt::zero() {
        return None;
    }
    index.to_usize().filter(|position| *position < length)
}

/// 材料上下文或聚合是否为空。 /
/// Whether a material context or aggregation is empty.
pub fn material_registry_is_empty(
    material_count: usize,
    product_count: usize,
    machine_count: usize,
) -> bool {
    material_count == 0 && product_count == 0 && machine_count == 0
}

/// 汇总产品需求。 / Sum product demands.
///
/// 输入使用任意精度整数；结果保持 CPython `sum` 对精确整数的无界行为。
/// Inputs use arbitrary-precision integers, preserving the unbounded result of
/// CPython `sum` for exact integers.
pub fn total_product_demand(demands: &[BigInt]) -> BigInt {
    demands
        .iter()
        .cloned()
        .fold(BigInt::zero(), |total, demand| total + demand)
}

/// 向切割方案需求贡献总额加入精确整数数量。 /
/// Add an exact quantity to a cutting-plan demand contribution total.
pub fn cutting_plan_demand_add(total: BigInt, quantity: BigInt) -> BigInt {
    total + quantity
}

/// 判断切割方案需求贡献是否包含记录。 /
/// Whether a cutting-plan demand contribution contains any records.
pub fn cutting_plan_demand_has_contributions(contribution_count: usize) -> bool {
    contribution_count > 0
}

impl BareDomainValueConversion {
    /// 从材料宽度创建稳定排序快照 / Build a stably sorted snapshot from material widths
    pub fn from_materials(materials: &[(String, f64)]) -> Self {
        let order = material_order_by_width(
            &materials
                .iter()
                .map(|(_, width)| *width)
                .collect::<Vec<_>>(),
        );
        let name_to_width = order
            .into_iter()
            .map(|index| materials[index].clone())
            .collect::<Vec<_>>();
        let width_to_index = name_to_width
            .iter()
            .enumerate()
            .map(|(index, (_, width))| (*width, BigInt::from(index)))
            .collect();
        Self {
            width_to_index,
            name_to_width,
        }
    }

    /// 查询首个匹配材料名称的宽度 / Query the width for the first matching material name
    pub fn width_of(&self, name: &str) -> Option<f64> {
        self.name_to_width
            .iter()
            .find(|(candidate, _)| candidate == name)
            .map(|(_, width)| *width)
    }

    /// 查询首个固定容差内匹配宽度的索引 / Query the index of the first matching width
    pub fn index_of_width(&self, width: f64) -> Option<BigInt> {
        self.width_to_index
            .iter()
            .find(|(candidate, _)| (candidate - width).abs() < 1e-8)
            .map(|(_, index)| index.clone())
    }

    /// 查询有效索引对应的首个材料名称 / Query the material name for a valid index
    pub fn name_for_index(&self, index: &BigInt) -> Option<String> {
        material_name_position(self.name_to_width.len(), index)
            .map(|position| self.name_to_width[position].0.clone())
    }

    /// 转换器条目数 / Number of converter entries
    pub fn size(&self) -> usize {
        self.name_to_width.len()
    }

    /// 转换器是否为空 / Whether the converter is empty
    pub fn is_empty(&self) -> bool {
        self.name_to_width.is_empty()
    }

    /// 当前材料顺序中的全部宽度 / All widths in current material order
    pub fn sorted_widths(&self) -> Vec<f64> {
        self.width_to_index
            .iter()
            .map(|(width, _)| *width)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BareCsp1dDomainPolicy, BareDomainValueConversion, BareQuantityArithmeticError,
        BareQuantityArithmeticOperation, apply_bare_quantity_arithmetic, cutting_plan_demand_add,
        cutting_plan_demand_has_contributions, material_name_position, material_order_by_width,
        material_registry_is_empty, material_width_position, total_product_demand,
    };
    use num_bigint::BigInt;

    #[test]
    fn quantity_arithmetic_keeps_exact_nonnegative_integers() {
        let huge: BigInt = BigInt::from(1_u8) << 1024;
        assert_eq!(
            apply_bare_quantity_arithmetic("add", huge.clone(), BigInt::from(7)).unwrap(),
            &huge + BigInt::from(7)
        );
        assert_eq!(
            apply_bare_quantity_arithmetic("subtract", huge.clone(), huge.clone()).unwrap(),
            BigInt::from(0)
        );
        assert_eq!(
            apply_bare_quantity_arithmetic("multiply", -BigInt::from(3), -BigInt::from(5)).unwrap(),
            BigInt::from(15)
        );
    }

    #[test]
    fn quantity_arithmetic_rejects_each_negative_result_with_exact_message() {
        let cases = [
            (
                "add",
                BigInt::from(-10),
                BigInt::from(5),
                "加法结果为负数: -10 + 5 / Addition result is negative: -10 + 5",
            ),
            (
                "subtract",
                BigInt::from(3),
                BigInt::from(10),
                "减法结果为负数: 3 - 10 / Subtraction result is negative: 3 - 10",
            ),
            (
                "multiply",
                BigInt::from(-3),
                BigInt::from(5),
                "乘法结果为负数: -3 * 5 / Multiplication result is negative: -3 * 5",
            ),
        ];

        for (operation, lhs, rhs, message) in cases {
            let error = apply_bare_quantity_arithmetic(operation, lhs.clone(), rhs.clone())
                .expect_err("negative quantity result");
            assert_eq!(error.to_string(), message);
            assert!(matches!(
                error,
                BareQuantityArithmeticError::NegativeResult {
                    operation: expected,
                    lhs: actual_lhs,
                    rhs: actual_rhs,
                } if expected
                    == match operation {
                        "add" => BareQuantityArithmeticOperation::Add,
                        "subtract" => BareQuantityArithmeticOperation::Subtract,
                        "multiply" => BareQuantityArithmeticOperation::Multiply,
                        _ => unreachable!(),
                    }
                    && actual_lhs == lhs
                    && actual_rhs == rhs
            ));
        }
    }

    #[test]
    fn quantity_arithmetic_rejects_unknown_operations() {
        assert_eq!(
            apply_bare_quantity_arithmetic("divide", BigInt::from(1), BigInt::from(2)),
            Err(BareQuantityArithmeticError::UnknownOperation(
                "divide".into()
            ))
        );
    }

    #[test]
    fn policy_presets_match_public_python_values() {
        assert_eq!(
            BareCsp1dDomainPolicy::default(),
            BareCsp1dDomainPolicy {
                width_tolerance: 1e-6,
                min_waste_width: 1e-8,
                max_products_per_plan: BigInt::from(100),
                max_quantity_per_product: BigInt::from(1000),
                allow_zero_waste: true,
            }
        );
        assert_eq!(
            BareCsp1dDomainPolicy::strict(),
            BareCsp1dDomainPolicy {
                width_tolerance: 1e-9,
                min_waste_width: 1e-10,
                max_products_per_plan: BigInt::from(50),
                max_quantity_per_product: BigInt::from(500),
                allow_zero_waste: true,
            }
        );
        assert_eq!(
            BareCsp1dDomainPolicy::relaxed(),
            BareCsp1dDomainPolicy {
                width_tolerance: 1e-4,
                min_waste_width: 1e-6,
                max_products_per_plan: BigInt::from(200),
                max_quantity_per_product: BigInt::from(2000),
                allow_zero_waste: true,
            }
        );
    }

    #[test]
    fn policy_predicates_preserve_strict_boundaries_and_nan() {
        let policy = BareCsp1dDomainPolicy::default();
        assert!(policy.is_waste_zero(1e-9));
        assert!(!policy.is_waste_zero(-1e-8));
        assert!(!policy.is_waste_zero(f64::NAN));
        assert!(!policy.is_waste_zero(f64::INFINITY));
        assert!(policy.is_width_equal(1.0, 1.0 + 5e-7));
        assert!(!policy.is_width_equal(1.0, 1.0 + 2e-6));
        assert!(!policy.is_width_equal(f64::NAN, f64::NAN));
        assert!(policy.validate_quantity(&BigInt::from(1)));
        assert!(policy.validate_quantity(&BigInt::from(1000)));
        assert!(!policy.validate_quantity(&BigInt::from(0)));
        assert!(!policy.validate_quantity(&BigInt::from(-1)));
        assert!(!policy.validate_quantity(&BigInt::from(1001)));
        assert!(policy.validate_product_count(&BigInt::from(100)));
        assert!(!policy.validate_product_count(&BigInt::from(0)));
        assert!(!policy.validate_product_count(&(BigInt::from(1) << 1000)));
    }

    #[test]
    fn domain_value_conversion_matches_cpython_nan_order_and_stability() {
        assert_eq!(
            material_order_by_width(&[f64::NAN, 1.0, 0.0]),
            vec![2, 0, 1]
        );
        assert_eq!(
            material_order_by_width(&[f64::NAN, f64::NAN, 0.0]),
            vec![0, 1, 2]
        );
        assert_eq!(material_order_by_width(&[-0.0, 0.0, -0.0]), vec![0, 1, 2]);
        assert_eq!(
            material_order_by_width(&[f64::INFINITY, f64::NEG_INFINITY, 0.0]),
            vec![1, 2, 0]
        );
    }

    #[test]
    fn domain_value_conversion_keeps_first_match_and_strict_tolerance() {
        let conversion = BareDomainValueConversion::from_materials(&[
            ("same".into(), 100.0),
            ("other".into(), 200.0),
            ("same".into(), 50.0),
        ]);

        assert_eq!(conversion.width_of("same"), Some(50.0));
        assert_eq!(conversion.width_of("missing"), None);
        assert_eq!(
            conversion.index_of_width(50.0 + 1e-9),
            Some(BigInt::from(0))
        );
        assert_eq!(conversion.index_of_width(50.0 + 1e-8), None);
        assert_eq!(conversion.index_of_width(f64::NAN), None);
        assert_eq!(
            conversion.name_for_index(&BigInt::from(2)),
            Some("other".into())
        );
        assert_eq!(conversion.name_for_index(&BigInt::from(-1)), None);
        assert_eq!(conversion.name_for_index(&BigInt::from(3)), None);
        assert_eq!(conversion.size(), 3);
        assert!(!conversion.is_empty());
        assert_eq!(conversion.sorted_widths(), vec![50.0, 100.0, 200.0]);
    }

    #[test]
    fn domain_value_conversion_rejects_nonfinite_tolerance_matches() {
        assert_eq!(
            material_width_position(&[f64::INFINITY], f64::INFINITY),
            None
        );
        assert_eq!(material_width_position(&[f64::NAN], f64::NAN), None);
        assert_eq!(material_width_position(&[-0.0], 0.0), Some(0));
        assert_eq!(material_name_position(3, &(BigInt::from(1) << 1000)), None);
    }

    #[test]
    fn material_registry_is_empty_matches_the_public_collection_predicate() {
        assert!(material_registry_is_empty(0, 0, 0));
        assert!(!material_registry_is_empty(1, 0, 0));
        assert!(!material_registry_is_empty(0, 1, 0));
        assert!(!material_registry_is_empty(0, 0, 1));
    }

    #[test]
    fn total_product_demand_preserves_arbitrary_precision_and_order() {
        let demands = [
            BigInt::from(1_u8) << 1024,
            BigInt::from(-7),
            BigInt::from(3),
        ];
        assert_eq!(
            total_product_demand(&demands),
            (BigInt::from(1_u8) << 1024) - BigInt::from(4)
        );
        assert_eq!(total_product_demand(&[]), BigInt::from(0));
    }

    #[test]
    fn cutting_plan_demand_helpers_preserve_exact_quantities_and_empty_state() {
        let huge: BigInt = BigInt::from(1_u8) << 1024;
        assert_eq!(
            cutting_plan_demand_add(huge.clone(), BigInt::from(7)),
            huge + 7
        );
        assert!(cutting_plan_demand_has_contributions(1));
        assert!(!cutting_plan_demand_has_contributions(0));
    }
}
