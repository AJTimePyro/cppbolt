#include <cmath>
#include <cstdio>

int main() {
    float f = 0.5f;
    // C++17 keeps float arguments in single precision.
    std::printf("%d %d %d %d %d %d\n", (int)sizeof(std::sin(f)), (int)sizeof(std::cos(f)),
                (int)sizeof(std::tan(f)), (int)sizeof(std::exp(f)), (int)sizeof(std::log(f)),
                (int)sizeof(std::pow(f, f)));
    // Integer or mixed operands promote to double.
    std::printf("%d %d %d %d\n", (int)sizeof(std::sin(1)), (int)sizeof(std::pow(f, 2)),
                (int)sizeof(std::pow(2, f)), (int)sizeof(std::pow(2, 3)));
    std::printf("%.6f %.6f %.6f\n", std::sin(f), std::cos(f), std::tan(f));
    std::printf("%.6f %.6f %.6f\n", std::sinf(0.25f), std::expf(1.0f), std::logf(2.0f));
    std::printf("%.6f %.6f %.6f\n", std::powf(2.0f, 10.0f), std::pow(2.5f, 3.0f), std::pow(2, 0.5f));
    float zero = 0.0f;
    float inf = 1.0f / zero;
    float nan = zero / zero;
    std::printf("%d %d %d %d\n", (int)std::powf(1.0f, inf), (int)std::powf(-1.0f, inf),
                (int)std::isinf(std::powf(2.0f, inf)), (int)std::powf(nan, 0.0f));
    std::printf("%d %d %d\n", (int)std::signbit(std::sinf(-0.0f)),
                (int)std::signbit(std::sin(-0.0f)), (int)std::isnan(std::tanf(inf)));
    float (*sinf_ptr)(float) = std::sinf;
    std::printf("%.6f %.6f\n", sinf_ptr(0.5f), std::sin(0.5f));
    return 0;
}
