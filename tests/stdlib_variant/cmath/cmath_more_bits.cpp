#include <cmath>
#include <cstdio>

static const double edge[] = {1.0, -1.0, 2.5, -2.5, 1e308, -1e308, 0.0, -1.0};
static const double nan_value = 0.0 / 0.0;
static const double inf_value = 1.0 / 0.0;

static void pair(unsigned index, double x, double y) {
    std::printf("pair%u fmod=%.17g fmax=%g fmin=%g fdim=%g\n", index, std::fmod(x, y),
                std::fmax(x, y), std::fmin(x, y), std::fdim(x, y));
}

static void parts(double x) {
    double integral = 0;
    double fraction = std::modf(x, &integral);
    if (std::isnan(x)) {
        std::printf("modf nan -> frac %d int %d\n", (int)std::isnan(fraction),
                    (int)std::isnan(integral));
        return;
    }
    std::printf("modf %.17g -> frac %d %.17g int %d %.17g\n", x, (int)std::signbit(fraction),
                fraction, (int)std::signbit(integral), integral);
}

int main() {
    for (unsigned i = 0; i + 1 < sizeof(edge) / sizeof(*edge); i += 2) pair(i, edge[i], edge[i + 1]);

    std::printf("nan fmax/min %d %d %d %d\n", (int)std::isnan(std::fmax(nan_value, 1.0)),
                (int)(std::fmax(nan_value, 1.0) == 1.0), (int)std::isnan(std::fmin(1.0, nan_value)),
                (int)(std::fmin(1.0, nan_value) == 1.0));
    std::printf("fdim nan %d %d\n", (int)std::isnan(std::fdim(nan_value, 1.0)),
                (int)std::isnan(std::fdim(1.0, nan_value)));

    for (int sx = -1; sx <= 1; sx += 2) {
        for (int sy = -1; sy <= 1; sy += 2) {
            double r = std::copysign((double)sx, (double)sy);
            std::printf("copysign(%d,%d)=%d%d ", sx, sy, (int)std::signbit(r), (int)(r == sx));
        }
    }
    std::printf("\n");

    for (unsigned i = 0; i + 1 < sizeof(edge) / sizeof(*edge); i += 2) parts(edge[i]);
    parts(inf_value);
    parts(nan_value);

    const double powers[] = {0.0, 1.0, -1.0, 0.5, 1e308, inf_value, nan_value};
    for (unsigned i = 0; i < sizeof(powers) / sizeof(*powers); ++i) {
        std::printf("ilogb %u -> %d logb-is-nan %d\n", i, std::ilogb(powers[i]),
                    (int)std::isnan(std::logb(powers[i])));
    }

    const int shifts[] = {-2000, -100, 0, 100, 2000};
    for (unsigned i = 0; i < sizeof(shifts) / sizeof(*shifts); ++i) {
        double r = std::scalbn(2.5, shifts[i]);
        std::printf("scalbn %d -> inf %d zero %d value %.17g\n", shifts[i], (int)std::isinf(r),
                    (int)(r == 0.0), r);
    }

    for (unsigned i = 0; i + 1 < sizeof(edge) / sizeof(*edge); i += 2) {
        std::printf("nextafter %.17g %.17g\n", std::nextafter(edge[i], edge[i + 1]),
                    std::nextafter(edge[i + 1], edge[i]));
    }
    std::printf("nexttoward direction %d %d\n", (int)(std::nexttoward(1.0, 2.0L) > 1.0),
                (int)(std::nexttoward(1.0, 0.0L) < 1.0));
    std::printf("nan tags %d %d %d\n", (int)std::isnan(std::nan("")),
                (int)std::isnan(std::nanf("payload")), (int)std::isnan(std::nanl("0x1")));
    return 0;
}
