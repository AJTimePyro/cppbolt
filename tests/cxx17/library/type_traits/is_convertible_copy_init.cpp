#include <cstdio>
#include <string>
#include <type_traits>

// is_convertible uses copy-initialization semantics: exactly one
// user-defined conversion. Two chained conversions (through a
// constructor parameter or out of a conversion operator into another
// constructor) do not count, even though the target is directly
// callable with the source argument.
struct Src {};
template <class U>
struct B {
    template <class V>
    B(V) {}
};
struct A {
    A(B<int>) {}
};
struct Direct {
    Direct(Src) {}
};
struct Base {
    int x;
};
struct Derived : Base {};
struct FromBase {
    FromBase(Base) {}
};
struct Conv {
    operator int() const { return 1; }
};
struct ToInt {
    ToInt(int) {}
};
struct Expl {
    explicit Expl(Src) {}
};
struct Del {
    Del(Src) = delete;
    Del() = default;
};

int main() {
    std::printf("%d%d%d%d%d%d%d%d%d%d%d%d\n",
                (int)std::is_convertible<Src, A>::value,
                (int)std::is_convertible<Src, Direct>::value,
                (int)std::is_convertible<Derived, FromBase>::value,
                (int)std::is_convertible<Derived, Base>::value,
                (int)std::is_convertible<Conv, int>::value,
                (int)std::is_convertible<Conv, ToInt>::value,
                (int)std::is_convertible<const char*, std::string>::value,
                (int)std::is_convertible<int, std::string>::value,
                (int)std::is_convertible<Src, B<int>>::value,
                (int)std::is_convertible<B<int>, A>::value,
                (int)std::is_convertible<Src, Expl>::value,
                (int)std::is_convertible<Src, Del>::value);
    return 0;
}
