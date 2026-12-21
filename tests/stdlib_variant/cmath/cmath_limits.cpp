#include <cfloat>
#include <cmath>
#include <cstdio>
#include <limits>

template<typename _Tp>
static void row(const char* name) {
    std::printf("%s spec=%d digits=%d signed=%d integer=%d exact=%d radix=%d\n", name,
                (int)std::numeric_limits<_Tp>::is_specialized, std::numeric_limits<_Tp>::digits,
                (int)std::numeric_limits<_Tp>::is_signed, (int)std::numeric_limits<_Tp>::is_integer,
                (int)std::numeric_limits<_Tp>::is_exact, std::numeric_limits<_Tp>::radix);
}

template<typename _Tp>
static void minmax(const char* name) {
    std::printf("%s min<max=%d lowest<=min=%d bounded=%d modulo=%d traps=%d\n", name,
                (int)(std::numeric_limits<_Tp>::min() < std::numeric_limits<_Tp>::max()),
                (int)(std::numeric_limits<_Tp>::lowest() <= std::numeric_limits<_Tp>::min()),
                (int)std::numeric_limits<_Tp>::is_bounded, (int)std::numeric_limits<_Tp>::is_modulo,
                (int)std::numeric_limits<_Tp>::traps);
}

template<typename _Tp>
static void floating(const char* name) {
    std::printf("%s finite=%d denorm=%d iec559=%d round=%d\n", name,
                (int)std::isfinite(std::numeric_limits<_Tp>::infinity()),
                (int)(std::numeric_limits<_Tp>::denorm_min() > 0),
                (int)std::numeric_limits<_Tp>::is_iec559,
                (int)std::numeric_limits<_Tp>::round_style);
}

int main() {
    row<bool>("bool");
    row<char>("char");
    row<short>("short");
    row<int>("int");
    row<unsigned int>("uint");
    row<float>("float");
    row<double>("double");

    minmax<unsigned int>("uint");
    minmax<int>("int");
    minmax<short>("short");
    minmax<double>("double");
    minmax<float>("float");

    floating<float>("float");
    floating<double>("double");

    std::printf("int edges %d %d\n", (int)std::numeric_limits<int>::min(),
                (int)std::numeric_limits<int>::max());
    std::printf("short edges %d %d\n", (int)std::numeric_limits<short>::min(),
                (int)std::numeric_limits<short>::max());
    std::printf("char edges %d %d\n", (int)std::numeric_limits<char>::min(),
                (int)std::numeric_limits<char>::max());
    std::printf("uint edges %d %d\n", (int)std::numeric_limits<unsigned int>::min(),
                (int)(std::numeric_limits<unsigned int>::max() == 4294967295U));
    std::printf("float digits %d %d\n", std::numeric_limits<float>::digits,
                std::numeric_limits<float>::max_exponent);
    std::printf("double digits %d %d\n", std::numeric_limits<double>::digits,
                std::numeric_limits<double>::max_exponent);
    std::printf("double special %.17g %.17g %.17g\n", std::numeric_limits<double>::max(),
                std::numeric_limits<double>::min(), std::numeric_limits<double>::epsilon());
    std::printf("float special %.9g %.9g\n", (double)std::numeric_limits<float>::max(),
                (double)std::numeric_limits<float>::epsilon());
    std::printf("double classify %d %d %d\n",
                (int)std::isinf(std::numeric_limits<double>::infinity()),
                (int)std::isnan(std::numeric_limits<double>::quiet_NaN()),
                (int)std::isnormal(std::numeric_limits<double>::min()));
    std::printf("float classify %d %d\n",
                (int)std::isinf(std::numeric_limits<float>::infinity()),
                (int)std::isnan(std::numeric_limits<float>::quiet_NaN()));
    // long is ILP32 on WebAssembly and LP64 natively.
    std::printf("long %d %d\n",
                (int)(std::numeric_limits<long>::digits == (int)(sizeof(long) * 8 - 1)),
                (int)(std::numeric_limits<long>::min() < 0));
    // long double is binary64 on cppbolt and extended on native x86.
    std::printf("long double %d %d\n",
                (int)(std::numeric_limits<long double>::digits >=
                      std::numeric_limits<double>::digits),
                (int)std::numeric_limits<long double>::is_specialized);
    std::printf("cfloat %d %d %d %d %d\n", (int)(FLT_RADIX == 2), (int)(FLT_MANT_DIG == 24),
                (int)(DBL_MANT_DIG == 53), (int)(DBL_MAX == std::numeric_limits<double>::max()),
                (int)(FLT_EPSILON == std::numeric_limits<float>::epsilon()));
    return 0;
}
