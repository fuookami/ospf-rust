use ospf_rust_core::symbol::{
    ScalarFunctionEvaluationError, evaluate_scalar_function,
    evaluate_scalar_function_with_decimal_precision,
};

fn evaluate(function: &str, arguments: &[f64], parameters: &[f64]) -> f64 {
    evaluate_scalar_function(function, arguments, parameters).unwrap()
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-12,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn scalar_function_dispatch_preserves_public_python_semantics() {
    let cases: [(&str, &[f64], &[f64], f64); 35] = [
        ("Abs", &[-3.0], &[], 3.0),
        ("And", &[1.0, 2.0, 0.0], &[], 0.0),
        ("BalanceTernaryzation", &[0.5], &[0.5], 0.0),
        ("BigM", &[2.0], &[1000.0], 1000.0),
        ("Binaryzation", &[0.7], &[0.5], 1.0),
        (
            "BivariateLinearPiecewise",
            &[2.0, 3.0],
            &[4.0, 5.0, 6.0],
            29.0,
        ),
        ("Ceiling", &[-2.3], &[], -2.0),
        ("First", &[10.0, 20.0], &[], 10.0),
        ("Floor", &[-2.3], &[], -3.0),
        ("If", &[0.0, 10.0, 20.0], &[], 20.0),
        ("IfIn", &[0.0], &[0.0, 10.0], 1.0),
        ("IfThen", &[1.0, 10.0], &[], 10.0),
        ("Imply", &[0.0, 0.0], &[], 1.0),
        ("InStepRange", &[0.3], &[0.1, 0.0, 1.0], 0.0),
        ("Inequality", &[10.05], &[10.0, 0.1], 1.0),
        ("Masking", &[0.0], &[-1.0], -1.0),
        ("Max", &[1.0, 5.0, 3.0], &[], 5.0),
        ("MinMax", &[15.0], &[0.0, 10.0], 10.0),
        ("Mod", &[-3.0], &[2.0], 1.0),
        ("OneOf", &[0.0, 1.0, 0.0], &[], 1.0),
        ("Product", &[2.0, 3.0, 4.0], &[], 24.0),
        ("QuadraticInStepRange", &[0.3], &[0.1, 2.0], 8.0),
        ("QuadraticLinear", &[2.0], &[1.0, 2.0, 3.0], 11.0),
        ("QuadraticMaskingRange", &[3.0], &[0.0, 10.0, 2.0], 18.0),
        ("QuadraticMin", &[1.0, 2.0, 3.0], &[1.0], 1.0),
        ("Rounding", &[1.005], &[2.0], 1.01),
        ("SameAs", &[0.1 + 0.2, 0.3], &[], 1.0),
        ("SatisfiedAmount", &[1.0, 0.0, 1.0], &[], 2.0),
        (
            "SatisfiedAmountInequality",
            &[1.0, 3.0, 5.0, 7.0],
            &[5.0],
            3.0,
        ),
        ("Semi", &[0.5], &[1.0, 10.0], 1.0),
        ("Sigmoid", &[0.0], &[1.0], 0.5),
        ("Slack", &[-3.0], &[], 0.0),
        ("SlackRange", &[-3.0], &[0.0, 10.0], 13.0),
        ("UnivariateLinearPiecewise", &[4.0], &[2.0, 3.0], 11.0),
        ("Sin", &[std::f64::consts::FRAC_PI_2], &[], 1.0),
    ];

    for (function, arguments, parameters, expected) in cases {
        assert_close(evaluate(function, arguments, parameters), expected);
    }

    assert_close(evaluate("Cos", &[std::f64::consts::PI], &[]), -1.0);
}

#[test]
fn empty_arguments_and_builtin_min_max_nan_order_match_python() {
    assert_eq!(evaluate("Abs", &[], &[]), 0.0);
    assert_eq!(evaluate("And", &[], &[]), 1.0);
    assert_eq!(evaluate("Product", &[], &[]), 1.0);
    assert_eq!(evaluate("UnivariateLinearPiecewise", &[], &[2.0, 5.0]), 5.0);

    assert!(evaluate("Max", &[f64::NAN, 1.0], &[]).is_nan());
    assert_eq!(evaluate("Max", &[1.0, f64::NAN], &[]), 1.0);
    assert!(evaluate("QuadraticMin", &[f64::NAN, 1.0], &[1.0]).is_nan());
    assert_eq!(evaluate("QuadraticMin", &[1.0, f64::NAN], &[1.0]), 1.0);
}

#[test]
fn decimal_rounding_uses_half_away_from_zero_on_shortest_decimal() {
    assert_eq!(evaluate("Rounding", &[2.5], &[0.0]), 3.0);
    assert_eq!(evaluate("Rounding", &[-2.5], &[0.0]), -3.0);
    assert!(matches!(
        evaluate_scalar_function("Rounding", &[f64::NAN], &[0.0]),
        Err(ScalarFunctionEvaluationError::NonFiniteRoundingInput(value)) if value.is_nan()
    ));
    assert!(matches!(
        evaluate_scalar_function("Rounding", &[f64::INFINITY], &[0.0]),
        Err(ScalarFunctionEvaluationError::NonFiniteRoundingInput(value)) if value.is_infinite()
    ));

    assert_eq!(
        evaluate_scalar_function_with_decimal_precision("Rounding", &[1.005], &[2.0], 6,).unwrap(),
        1.01
    );
    assert_eq!(
        evaluate_scalar_function_with_decimal_precision("Rounding", &[1e100], &[0.0], 28,).unwrap(),
        1e100
    );
}

#[test]
fn floating_point_edges_and_invalid_calls_are_explicit() {
    assert_eq!(evaluate("Mod", &[-0.0], &[3.0]), 0.0);
    assert!(evaluate("Mod", &[0.0], &[-3.0]).is_sign_negative());
    assert_eq!(
        evaluate("SameAs", &[f64::INFINITY, f64::INFINITY], &[]),
        1.0
    );
    assert_eq!(
        evaluate("SameAs", &[f64::INFINITY, -f64::INFINITY], &[]),
        0.0
    );
    assert_eq!(evaluate("SameAs", &[f64::NAN, f64::NAN], &[]), 0.0);

    assert!(matches!(
        evaluate_scalar_function("Sin", &[f64::INFINITY], &[]),
        Err(ScalarFunctionEvaluationError::NonFiniteTrigonometricInput(
            f64::INFINITY
        ))
    ));
    assert_eq!(
        evaluate("InStepRange", &[f64::NAN], &[1.0, 0.0, 10.0]),
        0.0
    );
    assert_eq!(
        evaluate("InStepRange", &[f64::INFINITY], &[1.0, 0.0, f64::INFINITY]),
        0.0
    );
    assert!(matches!(
        evaluate_scalar_function("QuadraticInStepRange", &[f64::NAN], &[1.0, 2.0]),
        Err(ScalarFunctionEvaluationError::NonFiniteStepRatio { ref ratio, .. })
            if ratio.is_nan()
    ));
    assert!(matches!(
        evaluate_scalar_function("QuadraticInStepRange", &[f64::INFINITY], &[1.0, 2.0]),
        Err(ScalarFunctionEvaluationError::NonFiniteStepRatio { ref ratio, .. })
            if ratio.is_infinite()
    ));
    assert_eq!(
        evaluate_scalar_function("Sigmoid", &[-1000.0], &[1.0]),
        Err(ScalarFunctionEvaluationError::MathRangeError)
    );
    assert!(matches!(
        evaluate_scalar_function("Abs", &[1.0], &[2.0]),
        Err(ScalarFunctionEvaluationError::InvalidParameterCount {
            expected: 0,
            actual: 1,
            ..
        })
    ));
    assert_eq!(
        evaluate_scalar_function("Unknown", &[], &[]),
        Err(ScalarFunctionEvaluationError::UnknownFunction(
            "Unknown".to_owned()
        ))
    );
}
