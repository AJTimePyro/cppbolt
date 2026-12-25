use crate::common;

#[test]
fn numeric_basic() -> Result<(), String> {
    let out = common::run(include_str!("numeric/numeric_basic.cpp"))?;
    assert_eq!(out, include_str!("numeric/numeric_basic.expected"));
    Ok(())
}

#[test]
fn numeric_standalone_header() -> Result<(), String> {
    let out = common::run(
        r#"#include <numeric>
#ifndef _LIBCPP_NUMERIC
#error _LIBCPP_NUMERIC not defined
#endif
#if !defined(__cpp_lib_gcd_lcm) || __cpp_lib_gcd_lcm != 201606L
#error __cpp_lib_gcd_lcm missing or wrong
#endif

static_assert(std::gcd(12, 18) == 6);
static_assert(std::lcm(6, 8) == 24);

int main() {
    int a[] = {1, 2, 3, 4};
    return std::accumulate(a, a + 4, 0) - 10;
}
"#,
    )?;
    assert_eq!(out, "");
    Ok(())
}

#[test]
fn numeric_gcd_lcm_rejects_invalid_types() -> Result<(), String> {
    let cases = [
        ("gcd(true, 1)", "First argument to gcd cannot be bool"),
        ("gcd(1, false)", "Second argument to gcd cannot be bool"),
        ("gcd(const_b, 1)", "First argument to gcd cannot be bool"),
        ("gcd<const bool, int>(true, 1)", "First argument to gcd cannot be bool"),
        ("gcd(1.5, 2.5)", "Arguments to gcd must be integer types"),
        ("gcd(E::A, E::B)", "Arguments to gcd must be integer types"),
        ("gcd(SE::X, SE::Y)", "Arguments to gcd must be integer types"),
        ("gcd(1, (int*)0)", "Arguments to gcd must be integer types"),
        ("lcm(true, 1)", "First argument to lcm cannot be bool"),
        ("lcm(1, false)", "Second argument to lcm cannot be bool"),
        ("lcm<const bool, int>(true, 1)", "First argument to lcm cannot be bool"),
        ("lcm(1.5, 2.5)", "Arguments to lcm must be integer types"),
        ("lcm(E::A, E::B)", "Arguments to lcm must be integer types"),
        ("lcm(SE::X, SE::Y)", "Arguments to lcm must be integer types"),
        ("lcm(1, (int*)0)", "Arguments to lcm must be integer types"),
    ];
    for (call, expected) in cases {
        let src = format!(
            r#"#include <numeric>
enum E {{ A = 1, B = 2 }};
enum class SE {{ X = 1, Y = 2 }};
int main() {{
    const bool const_b = true;
    (void)const_b;
    return (int)std::{call};
}}
"#
        );
        common::assert_compile_error(&src, expected)?;
    }
    Ok(())
}
