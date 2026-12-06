#include <cmath>
#include <iostream>

static int g_calls = 0;
static double tracked(double v) {
    g_calls++;
    return v;
}

int main() {
    float f = 9.0f;
    double d = 9.0;
    int i = 9;

    std::cout << (int)std::sqrt(f) << std::endl;
    std::cout << (int)std::sqrt(d) << std::endl;
    std::cout << (int)std::sqrt(i) << std::endl;

    std::cout << (int)std::fabs(-3.5f) << std::endl;
    std::cout << (int)std::fabs(-3.5) << std::endl;
    std::cout << (int)std::floor(3.75f) << std::endl;
    std::cout << (int)std::ceil(3.25f) << std::endl;
    std::cout << (int)std::floor(-3.25) << std::endl;
    std::cout << (int)std::ceil(-3.75) << std::endl;

    std::cout << (int)std::abs(-4.0f) << std::endl;
    std::cout << (int)std::abs(-4.0) << std::endl;
    std::cout << std::abs(-7) << std::endl;

    std::cout << (int)sizeof(std::sqrt(f)) << std::endl;
    std::cout << (int)sizeof(std::sqrt(d)) << std::endl;
    std::cout << (int)sizeof(std::sqrt(i)) << std::endl;

    double (*pd)(double) = std::sqrt;
    float (*pf)(float) = ::sqrtf;
    std::cout << (int)pd(16.0) << std::endl;
    std::cout << (int)pf(25.0f) << std::endl;

    double (*gd)(double) = ::sqrt;
    float (*gf)(float) = ::sqrtf;
    std::cout << (int)gd(36.0) << std::endl;
    std::cout << (int)gf(49.0f) << std::endl;

    g_calls = 0;
    std::cout << (int)std::sqrt(tracked(81.0)) << std::endl;
    std::cout << g_calls << std::endl;

    double nz = -0.0;
    std::cout << (int)(std::abs(nz) == 0.0) << std::endl;
    return 0;
}
