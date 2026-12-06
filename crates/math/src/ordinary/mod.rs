//! Ordinary - 常规数学函数
//! Ordinary - Ordinary mathematical functions

pub mod big_decimal_pow;
pub mod common;
pub mod factorization;
pub mod gcd;
pub mod lcm;
pub mod prime;
pub mod scale;
pub mod toleranced;

pub use big_decimal_pow::{
    exp, exp_with_precision, ln, ln_with_precision, pow, pow_with_precision,
};

pub use common::{clamp, log, minmax, powi};

pub use factorization::{
    defactorize, divisor_count, divisors, euler_totient, factorize, factorize_biguint,
    factorize_i64, factorize_u64,
};

pub use gcd::{
    extended_gcd, extended_gcd_bigint, gcd, gcd_bigint, gcd_i64, gcd_many, gcd_mod, gcd_u64,
};

pub use lcm::{lcm, lcm_bigint, lcm_by_factorization, lcm_i64, lcm_many, lcm_u64};

pub use prime::{
    PrimeCache, get_primes, is_prime, is_prime_biguint, is_prime_biguint_with_control,
    is_prime_u64, nth_prime, nth_prime_with_control,
};

pub use scale::{
    HostScaleEquality, HostScaleInequality, HostScaleRuntime, apply as scale_apply,
    divide as scale_divide, exact_equality as scale_exact_equality,
    factor_apply as scale_factor_apply, factor_inverse as scale_factor_inverse, hash as scale_hash,
    identity as scale_identity, inverse as scale_inverse, multiply as scale_multiply,
    not_equal as scale_not_equal, repr as scale_repr, zero as scale_zero,
};

pub use toleranced::{
    HostTolerancedEquality, HostTolerancedInequality, HostTolerancedRuntime, HostTolerancedValues,
    add as toleranced_add, contains as toleranced_contains,
    exact_equality as toleranced_exact_equality, lower_bound as toleranced_lower_bound,
    normalize_tolerance as toleranced_normalize_tolerance, not_equal as toleranced_not_equal,
    overlaps as toleranced_overlaps, scalar_multiply as toleranced_scalar_multiply,
    upper_bound as toleranced_upper_bound,
};
