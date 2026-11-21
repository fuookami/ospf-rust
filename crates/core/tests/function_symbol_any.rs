use ospf_rust_core::symbol::FunctionSymbol;
use ospf_rust_core::symbol::function::AnyFunction;

fn assert_function_symbol<T: FunctionSymbol<f64>>() {}

#[test]
fn any_has_a_dedicated_contract_test_file() {
    assert_function_symbol::<AnyFunction<f64>>();
}
