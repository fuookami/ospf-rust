use ospf_rust_core::symbol::FunctionSymbol;
use ospf_rust_core::symbol::function::CeilingFunction;

fn assert_function_symbol<T: FunctionSymbol<f64>>() {}

#[test]
fn ceiling_has_a_dedicated_contract_test_file() {
    assert_function_symbol::<CeilingFunction<f64>>();
}
