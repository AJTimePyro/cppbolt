#include <cmath>
#include <cstdio>

struct Convertible {
    operator double() const { return 2.5; }
};

int main() {
    // Any integer operand promotes the comparison to double.
    std::printf("%d %d %d\n", (int)std::isgreater(16777217, 16777216.0f),
                (int)std::isless(-1, 1U),
                (int)std::isgreater(9007199254740993LL, 9007199254740992LL));
    // float with float compares in float; double compares in double.
    std::printf("%d %d %d %d\n", (int)std::isgreater(16777217.0f, 16777216.0f),
                (int)std::isgreater(16777217.0, 16777216.0),
                (int)std::islessgreater(1, 1), (int)std::isgreaterequal(1, 1));
    std::printf("%d %d %d %d\n", (int)std::islessequal(2, 1), (int)std::isunordered(1, 2),
                (int)std::isunordered(NAN, 2), (int)std::isunordered(1, NAN));
    // Predicates return bool; fpclassify keeps returning int.
    std::printf("%d %d %d %d %d\n", (int)sizeof(std::isfinite(1.0f)), (int)sizeof(std::isinf(1)),
                (int)sizeof(std::isnan(1.0)), (int)sizeof(std::isnormal(1)),
                (int)sizeof(std::signbit(1.0)));
    std::printf("%d %d %d\n", (int)sizeof(std::isgreater(1.0f, 2.0f)),
                (int)sizeof(std::isunordered(1, 2)), (int)sizeof(std::fpclassify(1)));
    // User-defined conversions still reach the float/double overloads.
    std::printf("%d %d\n", (int)std::isgreater(Convertible(), 1.0), (int)std::isnan(Convertible()));
    return 0;
}
