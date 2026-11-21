use ospf_rust_core::symbol::FunctionSymbol;
use ospf_rust_core::symbol::function::QuadraticIfThenFunction;

fn assert_function_symbol<T: FunctionSymbol<f64>>() {}

#[test]
fn quadratic_if_then_has_a_dedicated_contract_test_file() {
    assert_function_symbol::<QuadraticIfThenFunction<f64>>();
}
