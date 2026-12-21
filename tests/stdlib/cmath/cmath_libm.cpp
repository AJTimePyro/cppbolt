#include <cmath>
#include <cstdio>

volatile double va = 1.0 + 2.220446049250313e-16, vb = 1.0 - 2.220446049250313e-16;
volatile double veps = 2.220446049250313e-16, v5 = 5.0, v3 = 3.0, v2 = 2.0, vhalf = 0.5,
                vneg = -2.5, vinf = 1.0 / 0.0, vnan = 0.0 / 0.0, vzero = 0.0,
                vsmall = 1e-300;
volatile float fa = 1.0f + 5.9604644775390625e-08f, fb = 1.0f - 5.9604644775390625e-08f;
volatile float feps = 5.9604644775390625e-08f;

int main() {
    // A fused multiply-add rounds once, so the exact product survives.
    std::printf("fma exact %d\n", (int)(std::fma(va, vb, -1.0) == -(veps * veps)));
    std::printf("fma simple %.17g\n", std::fma(v5, v3, v2));
    std::printf("fma nan/inf %d %d\n", (int)std::isnan(std::fma(vinf, vzero, v2)),
                (int)std::isinf(std::fma(vinf, v2, vinf)));
    std::printf("fmaf exact %d\n", (int)(std::fma(fa, fb, -1.0f) == -(feps * feps)));
    int q = 0;
    std::printf("remainder %.17g %.17g\n", std::remainder(v5, v3), std::remainder(v5, v2));
    std::printf("remainder neg %.17g %d\n", std::remainder(-v5, v3),
                (int)std::signbit(std::remainder(-4.0, v2)));
    std::printf("remainderf %.9g\n", (double)std::remainderf(5.0f, 3.0f));
    double r = std::remquo(7.0, 3.0, &q);
    std::printf("remquo %.17g %d\n", r, q);
    r = std::remquo(-7.0, 3.0, &q);
    std::printf("remquo neg %.17g %d\n", r, q);
    r = std::remquo(100.0, 3.0, &q);
    std::printf("remquo big %.17g %d\n", r, q & 7);
    std::printf("erf %.15g %.15g %.15g\n", std::erf(vhalf), std::erf(v2), std::erf(-v2));
    std::printf("erf edge %d %d %.17g\n", (int)std::isnan(std::erf(vnan)),
                (int)(std::erf(vinf) == 1.0), std::erf(vzero));
    std::printf("erfc %.15g %.15g %.15g\n", std::erfc(vhalf), std::erfc(v2), std::erfc(-v2));
    std::printf("erfc tail %.15g %.15g\n", std::erfc(6.0), std::erfc(26.0));
    std::printf("erfc huge %d\n", (int)(std::erfc(30.0) == 0.0));
    std::printf("erff %.9g %.9g\n", (double)std::erf(0.5f), (double)std::erff(2.0f));
    std::printf("erfcf %.9g %.9g\n", (double)std::erfc(0.5f), (double)std::erfc(2.0f));
    std::printf("tgamma %.15g %.15g %.15g\n", std::tgamma(vhalf), std::tgamma(v5),
                std::tgamma(-vhalf));
    std::printf("tgamma neg %.15g %d\n", std::tgamma(vneg), (int)std::isnan(std::tgamma(-2.0)));
    std::printf("tgamma edge %.17g %d %d\n", std::tgamma(1.0),
                (int)std::isinf(std::tgamma(vinf)), (int)std::isnan(std::tgamma(vnan)));
    std::printf("tgammaf %.9g\n", (double)std::tgamma(0.5f));
    std::printf("lgamma %.15g %.15g %.15g\n", std::lgamma(vhalf), std::lgamma(v5),
                std::lgamma(-vhalf));
    std::printf("lgamma neg %.15g %d\n", std::lgamma(vneg),
                (int)std::isinf(std::lgamma(-2.0)));
    std::printf("lgamma edge %.17g %d %d\n", std::lgamma(1.0),
                (int)std::isinf(std::lgamma(vinf)), (int)std::isnan(std::lgamma(vnan)));
    std::printf("lgammaf %.9g\n", (double)std::lgamma(0.5f));
    std::printf("lgamma tiny %.15g\n", std::lgamma(vsmall));
    return 0;
}
