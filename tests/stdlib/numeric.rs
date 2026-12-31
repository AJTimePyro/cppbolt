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
        (
            "gcd<const bool, int>(true, 1)",
            "First argument to gcd cannot be bool",
        ),
        ("gcd(1.5, 2.5)", "Arguments to gcd must be integer types"),
        ("gcd(E::A, E::B)", "Arguments to gcd must be integer types"),
        (
            "gcd(SE::X, SE::Y)",
            "Arguments to gcd must be integer types",
        ),
        ("gcd(1, (int*)0)", "Arguments to gcd must be integer types"),
        ("lcm(true, 1)", "First argument to lcm cannot be bool"),
        ("lcm(1, false)", "Second argument to lcm cannot be bool"),
        (
            "lcm<const bool, int>(true, 1)",
            "First argument to lcm cannot be bool",
        ),
        ("lcm(1.5, 2.5)", "Arguments to lcm must be integer types"),
        ("lcm(E::A, E::B)", "Arguments to lcm must be integer types"),
        (
            "lcm(SE::X, SE::Y)",
            "Arguments to lcm must be integer types",
        ),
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

#[test]
fn execution_standalone_header() -> Result<(), String> {
    let out = common::run(
        r#"#include <execution>
#include <type_traits>
#ifndef _LIBCPP_EXECUTION
#error _LIBCPP_EXECUTION not defined
#endif

struct UserPolicy {};

static_assert(std::is_execution_policy<std::execution::sequenced_policy>::value);
static_assert(std::is_execution_policy<std::execution::parallel_policy>::value);
static_assert(std::is_execution_policy<std::execution::parallel_unsequenced_policy>::value);
static_assert(std::is_execution_policy_v<std::execution::sequenced_policy>);
static_assert(std::is_execution_policy_v<std::execution::parallel_policy>);
static_assert(std::is_execution_policy_v<std::execution::parallel_unsequenced_policy>);
static_assert(std::is_execution_policy_v<std::remove_cv_t<std::remove_reference_t<decltype(std::execution::seq)>>>);
static_assert(std::is_execution_policy_v<std::remove_cv_t<std::remove_reference_t<decltype(std::execution::par)>>>);
static_assert(std::is_execution_policy_v<std::remove_cv_t<std::remove_reference_t<decltype(std::execution::par_unseq)>>>);
static_assert(!std::is_execution_policy_v<const std::execution::sequenced_policy>);
static_assert(!std::is_execution_policy_v<const std::execution::sequenced_policy&>);
static_assert(!std::is_execution_policy_v<std::execution::parallel_policy&>);
static_assert(!std::is_execution_policy_v<std::execution::parallel_unsequenced_policy&&>);
static_assert(!std::is_execution_policy_v<int>);
static_assert(!std::is_execution_policy_v<UserPolicy>);

int main() {
    auto p1 = std::execution::seq;
    auto p2 = std::execution::par;
    auto p3 = std::execution::par_unseq;
    (void)p1;
    (void)p2;
    (void)p3;
    return 0;
}
"#,
    )?;
    assert_eq!(out, "");
    let minimal = common::run(
        r#"#include <execution>
static_assert(std::is_execution_policy_v<std::execution::sequenced_policy>);
static_assert(!std::is_execution_policy_v<int>);
int main() { return 0; }
"#,
    )?;
    assert_eq!(minimal, "");
    Ok(())
}

#[test]
fn numeric_execution_policy_rejects_invalid_calls() -> Result<(), String> {
    let cases = [
        (
            r#"#include <numeric>
int main() {
    int a[] = {1, 2, 3, 4};
    return std::reduce(42, a, a + 4);
}
"#,
            "no matching",
        ),
        (
            r#"#include <numeric>
int main() {
    int a[] = {1, 2, 3, 4};
    return std::transform_reduce(42, a, a + 4, a, 0);
}
"#,
            "no matching",
        ),
        (
            r#"#include <numeric>
struct UserPolicy {};
int main() {
    int a[] = {1, 2, 3, 4};
    return std::reduce(UserPolicy{}, a, a + 4);
}
"#,
            "no matching",
        ),
        (
            r#"#include <execution>
int main() {
    auto p = std::execution::unseq;
    (void)p;
    return 0;
}
"#,
            "unseq",
        ),
        (
            r#"#include <execution>
int main() {
    using P = std::execution::unsequenced_policy;
    (void)sizeof(P);
    return 0;
}
"#,
            "unsequenced_policy",
        ),
    ];
    for (src, needle) in cases {
        common::assert_compile_error(src, needle)?;
    }
    Ok(())
}
