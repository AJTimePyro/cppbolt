#include <cmath>
#include <math.h>
#include <cstdio>

namespace {
struct Sample {
    double v;
    int expected_class;
};

int count_matching(const Sample* samples, int n, int want) {
    int hits = 0;
    for (int i = 0; i < n; i++) {
        if (std::fpclassify(samples[i].v) == want) {
            hits++;
        }
    }
    return hits;
}
}

int main() {
    double inf = INFINITY;
    double nan = NAN;
    Sample samples[7] = {
        {0.0, FP_ZERO},
        {-1.0, FP_NORMAL},
        {inf, FP_INFINITE},
        {-inf, FP_INFINITE},
        {nan, FP_NAN},
        {1.0e-320, FP_SUBNORMAL},
        {1.0e300, FP_NORMAL},
    };
    std::printf("%d %d %d %d %d\n", count_matching(samples, 7, FP_ZERO),
                count_matching(samples, 7, FP_NORMAL), count_matching(samples, 7, FP_INFINITE),
                count_matching(samples, 7, FP_NAN), count_matching(samples, 7, FP_SUBNORMAL));
    int mismatches = 0;
    for (int i = 0; i < 7; i++) {
        if (fpclassify(samples[i].v) != samples[i].expected_class) {
            mismatches++;
        }
    }
    std::printf("%d\n", mismatches);
    std::printf("%d %d %d\n", (int)::isnan(nan), (int)::isinf(inf), (int)::isfinite(1.0));
    std::printf("%d %d\n", (int)::signbit(-nan), (int)::signbit(nan));
    std::printf("%d %d\n", (int)::islessgreater(1.0, nan), (int)::islessgreater(1.0, 2.0));
    float f = -0.0f;
    std::printf("%d %d\n", (int)std::signbit(f), std::fpclassify(f));
    long long big = -9000000000LL;
    std::printf("%d %d\n", std::fpclassify(big), (int)std::signbit(big));
    return 0;
}
