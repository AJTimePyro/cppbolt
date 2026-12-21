#include <cstdio>
#include <type_traits>

static_assert(!std::is_same<long double, double>::value, "long double is distinct from double");
static_assert(!std::is_same<long double, float>::value, "long double is distinct from float");
static_assert(std::is_floating_point<long double>::value, "long double is floating point");
static_assert(std::is_arithmetic<long double>::value, "long double is arithmetic");
long double g_ld = 1.0L;
float g_f = 1.0F;
double g_d = 1.0;
static_assert(std::is_same<decltype(g_ld), long double>::value, "the L suffix yields long double");
static_assert(std::is_same<decltype(g_f), float>::value, "the F suffix yields float");
static_assert(std::is_same<decltype(g_d), double>::value, "no suffix yields double");

int main() {
    std::printf("%d %d\n",
        (int)std::is_floating_point<long double>::value,
        (int)std::is_arithmetic<long double>::value);
    return 0;
}
