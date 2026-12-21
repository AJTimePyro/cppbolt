#include <cmath>
#include <cstdio>

namespace {
double squares(double a, double b) { return a * a + b * b; }
}

int main() {
    double base = 1.75;
    double step = 0.375;
    for (int i = 0; i < 4; i++) {
        double value = base + step * i;
        std::printf("%.6f %.6f\n", std::sin(value) * std::sin(value) + std::cos(value) * std::cos(value),
                    std::fabs(std::tan(value) - std::sin(value) / std::cos(value)));
    }
    std::printf("%.6f %.6f\n", std::sqrt(squares(3.0, 4.0)), std::exp(std::log(squares(1.5, 2.0))));
    std::printf("%.6f %.6f\n", std::pow(std::exp(1.0), 2.0), std::log(std::pow(2.0, 8.0)));
    double zero = 0.0;
    double inf = 1.0 / zero;
    double nan = zero / zero;
    std::printf("%d %d %d %d\n", (int)std::isnan(std::exp(nan)), (int)std::isinf(std::exp(inf)),
                (int)std::isnan(std::log(-inf)), (int)std::signbit(std::cos(inf) - std::cos(inf)));
    std::printf("%d %d %d\n", (int)std::pow(1.0, nan), (int)std::isnan(std::pow(-1.0, nan)),
                (int)std::isinf(std::pow(-0.0, -3.0)));
    float f = 2.0f;
    std::printf("%.6f %.6f\n", std::sin((double)f), std::pow(f, 2));
    return 0;
}
