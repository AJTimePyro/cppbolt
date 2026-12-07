#include <cmath>
#include <cstdio>
#include <cfenv>

int main() {
    const int modes[4] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    const char* names[4] = {"nearest", "down", "up", "zero"};
    const double values[5] = {0.5, 1.5, 2.5, -1.5, -2.5};

    for (int i = 0; i < 4; ++i) {
        std::fesetround(modes[i]);
        std::printf("%s:", names[i]);
        for (int j = 0; j < 5; ++j) {
            std::printf(" %.1f", std::nearbyint(values[j]));
        }
        std::printf(" | %ld %lld\n", std::lrint(2.5), std::llrint(-2.5));
    }
    std::fesetround(FE_TONEAREST);
    return 0;
}
