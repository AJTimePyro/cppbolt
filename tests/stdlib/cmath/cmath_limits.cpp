#include <cmath>
#include <cfloat>
#include <cstdio>
#include <limits>

int main() {
    std::printf("bool %d %d %d %d\n", (int)std::numeric_limits<bool>::min(),
                (int)std::numeric_limits<bool>::max(), std::numeric_limits<bool>::digits,
                (int)std::numeric_limits<bool>::is_specialized);
    std::printf("char %d %d %d\n", (int)std::numeric_limits<char>::min(),
                (int)std::numeric_limits<char>::max(), std::numeric_limits<char>::digits);
    std::printf("short %d %d %d\n", (int)std::numeric_limits<short>::min(),
                (int)std::numeric_limits<short>::max(), std::numeric_limits<short>::digits);
    std::printf("int %d %d %d %d\n", (int)std::numeric_limits<int>::min(),
                (int)std::numeric_limits<int>::max(), std::numeric_limits<int>::digits,
                std::numeric_limits<int>::digits10);
    std::printf("uint %d %d %d\n", (int)std::numeric_limits<unsigned int>::min(),
                (int)(std::numeric_limits<unsigned int>::max() == 4294967295U),
                std::numeric_limits<unsigned int>::digits);
    std::printf("float %d %d %d %.9g %.9g %.9g\n", std::numeric_limits<float>::digits,
                std::numeric_limits<float>::digits10, std::numeric_limits<float>::max_digits10,
                (double)std::numeric_limits<float>::min(), (double)std::numeric_limits<float>::max(),
                (double)std::numeric_limits<float>::epsilon());
    std::printf("double %d %d %d %.17g %.17g %.17g\n", std::numeric_limits<double>::digits,
                std::numeric_limits<double>::digits10, std::numeric_limits<double>::max_digits10,
                std::numeric_limits<double>::min(), std::numeric_limits<double>::max(),
                std::numeric_limits<double>::epsilon());
    std::printf("float lowest %d %d %d\n",
                (int)(std::numeric_limits<float>::lowest() == -std::numeric_limits<float>::max()),
                std::numeric_limits<float>::has_infinity,
                (int)std::numeric_limits<float>::has_denorm);
    std::printf("double inf/nan %d %d %d %d\n",
                (int)std::isinf(std::numeric_limits<double>::infinity()),
                (int)std::isnan(std::numeric_limits<double>::quiet_NaN()),
                (int)std::numeric_limits<double>::is_iec559,
                (int)std::numeric_limits<double>::is_bounded);
    std::printf("float denorm %d\n",
                (int)(std::numeric_limits<float>::denorm_min() > 0));
    // long is 32-bit on WebAssembly and 64-bit on native LP64.
    std::printf("long ok %d %d\n",
                (int)(std::numeric_limits<long>::digits == (int)(sizeof(long) * 8 - 1)),
                (int)(std::numeric_limits<long>::min() < 0));
    // long double is binary64 on cppbolt, extended on native x86.
    std::printf("long double ok %d %d\n",
                (int)(std::numeric_limits<long double>::digits >=
                      std::numeric_limits<double>::digits),
                (int)std::numeric_limits<long double>::is_specialized);
    std::printf("cfloat %d %d %d\n", (int)(FLT_RADIX == 2), (int)(DBL_MANT_DIG == 53),
                (int)(FLT_MANT_DIG == 24));
    std::printf("cfloat match %d %d %d\n",
                (int)(FLT_MAX == std::numeric_limits<float>::max()),
                (int)(DBL_EPSILON == std::numeric_limits<double>::epsilon()),
                (int)(DBL_TRUE_MIN == std::numeric_limits<double>::denorm_min()));
    return 0;
}
