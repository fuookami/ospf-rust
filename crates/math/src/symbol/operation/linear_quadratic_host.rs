//! 宿主线性/二次多项式求解协议。
//! Host linear and quadratic polynomial solving protocol.
//!
//! Rust 负责变量查找、系数归并、次数校验、退化分支、判别式和根顺序；宿主只提供
//! Python/外部对象的名称、映射、比较、算术、开方和错误协议。
//! Rust owns variable lookup, coefficient accumulation, degree validation, degenerate
//! branches, discriminant calculation, and root order; the host only supplies
//! Python/external object name, mapping, comparison, arithmetic, square-root, and error
//! protocols.

/// 线性/二次多项式系数。
/// Linear or quadratic polynomial coefficients.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearQuadraticCoefficients<Coefficient, Symbol> {
    /// 二次项系数。
    /// Quadratic coefficient.
    pub a: Coefficient,
    /// 一次项系数。
    /// Linear coefficient.
    pub b: Coefficient,
    /// 常数项。
    /// Constant coefficient.
    pub c: Coefficient,
    /// 目标符号。
    /// Target symbol.
    pub symbol: Symbol,
}

/// 线性/二次宿主求解错误。
/// Host linear-quadratic solving error.
#[derive(Debug)]
pub enum LinearQuadraticError<R>
where
    R: LinearQuadraticHostRuntime,
{
    /// 宿主协议失败。
    /// Host protocol failure.
    Host(R::Error),
    /// 变量不在多项式符号中。
    /// The variable is absent from the polynomial symbols.
    VariableNotFound,
    /// 发现三次或更高次项。
    /// A degree-three or higher term was found.
    DegreeOutOfRange(R::Power),
    /// 线性方程包含非零二次项。
    /// A linear equation contains a nonzero quadratic term.
    QuadraticTermNotAllowed,
}

/// 线性/二次多项式求解所需的宿主协议。
/// Host protocol required for linear and quadratic polynomial solving.
///
/// 所有对象保持宿主句柄。Rust 决定读取顺序和业务分支；宿主实现的协议只执行对象
/// 属性访问、比较、算术和开方。错误对象由适配层按公开异常合同映射。
/// All objects remain host handles. Rust decides read order and business branches; the
/// host protocol only executes object attribute access, comparison, arithmetic, and square
/// root. The adapter maps errors to the public exception contract.
pub trait LinearQuadraticHostRuntime {
    /// 多项式句柄。
    /// Polynomial handle.
    type Polynomial;
    /// 单项式句柄。
    /// Monomial handle.
    type Term;
    /// 符号-幂次映射句柄。
    /// Symbol-power mapping handle.
    type Powers;
    /// 符号句柄。
    /// Symbol handle.
    type Symbol;
    /// 幂次句柄。
    /// Power handle.
    type Power;
    /// 系数句柄。
    /// Coefficient handle.
    type Coefficient;
    /// 变量查询句柄。
    /// Variable query handle.
    type Variable;
    /// 宿主错误。
    /// Host error.
    type Error;

    /// 读取多项式的公开符号序列。
    /// Read the polynomial's public symbol sequence.
    fn polynomial_symbols(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Vec<Self::Symbol>, Self::Error>;

    /// 读取多项式的单项式序列。
    /// Read the polynomial's monomial sequence.
    fn polynomial_terms(
        &mut self,
        polynomial: &Self::Polynomial,
    ) -> Result<Vec<Self::Term>, Self::Error>;

    /// 判断符号是否匹配查询变量的名称或显示名称。
    /// Check whether a symbol matches the query by name or display name.
    fn symbol_matches_variable(
        &mut self,
        symbol: &Self::Symbol,
        variable: &Self::Variable,
    ) -> Result<bool, Self::Error>;

    /// 新建系数零值。
    /// Create a coefficient zero.
    fn zero_coefficient(&mut self) -> Result<Self::Coefficient, Self::Error>;

    /// 读取单项式的符号幂次映射。
    /// Read a term's symbol-power mapping.
    fn term_powers(&mut self, term: &Self::Term) -> Result<Self::Powers, Self::Error>;

    /// 读取目标符号幂次，缺失时返回既有零值。
    /// Read the target power, returning the established zero when absent.
    fn term_power_or_zero(
        &mut self,
        powers: &Self::Powers,
        symbol: &Self::Symbol,
    ) -> Result<Self::Power, Self::Error>;

    /// 读取单项式系数。
    /// Read a monomial coefficient.
    fn term_coefficient(&mut self, term: &Self::Term) -> Result<Self::Coefficient, Self::Error>;

    /// 判断幂次是否等于指定整数值。
    /// Check whether a power equals the specified integer value.
    fn power_equals_integer(
        &mut self,
        power: &Self::Power,
        value: i64,
    ) -> Result<bool, Self::Error>;

    /// 通过既有增强赋值协议累加系数。
    /// Accumulate coefficients through the established augmented-assignment protocol.
    fn accumulate_coefficient(
        &mut self,
        total: &Self::Coefficient,
        coefficient: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 判断系数是否非零。
    /// Check whether a coefficient is nonzero.
    fn coefficient_is_nonzero(
        &mut self,
        coefficient: &Self::Coefficient,
        zero: &Self::Coefficient,
    ) -> Result<bool, Self::Error>;

    /// 判断系数是否等于零。
    /// Check whether a coefficient equals zero.
    fn coefficient_is_zero(
        &mut self,
        coefficient: &Self::Coefficient,
        zero: &Self::Coefficient,
    ) -> Result<bool, Self::Error>;

    /// 判断系数是否严格小于零。
    /// Check whether a coefficient is strictly less than zero.
    fn coefficient_is_negative(
        &mut self,
        coefficient: &Self::Coefficient,
        zero: &Self::Coefficient,
    ) -> Result<bool, Self::Error>;

    /// 对系数取负。
    /// Negate a coefficient.
    fn negate_coefficient(
        &mut self,
        coefficient: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 按宿主加法协议相加。
    /// Add through the host addition protocol.
    fn add_coefficients(
        &mut self,
        left: &Self::Coefficient,
        right: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 按宿主减法协议相减。
    /// Subtract through the host subtraction protocol.
    fn subtract_coefficients(
        &mut self,
        left: &Self::Coefficient,
        right: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 按宿主乘法协议相乘。
    /// Multiply through the host multiplication protocol.
    fn multiply_coefficients(
        &mut self,
        left: &Self::Coefficient,
        right: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 按既有操作数顺序把系数乘以二。
    /// Multiply a coefficient by two in the established operand order.
    fn multiply_coefficient_by_two(
        &mut self,
        coefficient: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 按既有操作数顺序把系数乘以四。
    /// Multiply a coefficient by four in the established operand order.
    fn multiply_coefficient_by_four(
        &mut self,
        coefficient: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 按宿主真除法协议相除。
    /// Divide through the host true-division protocol.
    fn divide_coefficients(
        &mut self,
        numerator: &Self::Coefficient,
        denominator: &Self::Coefficient,
    ) -> Result<Self::Coefficient, Self::Error>;

    /// 通过宿主数值协议开平方。
    /// Take a square root through the host numeric protocol.
    fn square_root(&mut self, value: &Self::Coefficient) -> Result<Self::Coefficient, Self::Error>;
}

type HostResult<R, T> = Result<T, LinearQuadraticError<R>>;

/// 在多项式中查找变量对应的首个符号。
/// Find the first symbol matching a variable in a polynomial.
pub fn find_polynomial_symbol<R>(
    polynomial: &R::Polynomial,
    variable: &R::Variable,
    runtime: &mut R,
) -> HostResult<R, R::Symbol>
where
    R: LinearQuadraticHostRuntime,
{
    for symbol in runtime
        .polynomial_symbols(polynomial)
        .map_err(LinearQuadraticError::Host)?
    {
        if runtime
            .symbol_matches_variable(&symbol, variable)
            .map_err(LinearQuadraticError::Host)?
        {
            return Ok(symbol);
        }
    }
    Err(LinearQuadraticError::VariableNotFound)
}

/// 提取目标变量最多二次的系数。
/// Extract coefficients of at most degree two for the target variable.
pub fn extract_quadratic_coefficients<R>(
    polynomial: &R::Polynomial,
    variable: &R::Variable,
    runtime: &mut R,
) -> HostResult<R, LinearQuadraticCoefficients<R::Coefficient, R::Symbol>>
where
    R: LinearQuadraticHostRuntime,
{
    let symbol = find_polynomial_symbol(polynomial, variable, runtime)?;
    let mut a = runtime
        .zero_coefficient()
        .map_err(LinearQuadraticError::Host)?;
    let mut b = runtime
        .zero_coefficient()
        .map_err(LinearQuadraticError::Host)?;
    let mut c = runtime
        .zero_coefficient()
        .map_err(LinearQuadraticError::Host)?;

    for term in runtime
        .polynomial_terms(polynomial)
        .map_err(LinearQuadraticError::Host)?
    {
        let powers = runtime
            .term_powers(&term)
            .map_err(LinearQuadraticError::Host)?;
        let power = runtime
            .term_power_or_zero(&powers, &symbol)
            .map_err(LinearQuadraticError::Host)?;
        let coefficient = runtime
            .term_coefficient(&term)
            .map_err(LinearQuadraticError::Host)?;

        if runtime
            .power_equals_integer(&power, 0)
            .map_err(LinearQuadraticError::Host)?
        {
            c = runtime
                .accumulate_coefficient(&c, &coefficient)
                .map_err(LinearQuadraticError::Host)?;
        } else if runtime
            .power_equals_integer(&power, 1)
            .map_err(LinearQuadraticError::Host)?
        {
            b = runtime
                .accumulate_coefficient(&b, &coefficient)
                .map_err(LinearQuadraticError::Host)?;
        } else if runtime
            .power_equals_integer(&power, 2)
            .map_err(LinearQuadraticError::Host)?
        {
            a = runtime
                .accumulate_coefficient(&a, &coefficient)
                .map_err(LinearQuadraticError::Host)?;
        } else {
            return Err(LinearQuadraticError::DegreeOutOfRange(power));
        }
    }

    Ok(LinearQuadraticCoefficients { a, b, c, symbol })
}

/// 按既有退化合同求解线性方程 `a*x + b = 0`。
/// Solve the linear equation `a*x + b = 0` using the established degenerate contract.
pub fn solve_linear_polynomial<R>(
    polynomial: &R::Polynomial,
    variable: &R::Variable,
    runtime: &mut R,
) -> HostResult<R, Option<R::Coefficient>>
where
    R: LinearQuadraticHostRuntime,
{
    let coefficients = extract_quadratic_coefficients(polynomial, variable, runtime)?;
    let zero = runtime
        .zero_coefficient()
        .map_err(LinearQuadraticError::Host)?;
    if runtime
        .coefficient_is_nonzero(&coefficients.a, &zero)
        .map_err(LinearQuadraticError::Host)?
    {
        return Err(LinearQuadraticError::QuadraticTermNotAllowed);
    }
    if runtime
        .coefficient_is_zero(&coefficients.b, &zero)
        .map_err(LinearQuadraticError::Host)?
    {
        return Ok(None);
    }
    let negative_c = runtime
        .negate_coefficient(&coefficients.c)
        .map_err(LinearQuadraticError::Host)?;
    runtime
        .divide_coefficients(&negative_c, &coefficients.b)
        .map(Some)
        .map_err(LinearQuadraticError::Host)
}

/// 按既有退化合同与顺序求解二次方程。
/// Solve a quadratic equation using the established degenerate contract and root order.
pub fn solve_quadratic_polynomial<R>(
    polynomial: &R::Polynomial,
    variable: &R::Variable,
    runtime: &mut R,
) -> HostResult<R, Vec<R::Coefficient>>
where
    R: LinearQuadraticHostRuntime,
{
    let coefficients = extract_quadratic_coefficients(polynomial, variable, runtime)?;
    let zero = runtime
        .zero_coefficient()
        .map_err(LinearQuadraticError::Host)?;
    if runtime
        .coefficient_is_zero(&coefficients.a, &zero)
        .map_err(LinearQuadraticError::Host)?
    {
        if runtime
            .coefficient_is_zero(&coefficients.b, &zero)
            .map_err(LinearQuadraticError::Host)?
        {
            return Ok(Vec::new());
        }
        let negative_c = runtime
            .negate_coefficient(&coefficients.c)
            .map_err(LinearQuadraticError::Host)?;
        return Ok(vec![
            runtime
                .divide_coefficients(&negative_c, &coefficients.b)
                .map_err(LinearQuadraticError::Host)?,
        ]);
    }

    let discriminant = discriminant_value(&coefficients, runtime)?;
    if runtime
        .coefficient_is_negative(&discriminant, &zero)
        .map_err(LinearQuadraticError::Host)?
    {
        return Ok(Vec::new());
    }
    let negative_b = runtime
        .negate_coefficient(&coefficients.b)
        .map_err(LinearQuadraticError::Host)?;
    let two_a = runtime
        .multiply_coefficient_by_two(&coefficients.a)
        .map_err(LinearQuadraticError::Host)?;
    if runtime
        .coefficient_is_zero(&discriminant, &zero)
        .map_err(LinearQuadraticError::Host)?
    {
        return Ok(vec![
            runtime
                .divide_coefficients(&negative_b, &two_a)
                .map_err(LinearQuadraticError::Host)?,
        ]);
    }

    let sqrt_discriminant = runtime
        .square_root(&discriminant)
        .map_err(LinearQuadraticError::Host)?;
    let plus_numerator = runtime
        .add_coefficients(&negative_b, &sqrt_discriminant)
        .map_err(LinearQuadraticError::Host)?;
    let minus_numerator = runtime
        .subtract_coefficients(&negative_b, &sqrt_discriminant)
        .map_err(LinearQuadraticError::Host)?;
    let plus_root = runtime
        .divide_coefficients(&plus_numerator, &two_a)
        .map_err(LinearQuadraticError::Host)?;
    let minus_root = runtime
        .divide_coefficients(&minus_numerator, &two_a)
        .map_err(LinearQuadraticError::Host)?;
    Ok(vec![plus_root, minus_root])
}

/// 计算目标变量对应的二次判别式 `b^2 - 4ac`。
/// Compute the quadratic discriminant `b^2 - 4ac` for the target variable.
pub fn quadratic_discriminant<R>(
    polynomial: &R::Polynomial,
    variable: &R::Variable,
    runtime: &mut R,
) -> HostResult<R, R::Coefficient>
where
    R: LinearQuadraticHostRuntime,
{
    let coefficients = extract_quadratic_coefficients(polynomial, variable, runtime)?;
    discriminant_value(&coefficients, runtime)
}

fn discriminant_value<R>(
    coefficients: &LinearQuadraticCoefficients<R::Coefficient, R::Symbol>,
    runtime: &mut R,
) -> HostResult<R, R::Coefficient>
where
    R: LinearQuadraticHostRuntime,
{
    let b_squared = runtime
        .multiply_coefficients(&coefficients.b, &coefficients.b)
        .map_err(LinearQuadraticError::Host)?;
    let four_a = runtime
        .multiply_coefficient_by_four(&coefficients.a)
        .map_err(LinearQuadraticError::Host)?;
    let four_ac = runtime
        .multiply_coefficients(&four_a, &coefficients.c)
        .map_err(LinearQuadraticError::Host)?;
    runtime
        .subtract_coefficients(&b_squared, &four_ac)
        .map_err(LinearQuadraticError::Host)
}

#[cfg(test)]
mod tests {
    use super::{
        LinearQuadraticError, LinearQuadraticHostRuntime, extract_quadratic_coefficients,
        find_polynomial_symbol, quadratic_discriminant, solve_linear_polynomial,
        solve_quadratic_polynomial,
    };

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Symbol {
        name: String,
        display_name: String,
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Term {
        coefficient: f64,
        powers: Vec<(Symbol, i64)>,
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Polynomial {
        symbols: Vec<Symbol>,
        terms: Vec<Term>,
    }

    #[derive(Debug, Default)]
    struct Runtime {
        events: Vec<String>,
    }

    impl LinearQuadraticHostRuntime for Runtime {
        type Polynomial = Polynomial;
        type Term = Term;
        type Powers = Vec<(Symbol, i64)>;
        type Symbol = Symbol;
        type Power = i64;
        type Coefficient = f64;
        type Variable = String;
        type Error = &'static str;

        fn polynomial_symbols(
            &mut self,
            polynomial: &Polynomial,
        ) -> Result<Vec<Symbol>, Self::Error> {
            self.events.push("symbols".to_string());
            Ok(polynomial.symbols.clone())
        }

        fn polynomial_terms(&mut self, polynomial: &Polynomial) -> Result<Vec<Term>, Self::Error> {
            self.events.push("terms".to_string());
            Ok(polynomial.terms.clone())
        }

        fn symbol_matches_variable(
            &mut self,
            symbol: &Symbol,
            variable: &String,
        ) -> Result<bool, Self::Error> {
            self.events.push(format!("match:{variable}"));
            Ok(symbol.name == *variable || symbol.display_name == *variable)
        }

        fn zero_coefficient(&mut self) -> Result<f64, Self::Error> {
            self.events.push("zero-create".to_string());
            Ok(0.0)
        }

        fn term_powers(&mut self, term: &Term) -> Result<Vec<(Symbol, i64)>, Self::Error> {
            self.events.push("powers".to_string());
            Ok(term.powers.clone())
        }

        fn term_power_or_zero(
            &mut self,
            powers: &Vec<(Symbol, i64)>,
            symbol: &Symbol,
        ) -> Result<i64, Self::Error> {
            self.events.push("get-power".to_string());
            Ok(powers
                .iter()
                .find(|(candidate, _)| candidate == symbol)
                .map_or(0, |(_, power)| *power))
        }

        fn term_coefficient(&mut self, term: &Term) -> Result<f64, Self::Error> {
            self.events
                .push(format!("coefficient:{}", term.coefficient));
            Ok(term.coefficient)
        }

        fn power_equals_integer(&mut self, power: &i64, value: i64) -> Result<bool, Self::Error> {
            self.events.push(format!("power-eq:{power}:{value}"));
            Ok(*power == value)
        }

        fn accumulate_coefficient(
            &mut self,
            total: &f64,
            coefficient: &f64,
        ) -> Result<f64, Self::Error> {
            self.events.push(format!("iadd:{total}:{coefficient}"));
            Ok(total + coefficient)
        }

        fn coefficient_is_nonzero(
            &mut self,
            coefficient: &f64,
            zero: &f64,
        ) -> Result<bool, Self::Error> {
            self.events.push("ne-zero".to_string());
            Ok(coefficient != zero)
        }

        fn coefficient_is_zero(
            &mut self,
            coefficient: &f64,
            zero: &f64,
        ) -> Result<bool, Self::Error> {
            self.events.push("eq-zero".to_string());
            Ok(coefficient == zero)
        }

        fn coefficient_is_negative(
            &mut self,
            coefficient: &f64,
            zero: &f64,
        ) -> Result<bool, Self::Error> {
            self.events.push("lt-zero".to_string());
            Ok(coefficient < zero)
        }

        fn negate_coefficient(&mut self, coefficient: &f64) -> Result<f64, Self::Error> {
            self.events.push("neg".to_string());
            Ok(-coefficient)
        }

        fn add_coefficients(&mut self, left: &f64, right: &f64) -> Result<f64, Self::Error> {
            self.events.push("add".to_string());
            Ok(left + right)
        }

        fn subtract_coefficients(&mut self, left: &f64, right: &f64) -> Result<f64, Self::Error> {
            self.events.push("subtract".to_string());
            Ok(left - right)
        }

        fn multiply_coefficients(&mut self, left: &f64, right: &f64) -> Result<f64, Self::Error> {
            self.events.push("multiply".to_string());
            Ok(left * right)
        }

        fn multiply_coefficient_by_two(&mut self, coefficient: &f64) -> Result<f64, Self::Error> {
            self.events.push("multiply-two".to_string());
            Ok(2.0 * coefficient)
        }

        fn multiply_coefficient_by_four(&mut self, coefficient: &f64) -> Result<f64, Self::Error> {
            self.events.push("multiply-four".to_string());
            Ok(4.0 * coefficient)
        }

        fn divide_coefficients(
            &mut self,
            numerator: &f64,
            denominator: &f64,
        ) -> Result<f64, Self::Error> {
            self.events.push("divide".to_string());
            Ok(numerator / denominator)
        }

        fn square_root(&mut self, value: &f64) -> Result<f64, Self::Error> {
            self.events.push("sqrt".to_string());
            Ok(value.sqrt())
        }
    }

    fn symbol(name: &str, display_name: &str) -> Symbol {
        Symbol {
            name: name.to_string(),
            display_name: display_name.to_string(),
        }
    }

    fn quadratic(a: f64, b: f64, c: f64) -> Polynomial {
        let x = symbol("x", "x_2");
        let mut terms = Vec::new();
        if a != 0.0 {
            terms.push(Term {
                coefficient: a,
                powers: vec![(x.clone(), 2)],
            });
        }
        if b != 0.0 {
            terms.push(Term {
                coefficient: b,
                powers: vec![(x.clone(), 1)],
            });
        }
        if c != 0.0 {
            terms.push(Term {
                coefficient: c,
                powers: Vec::new(),
            });
        }
        Polynomial {
            symbols: vec![x],
            terms,
        }
    }

    #[test]
    fn finds_name_or_display_name_in_public_symbol_order() {
        let x = symbol("x", "x_2");
        let y = symbol("y", "target");
        let polynomial = Polynomial {
            symbols: vec![x, y.clone()],
            terms: Vec::new(),
        };
        let mut runtime = Runtime::default();

        let result =
            find_polynomial_symbol(&polynomial, &"target".to_string(), &mut runtime).unwrap();

        assert_eq!(result, y);
        assert_eq!(
            runtime.events,
            vec!["symbols", "match:target", "match:target"]
        );
    }

    #[test]
    fn missing_variable_returns_the_query_after_symbol_traversal() {
        let polynomial = Polynomial {
            symbols: vec![symbol("x", "x_2")],
            terms: Vec::new(),
        };
        let mut runtime = Runtime::default();

        let error =
            find_polynomial_symbol(&polynomial, &"missing".to_string(), &mut runtime).unwrap_err();

        assert!(matches!(error, LinearQuadraticError::VariableNotFound));
        assert_eq!(runtime.events, vec!["symbols", "match:missing"]);
    }

    #[test]
    fn extraction_preserves_term_and_protocol_order() {
        let x = symbol("x", "x_2");
        let polynomial = Polynomial {
            symbols: vec![x.clone()],
            terms: vec![
                Term {
                    coefficient: 2.0,
                    powers: vec![(x.clone(), 2)],
                },
                Term {
                    coefficient: 3.0,
                    powers: vec![(x.clone(), 2)],
                },
                Term {
                    coefficient: -5.0,
                    powers: vec![(x.clone(), 1)],
                },
                Term {
                    coefficient: 6.0,
                    powers: Vec::new(),
                },
            ],
        };
        let mut runtime = Runtime::default();

        let coefficients =
            extract_quadratic_coefficients(&polynomial, &"x_2".to_string(), &mut runtime).unwrap();

        assert_eq!(coefficients.a, 5.0);
        assert_eq!(coefficients.b, -5.0);
        assert_eq!(coefficients.c, 6.0);
        assert_eq!(
            runtime.events,
            vec![
                "symbols",
                "match:x_2",
                "zero-create",
                "zero-create",
                "zero-create",
                "terms",
                "powers",
                "get-power",
                "coefficient:2",
                "power-eq:2:0",
                "power-eq:2:1",
                "power-eq:2:2",
                "iadd:0:2",
                "powers",
                "get-power",
                "coefficient:3",
                "power-eq:2:0",
                "power-eq:2:1",
                "power-eq:2:2",
                "iadd:2:3",
                "powers",
                "get-power",
                "coefficient:-5",
                "power-eq:1:0",
                "power-eq:1:1",
                "iadd:0:-5",
                "powers",
                "get-power",
                "coefficient:6",
                "power-eq:0:0",
                "iadd:0:6",
            ]
        );
    }

    #[test]
    fn extraction_rejects_higher_degree_with_the_original_power_handle() {
        let x = symbol("x", "x_2");
        let polynomial = Polynomial {
            symbols: vec![x.clone()],
            terms: vec![Term {
                coefficient: 1.0,
                powers: vec![(x, 3)],
            }],
        };
        let mut runtime = Runtime::default();

        let error = extract_quadratic_coefficients(&polynomial, &"x".to_string(), &mut runtime)
            .unwrap_err();

        assert!(matches!(
            error,
            LinearQuadraticError::DegreeOutOfRange(power) if power == 3
        ));
    }

    #[test]
    fn linear_solver_preserves_solution_none_and_degree_error_branches() {
        let mut runtime = Runtime::default();
        assert_eq!(
            solve_linear_polynomial(&quadratic(0.0, 3.0, 6.0), &"x".to_string(), &mut runtime)
                .unwrap(),
            Some(-2.0)
        );

        let mut runtime = Runtime::default();
        assert_eq!(
            solve_linear_polynomial(&quadratic(0.0, 0.0, 5.0), &"x".to_string(), &mut runtime)
                .ok()
                .flatten(),
            None
        );
        assert!(runtime.events.contains(&"eq-zero".to_string()));

        let mut runtime = Runtime::default();
        let error =
            solve_linear_polynomial(&quadratic(1.0, 2.0, 3.0), &"x".to_string(), &mut runtime)
                .unwrap_err();
        assert!(matches!(
            error,
            LinearQuadraticError::QuadraticTermNotAllowed
        ));
    }

    #[test]
    fn quadratic_solver_preserves_root_order_and_degenerate_shapes() {
        let mut runtime = Runtime::default();
        assert_eq!(
            solve_quadratic_polynomial(&quadratic(1.0, -5.0, 6.0), &"x".to_string(), &mut runtime)
                .unwrap(),
            vec![3.0, 2.0]
        );

        let mut runtime = Runtime::default();
        assert_eq!(
            solve_quadratic_polynomial(&quadratic(0.0, 3.0, 6.0), &"x".to_string(), &mut runtime)
                .unwrap(),
            vec![-2.0]
        );

        let mut runtime = Runtime::default();
        assert!(
            solve_quadratic_polynomial(&quadratic(1.0, 0.0, 1.0), &"x".to_string(), &mut runtime)
                .unwrap()
                .is_empty()
        );

        let mut runtime = Runtime::default();
        assert_eq!(
            solve_quadratic_polynomial(&quadratic(1.0, -2.0, 1.0), &"x".to_string(), &mut runtime)
                .unwrap(),
            vec![1.0]
        );
    }

    #[test]
    fn discriminant_preserves_multiplication_and_creation_order() {
        let mut runtime = Runtime::default();

        let discriminant =
            quadratic_discriminant(&quadratic(1.0, -5.0, 6.0), &"x".to_string(), &mut runtime)
                .unwrap();

        assert_eq!(discriminant, 1.0);
        assert_eq!(
            runtime.events,
            vec![
                "symbols",
                "match:x",
                "zero-create",
                "zero-create",
                "zero-create",
                "terms",
                "powers",
                "get-power",
                "coefficient:1",
                "power-eq:2:0",
                "power-eq:2:1",
                "power-eq:2:2",
                "iadd:0:1",
                "powers",
                "get-power",
                "coefficient:-5",
                "power-eq:1:0",
                "power-eq:1:1",
                "iadd:0:-5",
                "powers",
                "get-power",
                "coefficient:6",
                "power-eq:0:0",
                "iadd:0:6",
                "multiply",
                "multiply-four",
                "multiply",
                "subtract",
            ]
        );
    }
}
