#include <cmath>
#include <cstdio>

int main() {
    double xs[6] = {0.5, 1.0, 2.0, -0.75, 3.25, 10.0};
    for (int i = 0; i < 6; i++) {
        std::printf("%.6f %.6f %.6f\n", std::sin(xs[i]), std::cos(xs[i]), std::tan(xs[i]));
    }
    for (int i = 0; i < 6; i++) {
        std::printf("%.6f %.6f\n", std::exp(xs[i]), std::log(xs[i] > 0 ? xs[i] : -xs[i]));
    }
    std::printf("%.6f %.6f %.6f\n", std::pow(2.0, 10.0), std::pow(2.0, -2.0), std::pow(9.0, 0.5));
    std::printf("%.6f %.6f\n", std::pow(2.5f, 3.0f), std::pow(1.5, 2));

    double zero = 0.0;
    double neg_zero = -0.0;
    double inf = 1.0 / zero;
    double nan = zero / zero;
    std::printf("%d %d %d\n", (int)std::sin(zero), (int)std::signbit(std::sin(neg_zero)),
                (int)std::cos(zero));
    std::printf("%d %d %d\n", (int)std::tan(zero), (int)std::signbit(std::tan(neg_zero)),
                (int)std::exp(zero));
    std::printf("%d %d %d\n", (int)std::isnan(std::sin(inf)), (int)std::isnan(std::cos(inf)),
                (int)std::isnan(std::tan(inf)));
    std::printf("%d %d %d\n", (int)std::isinf(std::log(zero)), (int)std::isnan(std::log(-1.0)),
                (int)std::log(1.0));
    std::printf("%d %d\n", (int)std::isinf(std::exp(inf)), (int)std::exp(-inf));
    std::printf("%d %d %d %d\n", (int)std::pow(1.0, inf), (int)std::pow(-1.0, inf),
                (int)std::isnan(std::pow(-1.0, nan)), (int)std::isnan(std::pow(-2.0, 0.5)));
    std::printf("%d %d %d\n", (int)std::isinf(std::pow(zero, -1.0)),
                (int)std::isnan(std::pow(nan, 0.0)), (int)std::pow(nan, 0.0));
    return 0;
}
