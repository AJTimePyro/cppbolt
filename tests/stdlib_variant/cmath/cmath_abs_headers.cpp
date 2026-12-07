#include <math.h>
#include <cstdlib>
#include <cmath>
#include <cstdio>

int main() {
    double d = -3.5;
    float f = -2.5f;
    std::printf("%.1f %.1f %.1f\n", abs(d), abs(f), fabs(d));
    std::printf("%d %d %d\n", abs(-5), (int)labs(-6L), (int)llabs(-7LL));
    std::printf("%d %d %d\n", std::abs(-1), (int)std::abs(-1L), (int)std::abs(-1LL));
    std::printf("%.1f %.1f\n", std::abs(-1.5f), std::abs(-1.5));
    return 0;
}
