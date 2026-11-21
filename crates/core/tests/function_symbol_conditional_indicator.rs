use ospf_rust_core::symbol::FunctionSymbol;
use ospf_rust_core::symbol::function::ConditionalIndicatorFunction;

fn assert_function_symbol<T: FunctionSymbol<f64>>() {}

#[test]
fn conditional_indicator_has_a_dedicated_contract_test_file() {
    assert_function_symbol::<ConditionalIndicatorFunction<f64>>();
}
