#include <cmath>
#include <iostream>

static int bump(int &x) { x += 1; return 64; }

int main() {
    float f = 16.0f;
    double d = 16.0;
    int i = 16;
    std::cout << (int)std::sqrt(f) << std::endl;
    std::cout << (int)std::sqrt(d) << std::endl;
    std::cout << (int)std::sqrt(i) << std::endl;

    std::cout << (int)std::fabs(-5.0f) << std::endl;
    std::cout << (int)std::fabs(-5.0) << std::endl;
    std::cout << (int)std::floor(5.9f) << std::endl;
    std::cout << (int)std::ceil(5.1f) << std::endl;
    std::cout << (int)std::floor(-2.1) << std::endl;
    std::cout << (int)std::ceil(-2.9) << std::endl;

    std::cout << (int)std::abs(-8.0f) << std::endl;
    std::cout << (int)std::abs(-8.0) << std::endl;
    std::cout << std::abs(-11) << std::endl;

    std::cout << (int)sizeof(std::sqrt(f)) << std::endl;
    std::cout << (int)sizeof(std::sqrt(d)) << std::endl;
    std::cout << (int)sizeof(std::sqrt(i)) << std::endl;

    double (*pd)(double) = std::sqrt;
    float (*pf)(float) = ::sqrtf;
    std::cout << (int)pd(9.0) << std::endl;
    std::cout << (int)pf(36.0f) << std::endl;

    double (*gd)(double) = ::sqrt;
    float (*gf)(float) = ::sqrtf;
    std::cout << (int)gd(49.0) << std::endl;
    std::cout << (int)gf(64.0f) << std::endl;

    int calls = 0;
    std::cout << (int)std::sqrt((double)bump(calls)) << std::endl;
    std::cout << calls << std::endl;

    double nz = -0.0;
    std::cout << (int)(std::abs(nz) == 0.0) << std::endl;
    return 0;
}
