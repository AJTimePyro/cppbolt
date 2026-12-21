#include <cmath>
#include <cstdio>

volatile double xs[] = {0.25, 0.75, 1.5, 3.0};
volatile double big = 1e300, tiny = 1e-300, neg = -1.5, inf_v = 1.0 / 0.0, nan_v = 0.0 / 0.0;

static void row(unsigned i) {
    double x = xs[i];
    std::printf("x=%g erf=%.12g erfc=%.12g tgamma=%.12g lgamma=%.12g\n", x, std::erf(x),
                std::erfc(x), std::tgamma(x), std::lgamma(x));
}

int main() {
    for (unsigned i = 0; i < sizeof(xs) / sizeof(*xs); ++i) row(i);

    std::printf("erf edge %g %g %d\n", std::erf(inf_v), std::erf(-inf_v), (int)std::isnan(std::erf(nan_v)));
    std::printf("erfc edge %g %g %d\n", std::erfc(inf_v), std::erfc(-inf_v), (int)std::isnan(std::erfc(nan_v)));
    std::printf("erfc tails %d %d\n", (int)(std::erfc(8.0) > 0), (int)(std::erfc(28.0) == 0.0));
    std::printf("tgamma edge %d %d %d\n", (int)std::isinf(std::tgamma(inf_v)),
                (int)std::isnan(std::tgamma(nan_v)), (int)(std::tgamma(0.0) != std::tgamma(0.0)));
    std::printf("tgamma pole %d\n", (int)(std::tgamma(-3.0) != std::tgamma(-3.0)));
    std::printf("lgamma edge %d %d %d\n", (int)std::isinf(std::lgamma(inf_v)),
                (int)std::isnan(std::lgamma(nan_v)), (int)std::isinf(std::lgamma(0.0)));

    // Fused operations and exact remainders.
    std::printf("fma identity %d %d\n", (int)(std::fma(3.0, 4.0, 5.0) == 17.0),
                (int)(std::fma(1.0, -2.0, 0.5) == -1.5));
    int quo = 0;
    double rem = std::remquo(10.0, 4.0, &quo);
    std::printf("remquo 10/4 -> %.17g %d\n", rem, quo);
    rem = std::remquo(-10.0, 4.0, &quo);
    std::printf("remquo -10/4 -> %.17g %d\n", rem, quo);
    rem = std::remquo(21.0, 4.0, &quo);
    std::printf("remquo 21/4 -> %.17g %d\n", rem, quo & 7);
    std::printf("remainder table %.17g %.17g %.17g\n", std::remainder(10.0, 4.0),
                std::remainder(9.0, 3.0), std::remainder(-9.0, 3.0));
    std::printf("remainder sign %d %d\n", (int)std::signbit(std::remainder(-8.0, 4.0)),
                (int)std::signbit(std::remainder(8.0, -4.0)));

    std::printf("fmaf %d %.9g\n", (int)(std::fma(2.0f, 3.0f, 0.5f) == 6.5f),
                (double)std::fma(0.1f, 0.1f, -0.01f));
    std::printf("remainderf %.9g\n", (double)std::remainderf(7.5f, 2.0f));
    std::printf("erff %.9g %.9g\n", (double)std::erf(0.75f), (double)std::erfc(-0.75f));
    std::printf("gammaf %.9g %.9g\n", (double)std::tgamma(2.5f), (double)std::lgamma(2.5f));
    std::printf("huge %d %d\n", (int)std::isinf(std::tgamma(big)), (int)(std::erfc(big) >= 0));
    std::printf("tiny %d\n", (int)(std::tgamma(tiny) > 0));
    std::printf("neg %d\n", (int)std::isnan(std::tgamma(neg)));
    return 0;
}
