#include <cstdio>
namespace test {
template<class T> struct Base {
    template<class U> struct N { U value; N(U n) : value(n) {} };
    typedef N<T> NT;
};
template<class T> struct Derived : Base<T> {
    typename Derived::NT make(T v) { return typename Derived::NT{v}; }
    typename Derived::NT echo(const typename Derived::NT& v) { return v; }
};
template<class T> struct Hides : Base<T> {
    using NT = int;
    typename Hides::NT get(T v) { return v; }
};
}
int main() {
    test::Derived<int> a;
    test::Derived<char> b;
    auto x = a.make(7);
    auto y = b.make('x');
    auto z = a.echo(x);
    test::Hides<int> h;
    std::printf("%d %c %d %d\n", x.value, y.value, z.value, h.get(9));
}
