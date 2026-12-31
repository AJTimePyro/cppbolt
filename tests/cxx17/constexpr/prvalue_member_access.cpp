#include <iostream>

struct B {
    int x;
    constexpr B(int v) : x(v) {}
};
struct D {
    int x = 7;
};
struct L {
    constexpr operator int() const { return 9; }
};
struct Outer {
    B inner;
    constexpr Outer(int v) : inner(v) {}
};
struct Arr {
    int a[3];
    constexpr Arr() : a{1, 2, 3} {}
};

constexpr B make_b(int v) { return B(v); }
constexpr D make_d() { return D{}; }
constexpr B global_b(5);
constexpr Outer global_o(11);
constexpr int get_x(B b) { return b.x; }
constexpr int fx(const B& b) { return b.x; }
constexpr int gx() { return B{9}.x; }
constexpr int gd() { return D{}.x; }
constexpr int gf() { return make_b(4).x; }

int main() {
    constexpr B b(5);
    static_assert(b.x == 5);
    static_assert(global_b.x == 5);
    static_assert(global_o.inner.x == 11);
    static_assert(D{}.x == 7);
    static_assert(B{9}.x == 9);
    static_assert(B(9).x == 9);
    static_assert(B(L()).x == 9);
    static_assert(make_b(4).x == 4);
    static_assert(make_d().x == 7);
    static_assert(Outer(3).inner.x == 3);
    static_assert(Arr{}.a[1] == 2);
    static_assert(get_x(B{9}) == 9);
    static_assert(fx(B{9}) == 9);
    static_assert(gx() == 9);
    static_assert(gd() == 7);
    static_assert(gf() == 4);
    std::cout << "ok\n";
    return 0;
}
