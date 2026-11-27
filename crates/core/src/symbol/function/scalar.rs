//! 标量函数符号兼容求值 / Scalar function-symbol compatibility evaluation.
//!
//! 这些语义服务于 Python 公开函数符号 DTO，与完整模型函数类型的线性化生命周期分开。
//! These semantics serve the public Python function-symbol DTOs and stay separate from the
//! linearization lifecycle of full model function types.

use bigdecimal::{BigDecimal, RoundingMode};
use num_traits::{FromPrimitive, ToPrimitive};
use thiserror::Error;

const DEFAULT_DECIMAL_PRECISION: u64 = 28;

/// 标量函数兼容求值失败 / Scalar function compatibility-evaluation failure.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ScalarFunctionEvaluationError {
    /// 未注册的函数名称 / Unregistered function name.
    #[error("unknown scalar function `{0}`")]
    UnknownFunction(String),

    /// 参数个数不符合函数合同 / Parameter count does not match the function contract.
    #[error("scalar function `{function}` expected {expected} parameters, got {actual}")]
    InvalidParameterCount {
        /// 函数名称 / Function name.
        function: String,
        /// 期望参数数 / Expected parameter count.
        expected: usize,
        /// 实际参数数 / Actual parameter count.
        actual: usize,
    },

    /// 步进函数得到非有限比值 / A step function produced a non-finite ratio.
    #[error("scalar function `{function}` requires a finite step ratio, got {ratio}")]
    NonFiniteStepRatio {
        /// 函数名称 / Function name.
        function: String,
        /// 非有限比值 / Non-finite ratio.
        ratio: f64,
    },

    /// 小数位参数不是可表示的整数 / Decimal places are not a representable integer.
    #[error("scalar function `Rounding` requires an integer decimal count, got {0}")]
    InvalidDecimalCount(f64),

    /// 十进制上下文精度无效 / Decimal-context precision is invalid.
    #[error("decimal precision must be positive")]
    InvalidDecimalPrecision,

    /// 量化结果超过上下文精度 / Quantized result exceeds context precision.
    #[error("decimal quantization exceeds context precision")]
    DecimalPrecisionExceeded,

    /// 十进制量化失败 / Decimal quantization failed.
    #[error("decimal quantization failed for {0}")]
    DecimalQuantizationFailed(f64),

    /// 有限指数导致溢出 / A finite exponent overflowed.
    #[error("math range error")]
    MathRangeError,

    /// 三角函数输入非有限 / Trigonometric input is non-finite.
    #[error("expected a finite input, got {0}")]
    NonFiniteTrigonometricInput(f64),

    /// 舍入输入非有限 / Rounding input is non-finite.
    #[error("scalar function `Rounding` requires a finite input, got {0}")]
    NonFiniteRoundingInput(f64),
}

/// 使用 Python `decimal` 默认上下文精度求值标量函数。
/// Evaluate a scalar function with the default Python `decimal` context precision.
pub fn evaluate_scalar_function(
    function: &str,
    arguments: &[f64],
    parameters: &[f64],
) -> Result<f64, ScalarFunctionEvaluationError> {
    evaluate_scalar_function_with_decimal_precision(
        function,
        arguments,
        parameters,
        DEFAULT_DECIMAL_PRECISION,
    )
}

/// 使用调用方提供的十进制上下文精度求值标量函数。
/// Evaluate a scalar function with caller-provided decimal-context precision.
pub fn evaluate_scalar_function_with_decimal_precision(
    function: &str,
    arguments: &[f64],
    parameters: &[f64],
    decimal_precision: u64,
) -> Result<f64, ScalarFunctionEvaluationError> {
    if decimal_precision == 0 {
        return Err(ScalarFunctionEvaluationError::InvalidDecimalPrecision);
    }

    match function {
        "Abs" => {
            no_parameters(function, parameters)?;
            Ok(arguments.first().copied().unwrap_or(0.0).abs())
        }
        "And" => {
            no_parameters(function, parameters)?;
            Ok(f64::from(arguments.iter().all(|value| *value != 0.0)))
        }
        "BalanceTernaryzation" => {
            let [threshold] = parameters_array::<1>(function, parameters)?;
            Ok(match arguments.first().copied() {
                None => 0.0,
                Some(value) if value > threshold => 1.0,
                Some(value) if value < -threshold => -1.0,
                Some(_) => 0.0,
            })
        }
        "BigM" => {
            let [m_value] = parameters_array::<1>(function, parameters)?;
            Ok(match arguments.first().copied() {
                Some(value) if value != 0.0 => m_value,
                Some(_) | None => 0.0,
            })
        }
        "Binaryzation" => {
            let [threshold] = parameters_array::<1>(function, parameters)?;
            Ok(match arguments.first().copied() {
                Some(value) if value > threshold => 1.0,
                Some(_) | None => 0.0,
            })
        }
        "BivariateLinearPiecewise" => {
            let [slope_x, slope_y, intercept] = parameters_array::<3>(function, parameters)?;
            if arguments.len() < 2 {
                return Ok(0.0);
            }
            Ok(slope_x * arguments[0] + slope_y * arguments[1] + intercept)
        }
        "Ceiling" => {
            no_parameters(function, parameters)?;
            Ok(arguments.first().copied().unwrap_or(0.0).ceil())
        }
        "Cos" => {
            no_parameters(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            if value.is_infinite() {
                return Err(ScalarFunctionEvaluationError::NonFiniteTrigonometricInput(
                    value,
                ));
            }
            Ok(value.cos())
        }
        "First" => {
            no_parameters(function, parameters)?;
            Ok(arguments.first().copied().unwrap_or(0.0))
        }
        "Floor" => {
            no_parameters(function, parameters)?;
            Ok(arguments.first().copied().unwrap_or(0.0).floor())
        }
        "If" => {
            no_parameters(function, parameters)?;
            Ok(if arguments.len() < 3 {
                0.0
            } else if arguments[0] != 0.0 {
                arguments[1]
            } else {
                arguments[2]
            })
        }
        "IfIn" => {
            let [lower, upper] = parameters_array::<2>(function, parameters)?;
            Ok(match arguments.first().copied() {
                Some(value) if lower <= value && value <= upper => 1.0,
                Some(_) | None => 0.0,
            })
        }
        "IfThen" => {
            no_parameters(function, parameters)?;
            Ok(if arguments.len() < 2 {
                0.0
            } else if arguments[0] != 0.0 {
                arguments[1]
            } else {
                0.0
            })
        }
        "Imply" => {
            no_parameters(function, parameters)?;
            Ok(
                if arguments.len() < 2 || arguments[0] == 0.0 || arguments[1] != 0.0 {
                    1.0
                } else {
                    0.0
                },
            )
        }
        "InStepRange" => {
            let [step, lower, upper] = parameters_array::<3>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            if step == 0.0 || value < lower || value > upper {
                return Ok(0.0);
            }
            let remainder = python_float_mod(value - lower, step);
            Ok(f64::from(remainder.abs() < 1e-9))
        }
        "Inequality" => {
            let [rhs, tolerance] = parameters_array::<2>(function, parameters)?;
            Ok(match arguments.first().copied() {
                Some(value) if value <= rhs + tolerance => 1.0,
                Some(_) | None => 0.0,
            })
        }
        "Masking" => {
            let [mask_value] = parameters_array::<1>(function, parameters)?;
            Ok(match arguments.first().copied() {
                Some(value) if value != 0.0 => value,
                Some(_) | None => mask_value,
            })
        }
        "Max" => {
            no_parameters(function, parameters)?;
            Ok(python_max(arguments).unwrap_or(0.0))
        }
        "MinMax" => {
            let [lower_cap, upper_cap] = parameters_array::<2>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            Ok(python_max_pair(
                lower_cap,
                python_min_pair(value, upper_cap),
            ))
        }
        "Mod" => {
            let [divisor] = parameters_array::<1>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            if divisor == 0.0 {
                return Ok(0.0);
            }
            Ok(python_float_mod(value, divisor))
        }
        "OneOf" => {
            no_parameters(function, parameters)?;
            let count = arguments.iter().filter(|value| **value != 0.0).count();
            Ok(f64::from(count == 1))
        }
        "Product" => {
            no_parameters(function, parameters)?;
            Ok(arguments
                .iter()
                .copied()
                .fold(1.0, |product, value| product * value))
        }
        "QuadraticInStepRange" => {
            let [step, coeff] = parameters_array::<2>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            if step == 0.0 {
                return Ok(0.0);
            }
            let ratio = value / step;
            if !ratio.is_finite() {
                return Err(ScalarFunctionEvaluationError::NonFiniteStepRatio {
                    function: function.to_owned(),
                    ratio,
                });
            }
            let index = ratio.trunc();
            Ok(coeff * index * index)
        }
        "QuadraticLinear" => {
            let [quadratic_coeff, linear_coeff, intercept] =
                parameters_array::<3>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            Ok(quadratic_coeff * value * value + linear_coeff * value + intercept)
        }
        "QuadraticMaskingRange" => {
            let [lower, upper, coeff] = parameters_array::<3>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            if value < lower || value > upper {
                return Ok(0.0);
            }
            Ok(coeff * value * value)
        }
        "QuadraticMin" => {
            let [coeff] = parameters_array::<1>(function, parameters)?;
            let Some(first) = arguments.first() else {
                return Ok(0.0);
            };
            let mut minimum = coeff * *first * *first;
            for value in &arguments[1..] {
                let candidate = coeff * *value * *value;
                if candidate < minimum {
                    minimum = candidate;
                }
            }
            Ok(minimum)
        }
        "Rounding" => {
            let [decimals] = parameters_array::<1>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            if !value.is_finite() {
                return Err(ScalarFunctionEvaluationError::NonFiniteRoundingInput(value));
            }
            if decimals.fract() != 0.0 {
                return Err(ScalarFunctionEvaluationError::InvalidDecimalCount(decimals));
            }
            let scale = decimals as i64;
            // 锚定最短可往返十进制表示（等价 Python `repr(float)`），再按逢五远离零定点，
            // 使 1.005 得 1.01，而不是先浮点乘 100 得到 100.49999999999999。
            // Anchor on the shortest round-trip decimal representation (Python
            // `repr(float)`), then quantise half-away-from-zero, so 1.005 yields 1.01
            // instead of scaling into 100.49999999999999 through float multiplication.
            let text = format!("{}", value);
            let decimal = text
                .parse::<BigDecimal>()
                .map_err(|_| ScalarFunctionEvaluationError::DecimalQuantizationFailed(value))?;
            let rounded = decimal.with_scale_round(scale, RoundingMode::HalfUp);
            rounded
                .to_f64()
                .ok_or(ScalarFunctionEvaluationError::DecimalQuantizationFailed(value))
        }
        "SameAs" => {
            no_parameters(function, parameters)?;
            if arguments.len() < 2 {
                return Ok(1.0);
            }
            let left = arguments[0];
            let right = arguments[1];
            // 镜像 Python `math.isclose(rel_tol=1e-9, abs_tol=1e-12)`：完全相等（含同号无穷）
            // 判同，NaN 与异号无穷判异，有限值按相对/绝对容差比较，浮点噪点不误判为不同。
            // Mirror Python `math.isclose(rel_tol=1e-9, abs_tol=1e-12)`: exact equality
            // (including same-signed infinities) matches, NaN and opposite infinities differ,
            // and finite values compare against the relative/absolute tolerance so float
            // noise does not make equal values differ.
            if left == right {
                return Ok(1.0);
            }
            if left.is_nan()
                || right.is_nan()
                || left.is_infinite()
                || right.is_infinite()
            {
                return Ok(0.0);
            }
            let tolerance = (1e-9_f64 * left.abs().max(right.abs())).max(1e-12_f64);
            Ok(f64::from((left - right).abs() <= tolerance))
        }
        "SatisfiedAmount" => {
            no_parameters(function, parameters)?;
            Ok(arguments.iter().filter(|value| **value != 0.0).count() as f64)
        }
        "SatisfiedAmountInequality" => {
            let [rhs] = parameters_array::<1>(function, parameters)?;
            Ok(arguments.iter().filter(|value| **value <= rhs).count() as f64)
        }
        "Semi" => {
            let [lower, upper] = parameters_array::<2>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            if value == 0.0 {
                return Ok(0.0);
            }
            Ok(python_max_pair(lower, python_min_pair(value, upper)))
        }
        "Sigmoid" => {
            let [scale] = parameters_array::<1>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.5);
            };
            let exponent = -scale * value;
            let exponential = exponent.exp();
            if exponent.is_finite() && exponential.is_infinite() {
                return Err(ScalarFunctionEvaluationError::MathRangeError);
            }
            Ok(1.0 / (1.0 + exponential))
        }
        "Sin" => {
            no_parameters(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            if value.is_infinite() {
                return Err(ScalarFunctionEvaluationError::NonFiniteTrigonometricInput(
                    value,
                ));
            }
            Ok(value.sin())
        }
        "Slack" => {
            no_parameters(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            Ok(python_max_pair(0.0, value))
        }
        "SlackRange" => {
            let [lower, upper] = parameters_array::<2>(function, parameters)?;
            let Some(value) = arguments.first().copied() else {
                return Ok(0.0);
            };
            Ok(python_max_pair(0.0, value - lower) + python_max_pair(0.0, upper - value))
        }
        "UnivariateLinearPiecewise" => {
            let [slope, intercept] = parameters_array::<2>(function, parameters)?;
            Ok(match arguments.first().copied() {
                Some(value) => slope * value + intercept,
                None => intercept,
            })
        }
        _ => Err(ScalarFunctionEvaluationError::UnknownFunction(
            function.to_owned(),
        )),
    }
}

fn no_parameters(function: &str, parameters: &[f64]) -> Result<(), ScalarFunctionEvaluationError> {
    if parameters.is_empty() {
        Ok(())
    } else {
        Err(ScalarFunctionEvaluationError::InvalidParameterCount {
            function: function.to_owned(),
            expected: 0,
            actual: parameters.len(),
        })
    }
}

fn parameters_array<const N: usize>(
    function: &str,
    parameters: &[f64],
) -> Result<[f64; N], ScalarFunctionEvaluationError> {
    parameters
        .try_into()
        .map_err(|_| ScalarFunctionEvaluationError::InvalidParameterCount {
            function: function.to_owned(),
            expected: N,
            actual: parameters.len(),
        })
}

fn python_max(arguments: &[f64]) -> Option<f64> {
    let mut values = arguments.iter().copied();
    let mut maximum = values.next()?;
    for value in values {
        if value > maximum {
            maximum = value;
        }
    }
    Some(maximum)
}

fn python_min_pair(left: f64, right: f64) -> f64 {
    if right < left { right } else { left }
}

fn python_max_pair(left: f64, right: f64) -> f64 {
    if right > left { right } else { left }
}

fn python_float_mod(left: f64, right: f64) -> f64 {
    let remainder = left % right;
    if remainder.is_nan() {
        return remainder;
    }
    if remainder == 0.0 {
        return 0.0_f64.copysign(right);
    }
    if remainder.is_sign_negative() != right.is_sign_negative() {
        remainder + right
    } else {
        remainder
    }
}

