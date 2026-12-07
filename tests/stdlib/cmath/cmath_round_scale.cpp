#include <cmath>
#include <cstdio>

int main() {
    double halves[6] = {0.5, 1.5, 2.5, -0.5, -1.5, -2.5};
    for (int i = 0; i < 6; i++) {
        std::printf("%.1f %.1f\n", std::round(halves[i]), std::trunc(halves[i]));
    }
    std::printf("%d %d %d\n", (int)std::signbit(std::round(-0.4)), (int)std::signbit(std::trunc(-0.4)),
                (int)std::signbit(std::round(0.4)));
    std::printf("%.1f %.1f %.1f\n", std::roundf(2.5f), std::round(0.49999999999999994),
                std::round(4503599627370497.0));

    int e = 0;
    double values[5] = {8.0, 0.375, -5.0, 4.9e-324, 0.0};
    for (int i = 0; i < 5; i++) {
        double f = std::frexp(values[i], &e);
        std::printf("%.6f %d\n", f, e);
    }
    std::printf("%.6e %.1f %.1f\n", std::ldexp(1.0, -1074), std::ldexp(1.0, 10), std::ldexp(0.75, -2));
    std::printf("%d %d\n", (int)std::isinf(std::ldexp(1.0, 1024)), std::ldexp(1.0, -1080) == 0.0);
    // Gradual underflow rounds once: 0x1.ffffffffffffbp-2 scaled to the subnormal grid.
    std::printf("%.17g %.17g\n",
                std::ldexp(0.499999999999999722444243843710864894092082977294921875, -1023),
                std::ldexp(1.0, -1075));
    std::printf("%d %d %d\n", std::ldexp(-1.0, -1080) == 0.0,
                (int)std::signbit(std::ldexp(-1.0, -1080)), (int)std::signbit(std::ldexp(-0.0, 5)));
    std::printf("%d %d\n", (int)std::isinf(std::ldexp(1.0, 2000000000)),
                std::ldexp(1.0, -2000000000) == 0.0);

    std::printf("%.6f %.6f %.6f\n", std::hypot(3.0, 4.0), std::hypot(5.0f, 12.0f), std::hypot(1.0, 2.0, 2.0));
    std::printf("%.6f %.6f\n", std::hypot(3, 4), std::hypotf(8.0f, 6.0f));
    std::printf("%.6e %.6e\n", std::hypot(1e308, 1e308), std::hypot(1e-320, 1e-320));
    std::printf("%d %d %d %d\n", (int)sizeof(std::hypot(5.0f, 12.0f)),
                (int)sizeof(std::hypot(5.0f, 12.0)), (int)sizeof(std::hypot(3, 4)),
                (int)sizeof(std::hypot(3.0f, 4.0f, 12.0f)));
    std::printf("%d %d %d %d\n", (int)sizeof(std::round(1.5f)), (int)sizeof(std::round(1)),
                (int)sizeof(std::frexp(1.5f, &e)), (int)sizeof(std::ldexp(1, 2)));
    std::printf("%d %d %d\n", (int)std::isinf(std::hypot(INFINITY, NAN)),
                (int)std::isnan(std::hypot(NAN, 1.0)), (int)std::signbit(std::hypot(-0.0, 0.0)));
    double tiny = 4.9406564584124654e-324;
    float tinyf = 1.4012984643248171e-45f;
    std::printf("%d %d %d %d\n", (int)(std::hypot(tiny, tiny) / tiny),
                (int)(std::hypot(tiny, tiny, tiny) / tiny),
                (int)(std::hypotf(tinyf, tinyf) / tinyf),
                (int)(std::hypot(tinyf, tinyf, tinyf) / tinyf));
    std::printf("%d %d %d\n", (int)std::isnan(std::hypot(0.0, NAN)),
                (int)std::isnan(std::hypot(NAN, 0.0)), (int)std::isnan(std::hypotf(0.0f, NAN)));
    std::printf("%d %d\n", (int)std::isinf(std::hypot(INFINITY, NAN)),
                (int)std::isnan(std::hypot(NAN, 1.0, NAN)));
    return 0;
}
