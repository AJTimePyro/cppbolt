use crate::common::{assert_compile_error, run_cpp};

#[test]
fn distinct_base_statics_are_ambiguous_in_constant_expressions() -> Result<(), String> {
    assert_compile_error(
        r#"
struct A { static constexpr int s = 2; };
struct B { static constexpr int s = 3; };
struct D3 : A, B {};
static_assert(D3::s == 2);
int main() {}
"#,
        "not a constant expression",
    )
}

#[test]
fn a_method_hides_an_inherited_static_constant() -> Result<(), String> {
    assert_compile_error(
        r#"
struct A { static constexpr int value = 4; };
struct B : A { void value(); };
static_assert(B::value == 4);
int main() {}
"#,
        "not a constant expression",
    )
}

#[test]
fn using_declaration_selects_a_static_before_layout() -> Result<(), String> {
    let (code, _) = run_cpp(
        r#"
struct A { static constexpr int size = 2; };
struct B { static constexpr int size = 3; };
constexpr int size = 9;
struct Chosen : A, B {
    using B::size;
    static_assert(size == 3);
};
template<int N> struct Check { static constexpr int value = N; };
static_assert(Check<Chosen::size>::value == 3);

template<class T> struct Array : A, B {
    using B::size;
    T data[size];
};
static_assert(sizeof(Array<char>) == 3);
int main() {}
"#,
    )?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn specialization_static_keeps_its_declared_type_and_storage() -> Result<(), String> {
    let (code, _) = run_cpp(
        r#"
namespace ns {
template<class T> struct A { static constexpr int value = 1; };
template<class T> struct B { static constexpr long value = 1; };
template<class T, class U = void> struct Trait : ns::A<T>, ns::B<T> {
    using B<T>::value;
};
}
using Alias = ns::Trait<int>;
template<auto> int storage;
static_assert(Alias::value == 1);
int main() {
    return &storage<Alias::value> == &storage<1L> &&
           &storage<(ns::Trait<int>::value + 0)> == &storage<1L> &&
           &storage<Alias::value> != &storage<1> &&
           &Alias::value == &ns::B<int>::value ? 0 : 1;
}
"#,
    )?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn inherited_trait_constant_in_noexcept_and_sfinae() -> Result<(), String> {
    let (code, _) = run_cpp(
        r#"
#include <type_traits>
template<class T> struct Trait : std::false_type {};
template<> struct Trait<int> : std::true_type {};
template<class T, std::enable_if_t<Trait<T>::value, int> = 0>
int select(T) noexcept(Trait<T>::value) { return 1; }
int select(...) noexcept(false) { return 0; }
using Alias = Trait<int>;
void f() noexcept(Alias::value) {}
static_assert(noexcept(f()));
static_assert(noexcept(select(1)));
static_assert(!noexcept(select(1.0)));
int main() { return select(1) == 1 && select(1.0) == 0 ? 0 : 1; }
"#,
    )?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn repeated_base_paths_share_the_same_static() -> Result<(), String> {
    let (code, _) = run_cpp(
        r#"
struct A { static constexpr int value = 4; static int count; };
int A::count = 1;
struct L : A {};
struct R : A {};
struct D : L, R {};
static_assert(::D::value == 4);
int main() {
    D object;
    ++object.count;
    return &D::count == &A::count && *(&D::count) == 2 ? 0 : 1;
}
"#,
    )?;
    assert_eq!(code, 0);
    Ok(())
}
