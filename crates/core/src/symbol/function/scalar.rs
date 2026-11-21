//! 标量函数符号兼容求值 / Scalar function-symbol compatibility evaluation.
//!
//! 这些语义服务于 Python 公开函数符号 DTO，与完整模型函数类型的线性化生命周期分开。
//! These semantics serve the public Python function-symbol DTOs and stay separate from the
//! linearization lifecycle of full model function types.

use std::str::FromStr;

use bigdecimal::{BigDecimal, RoundingMode};
use num_traits::ToPrimitive;
use thiserror::Error;

const DEFAULT_DECIMAL_PRECISION: u64 = 28;
const IS_CLOSE_REL_TOL: f64 = 1e-9;
const IS_CLOSE_ABS_TOL: f64 = 1e-12;
const NEAR_INTEGER_REL_TOL: f64 = 1e-9;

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
            Ok(f64::from(is_near_integer(
                function,
                (value - lower) / step,
            )?))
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
            let index = step_index(function, value / step)?;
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
            if !decimals.is_finite() || decimals.fract() != 0.0 {
                return Err(ScalarFunctionEvaluationError::InvalidDecimalCount(decimals));
            }
            if decimals < i64::MIN as f64 || decimals > i64::MAX as f64 {
                return Err(ScalarFunctionEvaluationError::InvalidDecimalCount(decimals));
            }
            round_decimal_half_up(value, decimals as i64, decimal_precision)
        }
        "SameAs" => {
            no_parameters(function, parameters)?;
            if arguments.len() < 2 {
                return Ok(1.0);
            }
            Ok(f64::from(python_isclose(arguments[0], arguments[1])))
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

fn python_isclose(left: f64, right: f64) -> bool {
    if left == right {
        return true;
    }
    if !left.is_finite() || !right.is_finite() {
        return false;
    }
    let difference = (left - right).abs();
    let relative = IS_CLOSE_REL_TOL * left.abs().max(right.abs());
    difference <= relative.max(IS_CLOSE_ABS_TOL)
}

fn is_near_integer(function: &str, ratio: f64) -> Result<bool, ScalarFunctionEvaluationError> {
    if !ratio.is_finite() {
        return Err(ScalarFunctionEvaluationError::NonFiniteStepRatio {
            function: function.to_owned(),
            ratio,
        });
    }
    let nearest = ratio.round();
    Ok((ratio - nearest).abs() <= NEAR_INTEGER_REL_TOL * ratio.abs().max(1.0))
}

fn step_index(function: &str, ratio: f64) -> Result<f64, ScalarFunctionEvaluationError> {
    if is_near_integer(function, ratio)? {
        Ok(ratio.round())
    } else {
        Ok(ratio.trunc())
    }
}

fn round_decimal_half_up(
    value: f64,
    decimals: i64,
    decimal_precision: u64,
) -> Result<f64, ScalarFunctionEvaluationError> {
    if value.is_nan() {
        return Ok(f64::NAN);
    }
    if !value.is_finite() {
        return Err(ScalarFunctionEvaluationError::DecimalQuantizationFailed(
            value,
        ));
    }

    let decimal = BigDecimal::from_str(&value.to_string())
        .map_err(|_| ScalarFunctionEvaluationError::DecimalQuantizationFailed(value))?;
    let rounded = decimal.with_scale_round(decimals, RoundingMode::HalfUp);
    if rounded.digits() > decimal_precision {
        return Err(ScalarFunctionEvaluationError::DecimalPrecisionExceeded);
    }
    rounded
        .to_f64()
        .ok_or(ScalarFunctionEvaluationError::DecimalQuantizationFailed(
            value,
        ))
}
