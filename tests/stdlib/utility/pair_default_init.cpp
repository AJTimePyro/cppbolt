#include <cstdio>
#include <utility>

struct S {
    int a, b;
    S(int t) : a(t), b() {}
};

struct T {
    int a, b;
    T(int t) : a(t), b{} {}
};

struct U {
    int a, b;
    U(int t) : a(t), b(0) {}
};

struct Arr {
    int v[3];
    Arr() : v{} {}
};

template <class A>
struct Pack {
    int a, b;
    template <class... X>
    Pack(int t, X&&... x) : a(t), b(static_cast<X&&>(x)...) {}
};

int main() {
    std::pair<int, int>* p = new std::pair<int, int>(111, 222);
    delete p;
    std::pair<int, int>* q = new std::pair<int, int>;
    std::printf("pair=%d,%d\n", q->first, q->second);
    delete q;

    S s(7);
    T t(8);
    U u(9);
    std::printf("S=%d,%d T=%d,%d U=%d,%d\n", s.a, s.b, t.a, t.b, u.a, u.b);

    Pack<int> pk(5);
    std::printf("pack=%d,%d\n", pk.a, pk.b);

    Arr arr;
    std::printf("arr=%d,%d,%d\n", arr.v[0], arr.v[1], arr.v[2]);
}
