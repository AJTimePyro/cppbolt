#include <cstdio>

// A user-defined conversion feeding a constructor parameter must be
// evaluated in constant expressions for base, member, brace-global,
// and local-variable shapes alike (values pinned to clang/litmus).
struct L {
    constexpr operator int() const { return 9; }
};
struct B {
    int x;
    constexpr B(int v) : x(v) {}
};
struct D : B {
    constexpr D() : B(L()) {}
};
struct M {
    B b;
    constexpr M() : b(L()) {}
};
struct P : B {
    constexpr P(L l) : B(l) {}
};

constexpr D d{};
constexpr M m{};
constexpr B bg{L()};
constexpr P p{L()};
L l{};
constexpr B bn(l);
constexpr int gx = l;

constexpr int local_direct() {
    L local{};
    int x = local;
    return x;
}

static_assert(d.x == 9, "base conversion");
static_assert(m.b.x == 9, "member conversion");
static_assert(bg.x == 9, "brace-global conversion");
static_assert(p.x == 9, "parameter conversion");
static_assert(bn.x == 9, "named-global conversion");
static_assert(gx == 9, "global int conversion");
static_assert(local_direct() == 9, "local conversion");

int main() {
    B b{L()};
    L runtime_l{};
    B named(runtime_l);
    std::printf("%d %d %d %d %d %d %d\n", d.x, m.b.x, bg.x, p.x, bn.x, b.x,
                named.x);
    return 0;
}
