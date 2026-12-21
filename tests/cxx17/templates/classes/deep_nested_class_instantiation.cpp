#include <cstdio>
template<class T> struct A {
    struct B {
        struct C { T x; };
        template<class U> struct N { T x; U y; };
        using NT = N<T>;
        template<class V> NT make(V v) { return NT{v, v}; }
        C c;
    };
    template<class U> struct I {
        struct J { T x; U y; };
    };
};
int main() {
    A<int>::B b{{4}};
    A<int>::B::C c{5};
    A<int>::B::NT d = b.make(6);
    A<char>::B::N<int> e{'x', 7};
    A<int>::I<char>::J f{8, 'y'};
    std::printf("%d %d %d %d %c %d %d %c\n", b.c.x, c.x, d.x, d.y, e.x, e.y, f.x, f.y);
}
