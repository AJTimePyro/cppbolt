//! Regression tests for C++17 member structured bindings, template array decay,
//! and member range-based for loops.

use crate::common;

use common::run_cpp;

#[test]
fn structured_binding_in_member_function() -> Result<(), String> {
    let source = r#"
struct Pair {
    int first;
    int second;
};

struct Test {
    int sum() {
        Pair p{10, 20};
        auto [a, b] = p;
        return a + b;
    }
};

int main() {
    Test t;
    return t.sum() == 30 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "Test::sum() must return 30");
    Ok(())
}

#[test]
fn structured_binding_by_reference_in_member_function() -> Result<(), String> {
    let source = r#"
struct Pair {
    int first;
    int second;
};

struct Test {
    int mutate_and_sum() {
        Pair p{10, 20};
        auto& [a, b] = p;
        a += 5;
        b += 15;
        const auto& [ca, cb] = p;
        return ca + cb;
    }
};

int main() {
    Test t;
    return t.mutate_and_sum() == 50 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "Test::mutate_and_sum() must return 50");
    Ok(())
}

#[test]
fn structured_binding_free_function_baseline() -> Result<(), String> {
    let source = r#"
struct Pair {
    int first;
    int second;
};

int free_sum() {
    Pair p{10, 20};
    auto [a, b] = p;
    return a + b;
}

int main() {
    return free_sum() == 30 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "free_sum() must return 30");
    Ok(())
}

#[test]
fn std_sort_array_decay() -> Result<(), String> {
    let source = r#"
#include <algorithm>

int main() {
    int values[] = {5, 2, 4, 1, 3};
    std::sort(values, values + 5);
    return values[0] == 1 && values[4] == 5 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "std::sort must sort array correctly");
    Ok(())
}

#[test]
fn user_defined_template_iterator_decay() -> Result<(), String> {
    let source = r#"
template <typename Iter>
int count_elements(Iter first, Iter last) {
    int count = 0;
    while (first != last) {
        ++count;
        ++first;
    }
    return count;
}

int main() {
    int arr[] = {10, 20, 30, 40};
    int c1 = count_elements(arr, arr + 4);
    int* ptr = arr;
    int c2 = count_elements(ptr, ptr + 4);
    return (c1 == 4 && c2 == 4) ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "count_elements must deduce int* for both array and pointer"
    );
    Ok(())
}

#[test]
fn template_reference_parameter_retains_array_type() -> Result<(), String> {
    let source = r#"
template <typename T>
bool is_same_size(const T& a, const T& b) {
    return sizeof(a) == sizeof(b);
}

int main() {
    int arr1[5];
    int arr2[5];
    return is_same_size(arr1, arr2) ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "const T& parameter must retain array type in deduction"
    );
    Ok(())
}

#[test]
fn range_for_in_member_function_nsdmi() -> Result<(), String> {
    let source = r#"
struct Container {
    int values[3] = {10, 20, 30};

    int sum() {
        int result = 0;

        for (int value : values) {
            result += value;
        }

        return result;
    }
};

int main() {
    Container c;
    return c.sum() == 60 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "Container::sum() with NSDMI array must return 60");
    Ok(())
}

#[test]
fn range_for_in_member_function_ctor_init() -> Result<(), String> {
    let source = r#"
struct Container {
    int values[3];

    Container() {
        values[0] = 10;
        values[1] = 20;
        values[2] = 30;
    }

    int sum() {
        int result = 0;

        for (int value : values) {
            result += value;
        }

        return result;
    }
};

int main() {
    Container c;
    return c.sum() == 60 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "Container::sum() with ctor init must return 60");
    Ok(())
}

#[test]
fn range_for_in_member_function_container_iterators() -> Result<(), String> {
    let source = r#"
#include <vector>

struct Processor {
    std::vector<int> items;

    int total() {
        int sum = 0;
        for (int x : items) {
            sum += x;
        }
        return sum;
    }
};

int main() {
    Processor p;
    p.items.push_back(10);
    p.items.push_back(20);
    p.items.push_back(30);
    return p.total() == 60 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "Processor::total() over std::vector must return 60"
    );
    Ok(())
}

#[test]
fn range_for_free_function_baseline() -> Result<(), String> {
    let source = r#"
int sum_array() {
    int values[3] = {10, 20, 30};
    int result = 0;
    for (int v : values) {
        result += v;
    }
    return result;
}

int main() {
    return sum_array() == 60 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "sum_array() free function must return 60");
    Ok(())
}

#[test]
fn member_function_auto_return_type_deduction() -> Result<(), String> {
    let source = r#"
struct Calculator {
    auto add(int a, int b) {
        return a + b;
    }
};

int main() {
    Calculator c;
    return c.add(15, 27) == 42 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "Calculator::add() with auto return must return 42");
    Ok(())
}

#[test]
fn array_member_of_structs_nested_brace_init() -> Result<(), String> {
    let source = r#"
struct Point {
    int x;
    int y;
};

struct Canvas {
    Point pts[2] = {{10, 20}, {30, 40}};
};

int main() {
    Canvas c;
    return (c.pts[0].x == 10 && c.pts[0].y == 20 && c.pts[1].x == 30 && c.pts[1].y == 40) ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "Canvas::pts array of structs with nested brace init must initialize members"
    );
    Ok(())
}

#[test]
fn include_directive_without_space_before_header() -> Result<(), String> {
    let source = r#"
#include<iostream>
using namespace std;

int findSum(int n)
{
    return n * (n + 1) / 2;
}

int main()
{
    int n = 5;
    cout << findSum(n);
    return findSum(n) == 15 ? 0 : 1;
}
"#;
    let (code, stdout) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "#include<iostream> must be accepted like #include <iostream>"
    );
    assert_eq!(stdout, "15");
    Ok(())
}

#[test]
fn range_for_const_reference_inside_function_template() -> Result<(), String> {
    let source = r#"
#include <array>

template <typename T, int N>
int sum_all(const std::array<T, N>& values) {
    int sum = 0;
    for (const T& value : values) {
        sum += value;
    }
    return sum;
}

int main() {
    std::array<int, 3> values = {10, 20, 30};
    return sum_all(values) == 60 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "const T& range-for must be substituted inside a function template"
    );
    Ok(())
}

#[test]
fn range_for_vector_inside_function_template() -> Result<(), String> {
    let source = r#"
#include <vector>

template <typename T>
int sum_all(const std::vector<T>& values) {
    int sum = 0;
    for (const T& value : values) {
        sum += value;
    }
    return sum;
}

int main() {
    std::vector<int> values;
    values.push_back(10);
    values.push_back(20);
    values.push_back(30);
    return sum_all(values) == 60 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "const T& range-for over std::vector must work in a function template"
    );
    Ok(())
}

#[test]
fn template_body_substitutes_switch_and_structured_binding() -> Result<(), String> {
    let source = r#"
struct Pair {
    int first;
    int second;
};

template <typename T>
int pick(T value) {
    auto [a, b] = Pair{value, value + 1};
    switch (b - a) {
        case 1:
            return a + b;
        default:
            return 0;
    }
}

int main() {
    return pick(20) == 41 ? 0 : 1;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "template statement substitution must cover switch and structured bindings"
    );
    Ok(())
}

#[test]
fn template_template_formal_nontype_conversion_on_placeholder() -> Result<(), String> {
    // Follows C++17 [temp.arg.nontype] converted constant expressions on the
    // template-template parameter's formal parameter type (matching GCC;
    // Clang applies C++26 P3310/P3579 rules here and diverges).
    let source = r#"
struct Constants {
    static constexpr long seven = 7L;
};

template <auto Value>
struct Any {};

template <template <int> class Family>
struct UseInt {
    using type = Family<7L>;
};

template <template <int> class Family>
struct UseStatic {
    using type = Family<Constants::seven>;
};

template <template <short> class Family>
struct UseShort {
    using type = Family<7>;
};

template <class A, class B>
constexpr bool same = false;

template <class A>
constexpr bool same<A, A> = true;

static_assert(same<UseInt<Any>::type, Any<7>>);
static_assert(same<UseStatic<Any>::type, Any<7>>);
static_assert(same<UseShort<Any>::type, Any<static_cast<short>(7)>>);

int main() {
    return 0;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(
        code, 0,
        "template-template substitution must convert non-type arguments using the formal parameter type"
    );
    Ok(())
}

#[test]
fn allocation_and_construction_fallbacks() -> Result<(), String> {
    let (status, _) = run_cpp(
        r#"
int destroyed;
struct alignas(16) Aligned {
    int data[8];
    Aligned() { data[7] = 42; }
};
struct Throwing {
    Throwing() { throw 1; }
    ~Throwing() { ++destroyed; }
};
double sum = 1 + 2;
int main() {
    Aligned* null = nullptr;
    delete null;
    Aligned* p = new Aligned;
    int last = p->data[7];
    delete p;
    try { new Throwing[4]; } catch (int) {
        return last == 42 && sum == 3 && destroyed == 0 ? 0 : 1;
    }
    return 2;
}
"#,
    )?;
    assert_eq!(status, 0);
    Ok(())
}

#[test]
fn constexpr_member_and_reference_effects_in_value_context() -> Result<(), String> {
    let (status, _) = run_cpp(
        r#"
struct Counter {
    int count;
    constexpr Counter(int n) : count(n) {}
    constexpr int bump(int& n) {
        int count = 42;
        ++this->count;
        ++n;
        return this->count;
    }
    constexpr void stop() { ++count; return; ++count; }
};
constexpr int test() {
    Counter c(1);
    int n = 4;
    int value = c.bump(n);
    c.stop();
    int values[2] = {0, 0};
    int index = 0;
    values[index++] = c.count;
    return values[0]*100 + n*10 + value + index;
}
static_assert(test() == 353);
int main() {}
"#,
    )?;
    assert_eq!(status, 0);
    Ok(())
}

#[test]
fn constexpr_rejects_undefined_operations() {
    for condition in ["2147483647 + 1", "(int)1e30", "read_past_end() == 3"] {
        let source = format!(
            "constexpr int read_past_end() {{ int x = 3; int* p = &x; return *(p + 99); }}
             static_assert({condition}); int main() {{}}"
        );
        let error = run_cpp(&source).err().unwrap_or_default();
        assert!(
            error.contains("not a constant expression"),
            "{condition}: {error}"
        );
    }
}

#[test]
fn trailing_default_template_arg_deduction() -> Result<(), String> {
    let positive = r#"
template <typename T, typename U = int>
struct Box {};

template <typename T>
int take_default(Box<T>) {
    return 7;
}

int main() {
    Box<double> b;
    return take_default(b) == 7 ? 0 : 1;
}
"#;
    let (status, _) = run_cpp(positive)?;
    assert_eq!(status, 0);

    let negative = r#"
template <typename T, typename U = int>
struct Box {};

template <typename T>
int take_default(Box<T>) {
    return 7;
}

int main() {
    Box<double, long> b;
    return take_default(b);
}
"#;
    let err = run_cpp(negative).err().unwrap_or_default();
    assert!(
        err.contains("non-default trailing template argument"),
        "unexpected error: {err}"
    );
    Ok(())
}

#[test]
fn namespace_constants_fold_in_static_asserts_and_template_args() -> Result<(), String> {
    let source = r#"
namespace A {
constexpr int x = 3;
struct S { int a; };
constexpr S s{x + 1};
constexpr int arr[2] = {x, x + 3};
template <int> struct B {};
B<x> bx;
struct C { static_assert(x == 3, "class namespace"); };
static_assert(x == 3, "scalar");
static_assert(s.a == 4, "object");
static_assert(arr[0] == 3 && arr[1] == 6, "array");
}
namespace B {
constexpr int x = 2;
static_assert(x == 2, "shadowed namespace");
}
int main() { return 0; }
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn constructor_overload_selection_in_returns_and_noexcept() -> Result<(), String> {
    let (status, _) = run_cpp(
        r#"
namespace N {
int default_increment() noexcept { return 2; }
struct Result {
    int value;
    explicit Result(int): value(1) {}
    Result(double v, int increment = default_increment()) noexcept: value((int)v + increment) {}
};
Result make() { return 3; }
}
static_assert(!noexcept(N::Result(1)));
static_assert(noexcept(N::Result(1.0)));
int main() { return N::make().value == 5 ? 0 : 1; }
"#,
    )?;
    assert_eq!(status, 0);
    Ok(())
}

#[test]
fn traits_respect_destructor_access_and_assignment_receivers() -> Result<(), String> {
    let (status, _) = run_cpp(
        r#"
#include <type_traits>
namespace A { struct D { ~D() = delete; }; }
namespace B { struct D { ~D() {} }; }
class Private { ~Private() {} };
struct Lvalue { void operator=(int) & {} };
struct Const { void operator=(int) const {} };
static_assert(!std::is_destructible<A::D>::value);
static_assert(std::is_destructible<B::D>::value);
static_assert(!std::is_destructible<Private>::value);
static_assert(std::is_destructible<Private&>::value);
static_assert(std::is_assignable<Const const&, int>::value);
static_assert(std::is_assignable<Lvalue&, int>::value);
static_assert(std::is_assignable<Lvalue&, Lvalue>::value);
static_assert(!std::is_assignable<Lvalue, int>::value);
static_assert(!std::is_swappable<void>::value);
static_assert(std::is_swappable<int>::value);
int main() {}
"#,
    )?;
    assert_eq!(status, 0);
    Ok(())
}

#[test]
fn constexpr_float_calls_share_typed_locals_and_control_flow() -> Result<(), String> {
    let (status, _) = run_cpp(
        r#"
constexpr int increment(int value) { return value + 1; }
constexpr double read_step(const double& step) { return step; }
constexpr double sum(int terms, double step = 0.5) {
    double total = 0.0;
    for (int i = 0; i < terms; ++i) {
        if (step && i >= 0) total += read_step(step);
    }
    return !step ? total + 2 : total + increment(1);
}
static_assert(sum(3) == 3.5);
static_assert(sum(3, 0.0) == 2.0);
int main() {}
"#,
    )?;
    assert_eq!(status, 0);
    Ok(())
}

#[test]
fn falling_off_main_returns_zero_after_allocation() -> Result<(), String> {
    let source = r#"
int main() {
    int* p = new int[4]();
    delete[] p;
}
"#;
    let (code, _) = run_cpp(source)?;
    assert_eq!(code, 0, "main must return 0 when it falls off the end");
    Ok(())
}
