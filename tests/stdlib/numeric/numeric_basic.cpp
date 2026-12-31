#include <numeric>
#include <array>
#include <climits>
#include <cstdio>
#include <deque>
#include <execution>
#include <functional>
#include <limits>
#include <set>
#include <string>
#include <type_traits>
#include <unordered_set>
#include <vector>

#if !defined(__cpp_lib_gcd_lcm) || __cpp_lib_gcd_lcm != 201606L
#error __cpp_lib_gcd_lcm missing or wrong
#endif

template <typename I1, typename I2, typename Out>
constexpr bool test_gcd0(int a, int b, int expected) {
    auto v1 = static_cast<I1>(a);
    auto v2 = static_cast<I2>(b);
    static_assert(std::is_same_v<Out, decltype(std::gcd(v1, v2))>);
    static_assert(std::is_same_v<Out, decltype(std::gcd(v2, v1))>);
    return static_cast<Out>(expected) == std::gcd(v1, v2);
}

template <typename I1, typename I2, typename Out>
constexpr bool test_lcm0(int a, int b, int expected) {
    auto v1 = static_cast<I1>(a);
    auto v2 = static_cast<I2>(b);
    static_assert(std::is_same_v<Out, decltype(std::lcm(v1, v2))>);
    static_assert(std::is_same_v<Out, decltype(std::lcm(v2, v1))>);
    return static_cast<Out>(expected) == std::lcm(v1, v2);
}

template <typename I1, typename I2 = I1>
constexpr bool check_pair_gcd(int a, int b, int expected) {
    using S1 = std::make_signed_t<I1>;
    using S2 = std::make_signed_t<I2>;
    using U1 = std::make_unsigned_t<I1>;
    using U2 = std::make_unsigned_t<I2>;
    return test_gcd0<S1, S2, std::common_type_t<S1, S2>>(a, b, expected)
        && test_gcd0<S1, S2, std::common_type_t<S1, S2>>(-a, b, expected)
        && test_gcd0<S1, S2, std::common_type_t<S1, S2>>(a, -b, expected)
        && test_gcd0<S1, S2, std::common_type_t<S1, S2>>(-a, -b, expected)
        && test_gcd0<U1, U2, std::common_type_t<U1, U2>>(a, b, expected)
        && test_gcd0<S1, U2, std::common_type_t<S1, U2>>(a, b, expected)
        && test_gcd0<S1, U2, std::common_type_t<S1, U2>>(-a, b, expected)
        && test_gcd0<U2, S1, std::common_type_t<U2, S1>>(a, -b, expected);
}

template <typename I1, typename I2 = I1>
constexpr bool check_pair_lcm(int a, int b, int expected) {
    using S1 = std::make_signed_t<I1>;
    using S2 = std::make_signed_t<I2>;
    using U1 = std::make_unsigned_t<I1>;
    using U2 = std::make_unsigned_t<I2>;
    return test_lcm0<S1, S2, std::common_type_t<S1, S2>>(a, b, expected)
        && test_lcm0<S1, S2, std::common_type_t<S1, S2>>(-a, b, expected)
        && test_lcm0<S1, S2, std::common_type_t<S1, S2>>(a, -b, expected)
        && test_lcm0<S1, S2, std::common_type_t<S1, S2>>(-a, -b, expected)
        && test_lcm0<U1, U2, std::common_type_t<U1, U2>>(a, b, expected)
        && test_lcm0<S1, U2, std::common_type_t<S1, U2>>(a, b, expected)
        && test_lcm0<S1, U2, std::common_type_t<S1, U2>>(-a, b, expected);
}

// Keep int/unsigned checks before long long / unsigned long long checks to
// guard against specialization dispatch truncating wider constexpr calls.
static_assert(std::gcd(0, 0) == 0);
static_assert(std::gcd(1, 2u) == 1u);
static_assert(std::gcd(INT_MIN, 0u) == 2147483648u);
static_assert(std::gcd(INT_MIN, 1LL) == 1LL);
static_assert(std::gcd(LLONG_MIN, 0ULL) == 9223372036854775808ULL);
static_assert(std::gcd(LLONG_MIN, 2ULL) == 2ULL);
static_assert(std::gcd(static_cast<long long>(1234), INT_MIN) == 2LL);
static_assert(std::gcd<const int, unsigned int>(INT_MIN, 4u) == 4u);
static_assert(std::is_same_v<decltype(std::gcd(static_cast<char>(6), static_cast<char>(9))), char>);

static_assert(check_pair_gcd<signed char>(12, 18, 6));
static_assert(check_pair_gcd<short>(12, 18, 6));
static_assert(check_pair_gcd<int>(12, 18, 6));
static_assert(check_pair_gcd<long>(12, 18, 6));
static_assert(check_pair_gcd<long long>(12, 18, 6));
static_assert(check_pair_gcd<signed char, int>(124, 100, 4));
static_assert(check_pair_gcd<short, int>(124, 100, 4));
static_assert(check_pair_gcd<int, long>(124, 100, 4));
static_assert(check_pair_gcd<int, long long>(124, 100, 4));
static_assert(check_pair_gcd<long, long long>(124, 100, 4));

static_assert(std::lcm(0, 0) == 0);
static_assert(std::lcm(0, -5) == 0);
static_assert(std::lcm(static_cast<long long>(1234), INT_MIN) == 1324997410816LL);
static_assert(std::lcm(INT_MIN, 2UL) == 2147483648UL);
static_assert(std::lcm(INT_MAX, INT_MAX) == INT_MAX);
static_assert(std::lcm(INT_MAX - 1, INT_MAX - 1) == INT_MAX - 1);
static_assert(std::lcm(LLONG_MAX, LLONG_MAX) == LLONG_MAX);
static_assert(std::lcm(ULLONG_MAX, ULLONG_MAX) == ULLONG_MAX);

static_assert(check_pair_lcm<signed char>(6, 8, 24));
static_assert(check_pair_lcm<short>(6, 8, 24));
static_assert(check_pair_lcm<int>(6, 8, 24));
static_assert(check_pair_lcm<long>(6, 8, 24));
static_assert(check_pair_lcm<long long>(6, 8, 24));
static_assert(check_pair_lcm<signed char, int>(6, 8, 24));
static_assert(check_pair_lcm<short, int>(6, 8, 24));
static_assert(check_pair_lcm<int, long>(6, 8, 24));
static_assert(check_pair_lcm<int, long long>(6, 8, 24));
static_assert(check_pair_lcm<long, long long>(6, 8, 24));

int g_comma_calls = 0;

struct InIt {
    const int* p;
    typedef std::input_iterator_tag iterator_category;
    typedef int value_type;
    typedef ptrdiff_t difference_type;
    typedef const int* pointer;
    typedef int reference;
    int operator*() const { return *p; }
    InIt& operator++() { ++p; return *this; }
    InIt operator++(int) { InIt t = *this; ++p; return t; }
    bool operator==(const InIt& o) const { return p == o.p; }
    bool operator!=(const InIt& o) const { return p != o.p; }
};
void operator,(const InIt&, const InIt&) { ++g_comma_calls; }

struct OutIt {
    int* p;
    typedef std::output_iterator_tag iterator_category;
    typedef void value_type;
    typedef void difference_type;
    typedef void pointer;
    typedef void reference;
    OutIt& operator*() { return *this; }
    OutIt& operator++() { ++p; return *this; }
    OutIt operator++(int) { OutIt t = *this; ++p; return t; }
    OutIt& operator=(int v) { *p = v; return *this; }
};
void operator,(const OutIt&, const OutIt&) { ++g_comma_calls; }

struct X {
    int i_;
    X& operator=(const X&) = delete;
    explicit X(int i) : i_(i) {}
    X(const X& x) : i_(x.i_) {}
    X& operator=(X&& x) noexcept { i_ = x.i_; x.i_ = -1; return *this; }
    friend X operator-(const X& x, const X& y) { return X(x.i_ - y.i_); }
};

struct Y {
    int i_;
    Y& operator=(const Y&) = delete;
    explicit Y(int i) : i_(i) {}
    Y(const Y& y) : i_(y.i_) {}
    void operator=(const X& x) { i_ = x.i_; }
};

int main() {
    int ia[] = {1, 2, 3, 4, 5};
    int ib[] = {10, 20, 30, 40, 50};
    int out[5] = {};

    InIt f{ia}, l{ia + 5}, f2{ib};
    OutIt o{out};

    int acc1 = std::accumulate(f, l, 0);
    int acc2 = std::accumulate(f, l, 1, std::multiplies<>());
    int ip1 = std::inner_product(f, l, f2, 0);
    int ip2 = std::inner_product(f, l, f2, 0, std::plus<>(), [](int a, int b) { return a + b; });

    OutIt ps_end = std::partial_sum(f, l, o);
    int ps1 = out[0] * 100 + out[4];
    std::partial_sum(f, l, o, std::multiplies<>());
    int ps2 = out[4];

    OutIt ad_end = std::adjacent_difference(f, l, o);
    int ad1 = out[0] * 100 + out[4];
    std::adjacent_difference(f, l, o, std::plus<>());
    int ad2 = out[4];

    std::iota(out, out + 5, 10);
    int io_ok = (out[0] == 10 && out[4] == 14);

    int r1 = std::reduce(f, l);
    int r2 = std::reduce(f, l, 100);
    int r3 = std::reduce(f, l, 1, std::multiplies<>());

    int tr1 = std::transform_reduce(f, l, f2, 0);
    int tr2 = std::transform_reduce(f, l, f2, 0, std::plus<>(), [](int a, int b) { return a + b; });
    int tr3 = std::transform_reduce(f, l, 0, std::plus<>(), [](int a) { return -a; });

    auto ep_seq = std::execution::seq;
    int er_seq = (std::reduce(ep_seq, ia, ia + 5) == r1)
        && (std::reduce(std::execution::seq, ia, ia + 5, 100) == r2)
        && (std::reduce(std::execution::sequenced_policy{}, ia, ia + 5, 1, std::multiplies<>()) == r3);
    int er_par = (std::reduce(std::execution::par, ia, ia + 5) == r1)
        && (std::reduce(std::execution::par, ia, ia + 5, 100) == r2)
        && (std::reduce(std::execution::par, ia, ia + 5, 1, std::multiplies<>()) == r3);
    int er_pu = (std::reduce(std::execution::par_unseq, ia, ia + 5) == r1)
        && (std::reduce(std::execution::par_unseq, ia, ia + 5, 100) == r2)
        && (std::reduce(std::execution::par_unseq, ia, ia + 5, 1, std::multiplies<>()) == r3);

    int etr_seq = (std::transform_reduce(std::execution::seq, ia, ia + 5, ib, 0) == tr1)
        && (std::transform_reduce(std::execution::seq, ia, ia + 5, ib, 0, std::plus<>(), [](int a, int b) { return a + b; }) == tr2)
        && (std::transform_reduce(std::execution::seq, ia, ia + 5, 0, std::plus<>(), [](int a) { return -a; }) == tr3);
    int etr_par = (std::transform_reduce(std::execution::par, ia, ia + 5, ib, 0) == tr1)
        && (std::transform_reduce(std::execution::par, ia, ia + 5, ib, 0, std::plus<>(), [](int a, int b) { return a + b; }) == tr2)
        && (std::transform_reduce(std::execution::par, ia, ia + 5, 0, std::plus<>(), [](int a) { return -a; }) == tr3);
    int etr_pu = (std::transform_reduce(std::execution::par_unseq, ia, ia + 5, ib, 0) == tr1)
        && (std::transform_reduce(std::execution::par_unseq, ia, ia + 5, ib, 0, std::plus<>(), [](int a, int b) { return a + b; }) == tr2)
        && (std::transform_reduce(std::execution::par_unseq, ia, ia + 5, 0, std::plus<>(), [](int a) { return -a; }) == tr3);

    std::exclusive_scan(f, l, o, 100);
    int es1 = out[0] * 1000 + out[4];
    std::exclusive_scan(f, l, o, 1, std::multiplies<>());
    int es2 = out[0] * 1000 + out[4];

    std::inclusive_scan(f, l, o);
    int is1 = out[4];
    std::inclusive_scan(f, l, o, std::multiplies<>());
    int is2 = out[4];
    std::inclusive_scan(f, l, o, std::plus<>(), 100);
    int is3 = out[4];

    std::transform_exclusive_scan(f, l, o, 10, std::plus<>(), [](int x) { return x * 2; });
    int tes = out[0] * 100 + out[4];
    std::transform_inclusive_scan(f, l, o, std::plus<>(), [](int x) { return x * 2; });
    int tis1 = out[0] * 100 + out[4];
    std::transform_inclusive_scan(f, l, o, std::plus<>(), [](int x) { return x * 2; }, 100);
    int tis2 = out[0] * 100 + out[4];

    // Empty ranges across all 11 iterator-based families.
    InIt ef{ia}, el{ia}, ef2{ib};
    int e_ok = (std::accumulate(ef, el, 7) == 7)
        && (std::inner_product(ef, el, ef2, 9) == 9)
        && (std::partial_sum(ef, el, o).p == out)
        && (std::adjacent_difference(ef, el, o).p == out)
        && (std::reduce(ef, el) == 0)
        && (std::transform_reduce(ef, el, 5, std::plus<>(), [](int x) { return x; }) == 5)
        && (std::exclusive_scan(ef, el, o, 11).p == out)
        && (std::inclusive_scan(ef, el, o).p == out)
        && (std::transform_exclusive_scan(ef, el, o, 11, std::plus<>(), [](int x) { return x; }).p == out)
        && (std::transform_inclusive_scan(ef, el, o, std::plus<>(), [](int x) { return x; }).p == out);
    std::iota(out, out, 99);
    int e_iota_ok = (ps_end.p == out + 5 && ad_end.p == out + 5);

    // Single-element ranges.
    InIt sf{ia}, sl{ia + 1}, sf2{ib};
    int s_out = 0;
    int s_ok = (std::accumulate(sf, sl, 5) == 6)
        && (std::inner_product(sf, sl, sf2, 0) == 10)
        && (std::partial_sum(sf, sl, &s_out) == &s_out + 1 && s_out == 1)
        && (std::adjacent_difference(sf, sl, &s_out) == &s_out + 1 && s_out == 1)
        && (std::reduce(sf, sl) == 1)
        && (std::transform_reduce(sf, sl, 0, std::plus<>(), [](int x) { return -x; }) == -1)
        && (std::exclusive_scan(sf, sl, &s_out, 42) == &s_out + 1 && s_out == 42)
        && (std::inclusive_scan(sf, sl, &s_out) == &s_out + 1 && s_out == 1)
        && (std::transform_exclusive_scan(sf, sl, &s_out, 42, std::plus<>(), [](int x) { return x * 3; }) == &s_out + 1 && s_out == 42)
        && (std::transform_inclusive_scan(sf, sl, &s_out, std::plus<>(), [](int x) { return x * 3; }) == &s_out + 1 && s_out == 3);
    std::iota(&s_out, &s_out + 1, 77);
    s_ok = s_ok && (s_out == 77);

    // transform_inclusive_scan without init deducing a type distinct from value_type.
    double dout[3] = {};
    std::transform_inclusive_scan(ia, ia + 3, dout, std::plus<>(), [](int x) { return x + 0.5; });
    std::string sout[3];
    std::transform_inclusive_scan(ia, ia + 3, sout, std::plus<>(), [](int x) { return std::to_string(x); });

    // Move-only source with void-returning operator= on destination.
    X xs[3] = {X(1), X(3), X(6)};
    Y ys[3] = {Y(0), Y(0), Y(0)};
    std::adjacent_difference(xs, xs + 3, ys);

    // In-place aliasing for all six prefix/scan algorithms.
    int a1[] = {1, 2, 3, 4};
    std::partial_sum(a1, a1 + 4, a1);
    int a2[] = {1, 3, 6, 10};
    std::adjacent_difference(a2, a2 + 4, a2);
    int a3[] = {1, 2, 3, 4};
    std::inclusive_scan(a3, a3 + 4, a3);
    int a4[] = {1, 2, 3, 4};
    std::exclusive_scan(a4, a4 + 4, a4, 10);
    int a5[] = {1, 2, 3, 4};
    std::transform_inclusive_scan(a5, a5 + 4, a5, std::plus<>(), [](int x) { return x * 2; });
    int a6[] = {1, 2, 3, 4};
    std::transform_exclusive_scan(a6, a6 + 4, a6, 10, std::plus<>(), [](int x) { return x * 2; });

    std::vector<std::string> vs = {"a", "b", "c"};
    std::string s_acc = std::accumulate(vs.begin(), vs.end(), std::string(""));
    std::deque<int> dq = {1, 2, 3, 4};
    std::partial_sum(dq.begin(), dq.end(), out);
    int dq_ps = out[3];
    std::set<int> st = {1, 2, 3, 4};
    std::adjacent_difference(st.begin(), st.end(), out);
    int st_ad = out[3];
    std::unordered_set<int> us = {10, 20, 30};
    int us_red = std::reduce(us.begin(), us.end());
    std::array<int, 4> arr = {1, 2, 3, 4};
    std::inclusive_scan(arr.begin(), arr.end(), arr.begin());

    int g_rt = std::gcd<const int, unsigned int>(INT_MIN, 4u);
    unsigned long l_rt = std::lcm(INT_MIN, 2UL);

    std::printf("comma=%d acc=%d/%d ip=%d/%d ps=%d/%d ad=%d/%d io=%d\n",
                g_comma_calls, acc1, acc2, ip1, ip2, ps1, ps2, ad1, ad2, io_ok);
    std::printf("red=%d/%d/%d tr=%d/%d/%d es=%d/%d is=%d/%d/%d tes=%d tis=%d/%d\n",
                r1, r2, r3, tr1, tr2, tr3, es1, es2, is1, is2, is3, tes, tis1, tis2);
    std::printf("ep_red=%d/%d/%d ep_tr=%d/%d/%d\n",
                er_seq, er_par, er_pu, etr_seq, etr_par, etr_pu);
    std::printf("empty=%d/%d single=%d tis_d=%.1f,%.1f,%.1f tis_s=%s,%s,%s xy=%d,%d,%d\n",
                e_ok, e_iota_ok, s_ok,
                dout[0], dout[1], dout[2],
                sout[0].c_str(), sout[1].c_str(), sout[2].c_str(),
                ys[0].i_, ys[1].i_, ys[2].i_);
    std::printf("ip=%d,%d,%d,%d,%d,%d\n", a1[3], a2[3], a3[3], a4[3], a5[3], a6[3]);
    std::printf("cont=%s dq=%d st=%d us=%d arr=%d grt=%d lrt=%lu\n",
                s_acc.c_str(), dq_ps, st_ad, us_red, arr[3], g_rt, l_rt);
    return 0;
}
