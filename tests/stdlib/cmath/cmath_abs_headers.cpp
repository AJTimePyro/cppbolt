#include <cstdlib>
#include <math.h>
#include <cmath>
#include <cstdio>

int main() {
    std::printf("%d %d %d\n", std::abs(-7), (int)std::abs(-7L), (int)std::abs(-7LL));
    std::printf("%.1f %.1f\n", std::abs(-4.0f), std::abs(-4.0));
    std::printf("%d %d %d\n", ::abs(-3), (int)::labs(-4L), (int)::llabs(-5LL));
    std::printf("%.1f %.1f\n", ::abs(-2.5f), ::abs(-2.5));
    std::printf("%d %d\n", (int)std::signbit(std::abs(-0.0)), (int)std::signbit(std::abs(-0.0f)));
    return 0;
}
