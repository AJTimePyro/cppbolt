#include <cstdio>

struct P {
    double x;
    constexpr P(double v) : x(v) {}
};

struct S {
    double d;
    int i;
    P p;
    double arr[2];
    constexpr S(double d, int i, double p, double a, double b)
        : d(d), i(i), p(p), arr{a, b} {}
    constexpr double sum() const { return d + p.x + arr[0] + arr[1]; }
};

struct Base {
    double b;
    constexpr Base(double v) : b(v) {}
};
struct Derived : Base {
    double d;
    constexpr Derived(double v, double w) : Base(v), d(w) {}
};

int check() {
    constexpr S s(2.5, 3, 1.5, 0.25, 0.75);
    static_assert(s.i == 3, "integral field");
    static_assert(s.d == 2.5, "floating field");
    static_assert(s.p.x == 1.5, "nested floating field");
    static_assert(s.arr[1] == 0.75, "floating array element");
    static_assert(s.sum() == 5.0, "floating member call");

    constexpr Derived derived(1.25, 2.25);
    static_assert(derived.b == 1.25 && derived.d == 2.25, "base floating fields");

    constexpr S copy = s;
    static_assert(copy.d == 2.5, "copy initialization");

    {
        constexpr double d = 1.5;
        static_assert(d == 1.5, "shadowing scalar float");
    }
    static_assert(s.d == 2.5, "outer object unchanged");
    static_assert(static_cast<int>(s.d) == 2, "integral conversion from field");
    return static_cast<int>(s.sum());
}

int main() {
    std::printf("%d\n", check());
}
