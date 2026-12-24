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
fn hash_string_view_matches_string_and_handles_empty() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <functional>
#include <string>
#include <string_view>

int main() {
    char buf1[] = "hello";
    char buf2[] = "hello world";
    std::string_view sv1(buf1, 5);
    std::string_view sv2(buf2, 5);
    std::string_view sv_empty_default;
    std::string_view sv_empty_lit("");
    std::string str("hello");

    std::hash<std::string_view> hsv;
    std::hash<std::string> hstr;

    std::printf("%d %d %d %d %d\n",
                hsv(sv1) == hsv(sv2),
                hsv(std::string_view("hello")) == hstr(str),
                hsv(sv_empty_default) == hsv(sv_empty_lit),
                hsv(sv1) != hsv(std::string_view("world")),
                noexcept(hsv(sv1)));
}"#,
    )?;
    assert_eq!(out, "1 1 1 1 1\n");
    Ok(())
}

#[test]
fn hash_unique_ptr_forwards_pointer_and_supports_custom_deleter() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <functional>
#include <memory>

struct CountingDeleter {
    int tag;
    void operator()(int* p) const noexcept { delete p; }
};

template <class T>
struct FancyPtr {
    T* p;
    FancyPtr() : p(nullptr) {}
    FancyPtr(T* q) : p(q) {}
    T* operator->() const { return p; }
    explicit operator bool() const { return p != nullptr; }
    bool operator==(const FancyPtr& o) const { return p == o.p; }
    bool operator!=(const FancyPtr& o) const { return p != o.p; }
};

struct FancyDeleter {
    typedef FancyPtr<int> pointer;
    void operator()(pointer q) const noexcept { delete q.operator->(); }
};

namespace std {
template <class T>
struct hash<FancyPtr<T>, void> {
    size_t operator()(FancyPtr<T> q) const noexcept {
        return hash<T*>()(q.p);
    }
};
} // namespace std

int main() {
    std::unique_ptr<int> empty_up;
    std::unique_ptr<int> live_up(new int(42));
    std::unique_ptr<int, CountingDeleter> custom_up(new int(7), CountingDeleter{3});
    std::unique_ptr<int, FancyDeleter> fancy_up(new int(9));

    std::hash<std::unique_ptr<int> > h_up;
    std::hash<int*> h_raw;
    std::hash<std::unique_ptr<int, CountingDeleter> > h_custom;
    std::hash<std::unique_ptr<int, FancyDeleter> > h_fancy;

    std::printf("%d %d %d %d %d\n",
                h_up(empty_up) == h_raw(empty_up.get()),
                h_up(live_up) == h_raw(live_up.get()),
                h_custom(custom_up) == h_raw(custom_up.get()),
                h_fancy(fancy_up) == h_raw(fancy_up.get().p),
                noexcept(h_up(live_up)));
}"#,
    )?;
    assert_eq!(out, "1 1 1 1 1\n");
    Ok(())
}

#[test]
fn hash_string_view_and_unique_ptr_work_in_hash_table_impl() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <detail/containers/hash_table.h>
#include <memory>
#include <string_view>

struct UniquePtrEq {
    bool operator()(const std::unique_ptr<int>& a, const std::unique_ptr<int>& b) const noexcept {
        return a.get() == b.get();
    }
};

int main() {
    using SvTable = std::__hash_table_impl<
        std::string_view,
        std::hash<std::string_view>,
        std::equal_to<std::string_view>,
        std::allocator<std::string_view> >;
    SvTable sv_tbl;
    sv_tbl.__emplace_unique(std::string_view("alpha"));
    sv_tbl.__emplace_unique(std::string_view("beta"));
    auto sv_it = sv_tbl.find(std::string_view("alpha"));
    auto sv_miss = sv_tbl.find(std::string_view("gamma"));

    using UpTable = std::__hash_table_impl<
        std::unique_ptr<int>,
        std::hash<std::unique_ptr<int> >,
        UniquePtrEq,
        std::allocator<std::unique_ptr<int> > >;
    UpTable up_tbl;
    std::unique_ptr<int> probe(new int(10));
    int* raw = probe.get();
    up_tbl.__emplace_unique(static_cast<std::unique_ptr<int>&&>(probe));
    std::unique_ptr<int> lookup(raw);
    auto up_it = up_tbl.find(lookup);
    lookup.release();

    std::printf("%d %d %d %d\n",
                (int)sv_tbl.size(),
                sv_it != sv_tbl.end() && sv_miss == sv_tbl.end(),
                (int)up_tbl.size(),
                up_it != up_tbl.end() && up_it->get() == raw);
}"#,
    )?;
    assert_eq!(out, "2 1 1 1\n");
    Ok(())
}
