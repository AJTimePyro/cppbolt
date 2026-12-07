#include <cmath>
#include <cstdio>

volatile double v05 = 0.5, v2 = 2.0, v3 = 3.0, v10 = 10.0, vneg = -2.5, v1 = 1.0,
                vzero = 0.0, vinf = 1.0 / 0.0, vnan = 0.0 / 0.0, vhuge = 1e10, vtiny = 1e-10,
                vn1 = -1.0;

int main() {
    std::printf("acos %.15g %.15g %.15g\n", std::acos(v05), std::acos(v1),
                (int)std::isnan(std::acos(v2)) ? 0.0 : std::acos(v2));
    std::printf("asin %.15g %.15g %d\n", std::asin(v05), std::asin(vn1), (int)std::isnan(std::asin(v2)));
    std::printf("atan %.15g %.15g %.15g\n", std::atan(v05), std::atan(v2), std::atan(vhuge));
    std::printf("atan2 %.15g %.15g %.15g %.15g\n", std::atan2(v2, v3), std::atan2(vneg, v2),
                std::atan2(vzero, vn1), std::atan2(vn1, vzero));
    std::printf("sinh %.15g %.15g %.15g\n", std::sinh(v1), std::sinh(vneg), std::sinh(v10));
    std::printf("cosh %.15g %.15g %.15g\n", std::cosh(v1), std::cosh(vneg), std::cosh(v10));
    std::printf("tanh %.15g %.15g %.15g\n", std::tanh(v05), std::tanh(vneg), std::tanh(v10));
    std::printf("asinh %.15g %.15g %.15g\n", std::asinh(v1), std::asinh(vneg), std::asinh(vhuge));
    std::printf("acosh %.15g %.15g %.15g\n", std::acosh(v1), std::acosh(v2), std::acosh(vhuge));
    std::printf("atanh %.15g %.15g %.15g\n", std::atanh(v05), std::atanh(0.9),
                (int)std::isnan(std::atanh(vneg)) ? 0.0 : std::atanh(vneg));
    std::printf("exp2 %.15g %.15g %.15g\n", std::exp2(v10), std::exp2(vneg), std::exp2(v05));
    std::printf("expm1 %.15g %.15g %.15g %.15g\n", std::expm1(v1), std::expm1(vneg),
                std::expm1(vtiny), std::expm1(v10));
    std::printf("log10 %.15g %.15g %.15g\n", std::log10(v10), std::log10(v2), std::log10(vtiny));
    std::printf("log2 %.15g %.15g %.15g %.15g\n", std::log2(8.0), std::log2(v10), std::log2(v3),
                std::log2(v05));
    std::printf("log1p %.15g %.15g %.15g\n", std::log1p(v1), std::log1p(vtiny),
                (int)std::isnan(std::log1p(vneg)) ? 0.0 : std::log1p(vneg));
    std::printf("cbrt %.15g %.15g %.15g\n", std::cbrt(8.0), std::cbrt(vneg), std::cbrt(vhuge));
    std::printf("edge %d %d %d %d %d %d\n",
                (int)std::isnan(std::acos(v2)), (int)std::isnan(std::asin(v2)),
                (int)std::isinf(std::atan2(vzero, vzero)), (int)std::isnan(std::acosh(vzero)),
                (int)std::isinf(std::atanh(v1)), (int)std::isinf(std::log1p(vn1)));
    std::printf("floats %.9g %.9g %.9g %.9g %.9g\n", (double)std::acos(0.5f),
                (double)std::atan2(1.0f, 2.0f), (double)std::sinh(1.0f),
                (double)std::expm1(0.5f), (double)std::cbrt(8.0f));
    return 0;
}
