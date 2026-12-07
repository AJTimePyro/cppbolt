#include <cmath>
#include <cstdio>
#include <cerrno>

static const char* error_name(int e) {
    if (e == 0) return "none";
    if (e == EDOM) return "EDOM";
    if (e == ERANGE) return "ERANGE";
    return "other";
}

// volatile keeps the native compilers from folding these calls away.
volatile float hundred = 100.0f;
volatile float minus_hundred = -100.0f;
volatile float minus_110 = -110.0f;
volatile float ten20 = 1e20f;
volatile float huge = 3e38f;
volatile int shift_up = 200;
volatile int shift_down = -200;

int main() {
    errno = 0;
    float v = std::exp(hundred);
    std::printf("expf(100) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::exp(minus_hundred);
    std::printf("expf(-100) nonzero=%d errno=%s\n", (int)(v != 0.0f), error_name(errno));

    errno = 0;
    v = std::exp(minus_110);
    std::printf("expf(-110) zero=%d errno=%s\n", (int)(v == 0.0f), error_name(errno));

    errno = 0;
    v = std::ldexp(1.0f, shift_up);
    std::printf("ldexpf(200) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::ldexp(1.0f, shift_down);
    std::printf("ldexpf(-200) zero=%d errno=%s\n", (int)(v == 0.0f), error_name(errno));

    errno = 0;
    v = std::pow(ten20, 2.0f);
    std::printf("powf(1e20,2) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::hypot(huge, huge);
    std::printf("hypotf(3e38) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::exp(1.0f);
    std::printf("expf(1) finite=%d errno=%s\n", (int)std::isfinite(v), error_name(errno));
    return 0;
}
