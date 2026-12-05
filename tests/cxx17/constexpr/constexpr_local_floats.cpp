#include <cstdio>

constexpr double twice(double value) { return value * 2.0; }

int check() {
    constexpr double d = 2.5;
    static_assert(d == 2.5, "local constexpr double");
    static_assert(twice(d) == 5.0, "call with local float");
    static_assert(static_cast<int>(d) == 2, "float to integer conversion");

    {
        constexpr double d = 1.5;
        static_assert(d == 1.5, "inner scope");
    }
    static_assert(d == 2.5, "outer scope restored");

    constexpr float f = 1.25f;
    static_assert(f == 1.25f, "local constexpr float");
    constexpr double sum = d + f;
    static_assert(sum == 3.75, "chained local floats");
    return static_cast<int>(sum);
}

int main() {
    std::printf("%d\n", check());
}
