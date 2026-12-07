#include <cmath>
#include <cstdio>
#include <cfenv>

static void report(const char* name) {
    std::printf("%s near=%.1f %.1f %.1f %.1f rint=%.1f lrint=%ld llrint=%lld\n", name,
        std::nearbyint(0.5), std::nearbyint(1.5), std::nearbyint(2.5), std::nearbyint(-1.5),
        std::rint(-2.5), std::lrint(2.5), std::llrint(-2.5));
}

int main() {
    std::fesetround(FE_TONEAREST);
    report("nearest");
    std::fesetround(FE_DOWNWARD);
    report("down");
    std::fesetround(FE_UPWARD);
    report("up");
    std::fesetround(FE_TOWARDZERO);
    report("zero");
    std::fesetround(FE_TONEAREST);

    std::printf("signed-zero near=%.1f trunc=%.1f ceil=%.1f\n",
        std::nearbyint(-0.5), std::trunc(-0.5), std::ceil(-0.5));
    std::printf("suffixes=%.1f %.1f %.1f\n",
        (double)std::nearbyintf(2.5f), (double)std::nearbyintl(3.5L), (double)std::rintf(-0.5f));
    std::printf("integers=%.1f %.1f %ld %lld\n",
        std::nearbyint(7), std::rint(8), std::lrint(9), std::llrint(10));
    std::printf("special=%.1f %.1f\n", std::nearbyint(INFINITY), std::rint(-INFINITY));
    return 0;
}
