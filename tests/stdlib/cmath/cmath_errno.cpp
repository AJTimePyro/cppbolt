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
volatile double neg_one = -1.0;
volatile double zero = 0.0;
volatile double minus_two = -2.0;
volatile double half = 0.5;
volatile double two = 2.0;
volatile double thousand = 1000.0;
volatile double huge = 1.5e308;
volatile int shift_up = 2000;
volatile int shift_down = -1080;

int main() {
    errno = 0;
    double v = std::sqrt(neg_one);
    std::printf("sqrt(-1) nan=%d errno=%s\n", (int)std::isnan(v), error_name(errno));

    errno = 0;
    v = std::log(neg_one);
    std::printf("log(-1) nan=%d errno=%s\n", (int)std::isnan(v), error_name(errno));

    errno = 0;
    v = std::log(zero);
    std::printf("log(0) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::exp(thousand);
    std::printf("exp(1000) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::exp(-thousand);
    std::printf("exp(-1000) zero=%d errno=%s\n", (int)(v == 0.0), error_name(errno));

    errno = 0;
    v = std::pow(minus_two, half);
    std::printf("pow(-2,0.5) nan=%d errno=%s\n", (int)std::isnan(v), error_name(errno));

    errno = 0;
    v = std::pow(huge, two);
    std::printf("pow(1.5e308,2) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::ldexp(1.0, shift_up);
    std::printf("ldexp(1,2000) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::ldexp(1.0, shift_down);
    std::printf("ldexp(1,-1080) zero=%d errno=%s\n", (int)(v == 0.0), error_name(errno));

    errno = 0;
    v = std::hypot(huge, huge);
    std::printf("hypot(1.5e308) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::fdim(1.0 / zero, 1.0);
    std::printf("fdim(inf,1) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::fdim(huge, -huge);
    std::printf("fdim(max,-max) inf=%d errno=%s\n", (int)std::isinf(v), error_name(errno));

    errno = 0;
    v = std::sin(1.0 / zero);
    std::printf("sin(inf) nan=%d errno=%s\n", (int)std::isnan(v), error_name(errno));

    errno = 0;
    v = std::sqrt(zero);
    std::printf("sqrt(0) zero=%d errno=%s\n", (int)(v == 0.0), error_name(errno));

    std::printf("math_errhandling errno-bit=%d\n", (int)((math_errhandling & MATH_ERRNO) != 0));
    return 0;
}
