#include <cmath>
#include <cstdio>

static const double xs[] = {0.25, 0.5, 1.0, 2.0};

static void circular(double x) {
    if (x > 1.0) {
        std::printf("x=%g acos-nan=%d asin-nan=%d\n", x, (int)std::isnan(std::acos(x)),
                    (int)std::isnan(std::asin(x)));
        return;
    }
    std::printf("x=%g acos=%.12g asin=%.12g atan=%.12g atan2=%.12g\n", x, std::acos(x),
                std::asin(x), std::atan(x), std::atan2(x, 3.0 - x));
}

static void hyperbolic(double x) {
    std::printf("x=%g sinh=%.12g cosh=%.12g tanh=%.12g asinh=%.12g acosh=%.12g atanh=%.12g\n", x,
                std::sinh(x), std::cosh(x), std::tanh(x), std::asinh(x), std::acosh(x + 1.0),
                std::atanh(x / 2.0));
}

static void exponential(double x) {
    std::printf("x=%g exp2=%.12g expm1=%.12g log10=%.12g log2=%.12g log1p=%.12g cbrt=%.12g\n", x,
                std::exp2(x), std::expm1(x), std::log10(x), std::log2(x), std::log1p(x),
                std::cbrt(x));
}

int main() {
    for (unsigned i = 0; i < sizeof(xs) / sizeof(*xs); ++i) circular(xs[i]);
    for (unsigned i = 0; i < sizeof(xs) / sizeof(*xs); ++i) hyperbolic(xs[i]);
    for (unsigned i = 0; i < sizeof(xs) / sizeof(*xs); ++i) exponential(xs[i]);

    std::printf("edge circular %d %d %d %d\n", (int)std::isnan(std::acos(2.0)),
                (int)std::isnan(std::asin(-2.0)), (int)std::isnan(std::atan2(0.0, 0.0) - 0.0),
                (int)std::isinf(std::atan2(1.0, 0.0)));
    std::printf("edge hyperbolic %d %d %d\n", (int)std::isinf(std::sinh(1e5)),
                (int)std::isinf(std::cosh(1e5)), (int)std::isnan(std::acosh(0.5)));
    std::printf("edge exponential %d %d %d %d\n", (int)std::isinf(std::exp2(2000.0)),
                (int)(std::exp2(-2000.0) == 0.0), (int)std::isinf(std::expm1(1000.0)),
                (int)std::isinf(std::log1p(-1.0)));
    std::printf("edge domain %d %d %d\n", (int)std::isnan(std::log10(-1.0)),
                (int)std::isnan(std::log2(-1.0)), (int)std::isnan(std::atanh(2.0)));

    std::printf("floats %.9g %.9g %.9g %.9g %.9g %.9g\n", (double)std::acos(0.25f),
                (double)std::asin(0.25f), (double)std::atan2(1.0f, 3.0f),
                (double)std::tanh(0.25f), (double)std::log10(100.0f), (double)std::cbrt(27.0f));
    std::printf("zeros %d %d %d %d\n", (int)std::signbit(std::sinh(-0.0)),
                (int)std::signbit(std::tanh(-0.0)), (int)std::signbit(std::cbrt(-0.0)),
                (int)std::signbit(std::asinh(-0.0)));
    return 0;
}
