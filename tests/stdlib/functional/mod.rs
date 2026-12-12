//! Foundation pieces used by the hash layer: bit scans, prime growth and the
//! internal rounding helpers. These are cppbolt-internal headers, so the
//! checks run through cppbolt only.

use crate::common;

#[test]
fn countl_zero_matches_known_widths() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <detail/bit/countl.h>
int main() {
    std::printf("%d %d %d %d %d\n",
                std::__countl_zero<unsigned>(0u),
                std::__countl_zero<unsigned>(1u),
                std::__countl_zero<unsigned>(2u),
                std::__countl_zero<unsigned>(0x80000000u),
                std::__countl_zero<unsigned>(0xffu));
}"#,
    )?;
    assert_eq!(out, "32 31 30 0 24\n");
    Ok(())
}

#[test]
fn next_prime_is_the_lowest_prime_at_least_n() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <detail/functional/next_prime.h>

static bool is_prime(unsigned n) {
    if (n < 2) return false;
    for (unsigned d = 2; d * d <= n; ++d) {
        if (n % d == 0) return false;
    }
    return true;
}

int main() {
    bool ok = std::__next_prime(0) == 0;
    for (unsigned n = 1; n <= 10000; ++n) {
        unsigned p = (unsigned)std::__next_prime(n);
        if (p < n || !is_prime(p)) ok = false;
        for (unsigned q = n; q < p; ++q) {
            if (is_prime(q)) ok = false;
        }
    }
    std::printf("%d %d %d %d\n", ok, (int)std::__next_prime(210),
                (int)std::__next_prime(211), (int)std::__next_prime(1000));
}"#,
    )?;
    assert_eq!(out, "1 211 211 1009\n");
    Ok(())
}

#[test]
fn math_rounding_helpers_forward_to_cmath() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <detail/math/rounding_functions.h>
int main() {
    std::printf("%d %d %d\n",
                std::__math::ceil(1.2) == 2.0,
                std::__math::ceil(-1.2) == -1.0,
                std::__math::ceil(2.0f) == 2.0f);
}"#,
    )?;
    assert_eq!(out, "1 1 1\n");
    Ok(())
}
