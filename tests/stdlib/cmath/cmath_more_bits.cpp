#include <cmath>
#include <cstdio>

volatile double vzero = 0.0, vnegzero = -0.0, vone = 1.0, vtwo = 2.0, vneg = -3.0,
                vhuge = 1e308, vinf = 1.0 / 0.0, vnan = 0.0 / 0.0, vsmall = 1e-320,
                vhalf = 0.5, vfive = 5.0, vthree = 3.0;
volatile float fone = 1.0f, fthree = 3.0f, fsubnormal = 1e-40f;

int main() {
    std::printf("fmod %g %g %g\n", std::fmod(vfive, vthree), std::fmod(vneg, vtwo),
                std::fmod(vhuge, vthree));
    std::printf("fmod negzero %d %d\n", (int)std::signbit(std::fmod(vneg, vthree)),
                (int)std::signbit(std::fmod(-vzero, vone)));
    std::printf("fmod nan/inf %d %d\n", (int)std::isnan(std::fmod(vone, vzero)),
                (int)std::isnan(std::fmod(vinf, vtwo)));
    std::printf("fmodf %g %g\n", (double)std::fmod(fthree, fone), (double)std::fmod(fsubnormal, fone));
    std::printf("copysign %g %g %g\n", std::copysign(vtwo, vneg), std::copysign(vneg, vtwo),
                (double)std::copysign(3.0f, -2.0f));
    std::printf("fdim %g %g %g\n", std::fdim(vtwo, vone), std::fdim(vneg, vone), std::fdim(vone, vtwo));
    std::printf("fdim nan %d %d\n", (int)std::isnan(std::fdim(vnan, vone)),
                (int)std::isnan(std::fdim(vone, vnan)));
    std::printf("fmax %g %g %g\n", std::fmax(vone, vtwo), std::fmax(vneg, vone), std::fmax(vnan, vtwo));
    std::printf("fmin %g %g %g\n", std::fmin(vone, vtwo), std::fmin(vneg, vone), std::fmin(vnan, vtwo));
    std::printf("fmax zero %d %d\n", (int)std::signbit(std::fmax(vnegzero, -vone)),
                (int)std::signbit(std::fmin(vzero, vone)));
    double ip = 0;
    double fr = std::modf(vneg, &ip);
    std::printf("modf %.17g %.17g\n", fr, ip);
    fr = std::modf(vinf, &ip);
    std::printf("modf inf %g %d\n", ip, (int)std::isinf(fr));
    fr = std::modf(vnan, &ip);
    std::printf("modf nan %d %d\n", (int)std::isnan(fr), (int)std::isnan(ip));
    fr = std::modf(vnegzero, &ip);
    std::printf("modf negzero %d %d\n", (int)std::signbit(fr), (int)std::signbit(ip));
    float fip = 0;
    float ffr = std::modf(vneg, &fip);
    std::printf("modff %g %g\n", (double)ffr, (double)fip);
    std::printf("ilogb %d %d %d %d %d\n", std::ilogb(vzero), std::ilogb(vinf), std::ilogb(vnan),
                std::ilogb(8.0), std::ilogb(vsmall));
    std::printf("ilogb mix %d %d %d\n", std::ilogb(vone), std::ilogb(vhalf), std::ilogbf(3.0f));
    std::printf("logb %g %g %g %g\n", std::logb(vzero), std::logb(vinf), std::logb(8.0),
                std::logb(vsmall));
    std::printf("logb nan %d\n", (int)std::isnan(std::logb(vnan)));
    std::printf("scalbn %g %g %g %g\n", std::scalbn(vone, 10), std::scalbn(vone, -10),
                std::scalbn(vhalf, 3), std::scalbln(vone, 100L));
    std::printf("scalbn huge %d %d\n", (int)std::isinf(std::scalbn(vone, 2000)),
                (int)(std::scalbn(vone, -2000) == 0.0));
    std::printf("nextafter %.17g %.17g %.17g\n", std::nextafter(vone, vtwo),
                std::nextafter(vone, vzero), std::nextafter(vzero, -vone));
    std::printf("nextafterf %.9g %.9g\n", (double)std::nextafterf(fone, 2.0f),
                (double)std::nextafterf(fone, 0.0f));
    std::printf("nexttoward %.17g %.17g\n", std::nexttoward(vone, 2.0L),
                std::nexttoward(vone, 0.0L));
    std::printf("nexttowardf %.9g %.9g\n", (double)std::nexttowardf(fone, 2.0L),
                (double)std::nexttowardf(fone, 0.0L));
    // Long double is binary64 here, so only the direction is portable.
    std::printf("nexttowardl direction %d %d\n", (int)(std::nexttoward(1.0L, 2.0L) > 1.0L),
                (int)(std::nexttoward(1.0L, 0.0L) < 1.0L));
    std::printf("nan %d %d %d\n", (int)std::isnan(std::nan("")), (int)std::isnan(std::nanf("x")),
                (int)std::isnan(std::nanl("0x1")));
    return 0;
}
