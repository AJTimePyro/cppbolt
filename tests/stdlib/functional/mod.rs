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
fn internal_traits_used_by_the_hash_layer() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <type_traits>

enum Plain { A = 1 };
enum class Scoped { X = 3 };
struct Final final {};
struct Open {};
template <class T> struct Box { T value; };
template <class T> struct NotBox {};
struct HashLike { unsigned operator()(int) const { return 0; } };

int main() {
    std::printf("%d %d %d\n", std::is_enum<Plain>::value, std::is_enum<int>::value,
                std::is_enum<Scoped>::value);
    std::printf("%d %d\n", std::is_same<std::underlying_type<Plain>::type, int>::value,
                std::is_final<Final>::value);
    std::printf("%d\n", std::is_final<Open>::value);
    std::printf("%d %d %d\n", std::is_same<std::__remove_cvref_t<const int&>, int>::value,
                std::__is_unqualified_v<int>, std::__is_unqualified_v<const int>);
    std::printf("%d %d\n", std::is_same<std::__copy_cvref_t<const int, long>, const long>::value,
                std::is_same<std::__copy_cvref_t<int&&, long>, long&&>::value);
    std::printf("%d %d\n", std::__is_specialization_v<Box<int>, Box>,
                std::__is_specialization_v<NotBox<int>, Box>);
    std::printf("%d %d\n", std::is_same<std::__unary_function<int, long>::argument_type, int>::value,
                std::is_same<std::type_identity_t<char>, char>::value);
    std::printf("%d %d\n", std::__is_invocable_r_v<unsigned, HashLike, int>,
                std::__is_invocable_r_v<int*, HashLike, int>);
}"#,
    )?;
    assert_eq!(out, "1 0 1\n1 1\n0\n1 1 0\n1 1\n1 0\n1 1\n1 0\n");
    Ok(())
}

#[test]
fn hash_enablement_and_string_bytes() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <functional>
#include <string>

struct Custom {};

int main() {
    std::string s("hash me");
    std::printf("%d %d %d %d %d\n",
                std::__has_call_operator<std::hash<int> >::value,
                std::__has_call_operator<std::hash<Custom> >::value,
                std::__is_invocable_r_v<size_t, std::hash<int>, const int&>,
                std::__is_invocable_r_v<size_t, std::hash<Custom>, const Custom&>,
                std::hash<std::string>()(s) == std::__hash_memory(s.data(), s.size()));
}"#,
    )?;
    assert_eq!(out, "1 0 1 0 1\n");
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

#[test]
fn countr_zero_matches_known_widths() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <detail/bit/countr.h>
int main() {
    std::printf("%d %d %d %d %d\n",
                std::__countr_zero<unsigned>(0u),
                std::__countr_zero<unsigned>(1u),
                std::__countr_zero<unsigned>(2u),
                std::__countr_zero<unsigned>(0x80000000u),
                std::__countr_zero<unsigned>(0xffu));
    std::printf("%d %d %d\n",
                std::__countr_zero<unsigned long long>(0ull),
                std::__countr_zero<unsigned long long>(1ull << 40),
                std::__countr_zero<int>(-8));
}"#,
    )?;
    assert_eq!(out, "32 0 1 31 0\n64 40 3\n");
    Ok(())
}

#[test]
fn arithmetic_functors_forward_and_detect_transparency() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <functional>
#include <type_traits>

struct Money { int v; };
Money operator+(Money a, Money b) { Money r = {a.v + b.v}; return r; }
Money operator*(Money a, Money b) { Money r = {a.v * b.v}; return r; }

template <class F, class = void> struct transparent { static const bool value = false; };
template <class F> struct transparent<F, std::void_t<typename F::is_transparent> > { static const bool value = true; };

int main() {
    std::printf("%d %d %d\n", std::plus<int>()(2, 3), std::multiplies<int>()(2, 3),
                (int)std::multiplies<void>()(2, 3));
    std::printf("%d %d\n", transparent<std::plus<int> >::value,
                transparent<std::plus<void> >::value);
    Money m1 = {2}, m2 = {3};
    std::printf("%d %d\n", std::plus<void>()(m1, m2).v, std::multiplies<void>()(m1, m2).v);
}"#,
    )?;
    assert_eq!(out, "5 6 6\n0 1\n5 6\n");
    Ok(())
}

#[test]
fn bitset_helper_traits() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <detail/bit/invert_if.h>
#include <detail/functional/identity.h>
#include <detail/type_traits/is_char_like_type.h>
int main() {
    std::printf("%u %u\n", std::__invert_if<false>(7u), std::__invert_if<true>(7u));
    int x = 5;
    std::printf("%d %d\n", std::__identity()(x), std::__identity()(42));
    std::printf("%d %d %d\n", (int)std::_IsCharLikeType<char>::value,
                (int)std::_IsCharLikeType<signed char>::value,
                (int)std::_IsCharLikeType<int>::value);
}"#,
    )?;
    assert_eq!(out, "7 4294967288\n5 42\n1 0 0\n");
    Ok(())
}
