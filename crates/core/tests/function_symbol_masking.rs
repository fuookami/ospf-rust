use ospf_rust_core::symbol::FunctionSymbol;
use ospf_rust_core::symbol::function::MaskingFunction;

fn assert_function_symbol<T: FunctionSymbol<f64>>() {}

#[test]
fn masking_has_a_dedicated_contract_test_file() {
    assert_function_symbol::<MaskingFunction<f64>>();
}
