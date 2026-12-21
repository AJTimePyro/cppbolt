#include <math.h>
#include <cmath>
#include <cstdio>

static_assert(HUGE_VAL > 0.0, "HUGE_VAL is positive");
static_assert(NAN != NAN, "NAN is unordered");
static_assert(INFINITY > 0.0f, "INFINITY is positive");
int g_bound[(HUGE_VAL > 0.0) ? 1 : -1];

int main() {
    double values[10];
    values[0] = 0.0;
    values[1] = -0.0;
    values[2] = 1.5;
    values[3] = -1.5;
    values[4] = HUGE_VAL;
    values[5] = -HUGE_VAL;
    values[6] = NAN;
    values[7] = 4.9e-324;
    values[8] = 2.2250738585072014e-308;
    values[9] = 1e-310;
    for (int i = 0; i < 10; i++) {
        double v = values[i];
        std::printf("%d %d %d %d %d %d\n", fpclassify(v), (int)isfinite(v), (int)isinf(v),
                    (int)isnan(v), (int)isnormal(v), (int)signbit(v));
    }

    float fvalues[6];
    fvalues[0] = 0.0f;
    fvalues[1] = -0.0f;
    fvalues[2] = 1.5f;
    fvalues[3] = HUGE_VALF;
    fvalues[4] = NAN;
    fvalues[5] = 1.4e-45f;
    for (int i = 0; i < 6; i++) {
        float v = fvalues[i];
        std::printf("%d %d %d %d %d %d\n", fpclassify(v), (int)isfinite(v), (int)isinf(v),
                    (int)isnan(v), (int)isnormal(v), (int)signbit(v));
    }

    std::printf("%d %d %d\n", std::fpclassify(7), (int)std::signbit(-7), (int)std::isnormal(-7));
    std::printf("%d %d %d %d\n", (int)std::isgreater(3, 2.5), (int)std::isless(2, 2.5),
                (int)std::isunordered(1, 2), (int)std::isgreater(1, 2));
    std::printf("%d %d %d\n", (int)std::isgreaterequal(2.0, 2.0), (int)std::islessequal(2.0, 1.0),
                (int)std::islessgreater(2.0, 1.0));
    std::printf("%d %d %d\n", (int)::isgreater(NAN, 1.0), (int)::islessequal(NAN, 1.0),
                (int)::isunordered(NAN, 1.0));
    std::printf("%d %d %d %d %d\n", FP_NAN, FP_INFINITE, FP_ZERO, FP_SUBNORMAL, FP_NORMAL);
    std::printf("%d\n", (int)sizeof(g_bound));
    return 0;
}
