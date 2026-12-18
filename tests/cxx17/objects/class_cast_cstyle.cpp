#include <cstdio>

struct B { int x; };

struct C {
    int a;
    double d;
    C(const B& o) : a(o.x + 100), d(0.5) { std::printf("C(B)\n"); }
};

struct A {
    int v;
    A(int x) : v(x) { std::printf("A(int)\n"); }
};

int main() {
    B b{7};
    C c = (C)b;
    std::printf("c=%d d=%g\n", c.a, c.d);
    A a = static_cast<A>(6);
    std::printf("%d\n", a.v);
    A a2 = (A)5;
    std::printf("%d\n", a2.v);
    return 0;
}
