#include <cmath>
#include <cstdio>

namespace {
double scale_sum(double x, double y, double z) {
    return std::hypot(x, y, z);
}
}

int main() {
    double mid = 2.0;
    std::printf("%.1f %.1f\n", std::round(mid + 0.5), std::round(-(mid + 0.5)));
    std::printf("%.1f %.1f\n", std::trunc(mid + 0.75), std::trunc(-(mid + 0.75)));

    int e = 0;
    double parts[4] = {std::frexp(48.0, &e), std::frexp(-0.125, &e), std::frexp(1e-310, &e),
                       std::frexp(1024.0, &e)};
    for (int i = 0; i < 4; i++) {
        int ex = 0;
        double f = std::frexp(parts[i] == 0.0 ? 1.0 : parts[i], &ex);
        std::printf("%.6f %d\n", f, ex);
    }
    std::printf("%.1f %.1f\n", std::ldexp(3.0, 5), std::ldexp(-2.5, 3));
    std::printf("%d\n", (int)std::isfinite(std::ldexp(1.0, -1023)));

    std::printf("%.6f %.6f\n", scale_sum(2.0, 3.0, 6.0), std::hypot(8.0f, 15.0f));
    std::printf("%.6e\n", std::hypot(1e-300, 1e-300, 1e-300));
    std::printf("%d %d %d\n", (int)sizeof(std::round(2.5f)), (int)sizeof(std::trunc(2.5f)),
                (int)sizeof(std::hypot(6.0f, 8.0f)));
    std::printf("%d %d\n", (int)std::isinf(std::hypot(INFINITY, NAN)),
                (int)(std::hypot(0.0, -0.0) == 0.0));
    return 0;
}
