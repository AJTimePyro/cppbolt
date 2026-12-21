#include <cmath>
#include <cstdio>

int main() {
    long double x = 2.25L;
    std::printf("%.4f %.4f %.4f\n",
        (double)std::sqrt(x), (double)std::sqrtl(x), (double)std::sqrt(2.25L));
    std::printf("%.4f %.4f\n", (double)std::fabs(-3.5L), (double)std::fabsl(-3.5L));
    std::printf("%.4f %.4f\n", (double)std::floor(-2.5L), (double)std::ceil(-2.5L));
    std::printf("%.4f\n", (double)std::pow(2.0L, 10.0L));
    std::printf("%.4f\n", (double)std::pow(2.0f, 10.0L));
    std::printf("%.4f\n", (double)std::sin(0.0L));
    std::printf("%.4f\n", (double)std::hypot(3.0L, 4.0L));
    std::printf("%.4f\n", (double)std::hypot(3.0f, 4.0L));
    std::printf("%.4f\n", (double)std::hypot(2.0L, 3.0L, 6.0L));
    std::printf("%d %d %d\n", (int)std::isfinite(x), (int)std::isnan(x), (int)std::isinf(x));
    std::printf("%d %d\n",
        (int)std::isgreater(1.0L, 2.0), (int)std::isgreaterequal(2.0, 2.0L));
    std::printf("%d\n", (int)std::signbit(-0.0L));
    std::printf("%.4f\n", (double)std::abs(-1.5L));
    std::printf("%d\n", (int)std::isinf(HUGE_VALL));
    std::printf("%d\n", (int)__cpp_lib_hypot);
    return 0;
}
