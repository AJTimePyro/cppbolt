// C++17 <climits> macros: fixed values, exact types, and agreement with
// <limits>. Macros whose value depends on the data model (LONG_*, ULONG_MAX,
// MB_LEN_MAX) are only checked relationally so the native LP64 oracle and
// cppbolt's ILP32 target agree.
#include <climits>
#include <limits>
#include <type_traits>
#include <cstdio>

#if defined(CHAR_BIT) && defined(SCHAR_MIN) && defined(SCHAR_MAX) &&          \
    defined(UCHAR_MAX) && defined(CHAR_MIN) && defined(CHAR_MAX) &&           \
    defined(MB_LEN_MAX) && defined(SHRT_MIN) && defined(SHRT_MAX) &&          \
    defined(USHRT_MAX) && defined(INT_MIN) && defined(INT_MAX) &&             \
    defined(UINT_MAX) && defined(LONG_MIN) && defined(LONG_MAX) &&           \
    defined(ULONG_MAX) && defined(LLONG_MIN) && defined(LLONG_MAX) &&         \
    defined(ULLONG_MAX)
#define ALL_LIMITS_MACROS 1
#else
#define ALL_LIMITS_MACROS 0
#endif

static_assert(ALL_LIMITS_MACROS, "all [climits.syn] macros must be defined");
static_assert(CHAR_BIT == 8, "");
static_assert(SCHAR_MIN == -128 && SCHAR_MAX == 127, "");
static_assert(UCHAR_MAX == 255, "");
static_assert(CHAR_MIN == SCHAR_MIN && CHAR_MAX == SCHAR_MAX, "");
static_assert(MB_LEN_MAX >= 1, "");
static_assert(SHRT_MIN == -32768 && SHRT_MAX == 32767 && USHRT_MAX == 65535, "");
static_assert(INT_MIN == -2147483647 - 1 && INT_MAX == 2147483647, "");
static_assert(UINT_MAX == 4294967295U, "");
static_assert(LLONG_MIN == -9223372036854775807LL - 1, "");
static_assert(LLONG_MAX == 9223372036854775807LL, "");
static_assert(ULLONG_MAX == 18446744073709551615ULL, "");
static_assert(sizeof(LONG_MAX) == sizeof(long), "");
static_assert(sizeof(INT_MAX) == sizeof(int), "");
static_assert(sizeof(ULONG_MAX) == sizeof(unsigned long), "");
static_assert(sizeof(LLONG_MAX) == sizeof(long long), "");
static_assert(std::is_same_v<decltype(CHAR_BIT), int>, "");
static_assert(std::is_same_v<decltype(CHAR_MIN), int>, "");
static_assert(std::is_same_v<decltype(INT_MAX), int>, "");
static_assert(std::is_same_v<decltype(UINT_MAX), unsigned int>, "");
static_assert(std::is_same_v<decltype(LONG_MAX), long>, "");
static_assert(std::is_same_v<decltype(ULONG_MAX), unsigned long>, "");
static_assert(std::is_same_v<decltype(LLONG_MAX), long long>, "");
static_assert(std::is_same_v<decltype(ULLONG_MAX), unsigned long long>, "");

int main() {
    std::printf("char %d %d %d %d\n", CHAR_BIT, SCHAR_MIN, SCHAR_MAX, UCHAR_MAX);
    std::printf("char minmax %d %d\n", CHAR_MIN, CHAR_MAX);
    std::printf("short %d %d %d\n", SHRT_MIN, SHRT_MAX, USHRT_MAX);
    std::printf("int %d %d %u\n", INT_MIN, INT_MAX, UINT_MAX);
    std::printf("llong %lld %lld\n", LLONG_MIN, LLONG_MAX);
    std::printf("ullong %d\n", (int)(ULLONG_MAX == 18446744073709551615ULL));
    std::printf("mb len %d\n", (int)(MB_LEN_MAX >= 1));
    std::printf("types %d %d %d %d\n", (int)std::is_same_v<decltype(INT_MAX), int>,
                (int)std::is_same_v<decltype(UINT_MAX), unsigned int>,
                (int)std::is_same_v<decltype(LONG_MAX), long>,
                (int)std::is_same_v<decltype(ULONG_MAX), unsigned long>);
    std::printf("types64 %d %d\n",
                (int)std::is_same_v<decltype(LLONG_MAX), long long>,
                (int)std::is_same_v<decltype(ULLONG_MAX), unsigned long long>);
    std::printf("limits %d %d %d %d %d\n",
                (int)(CHAR_MIN == std::numeric_limits<char>::min()),
                (int)(SCHAR_MAX == std::numeric_limits<signed char>::max()),
                (int)(UCHAR_MAX == std::numeric_limits<unsigned char>::max()),
                (int)(INT_MAX == std::numeric_limits<int>::max()),
                (int)(INT_MIN == std::numeric_limits<int>::min()));
    std::printf("limits2 %d %d %d %d\n",
                (int)(UINT_MAX == std::numeric_limits<unsigned int>::max()),
                (int)(LONG_MAX == std::numeric_limits<long>::max()),
                (int)(ULONG_MAX == std::numeric_limits<unsigned long>::max()),
                (int)(LLONG_MAX == std::numeric_limits<long long>::max()));
    std::printf("limits3 %d %d %d\n",
                (int)(LLONG_MIN == std::numeric_limits<long long>::min()),
                (int)(ULLONG_MAX == std::numeric_limits<unsigned long long>::max()),
                (int)(SHRT_MAX == std::numeric_limits<short>::max()));
    std::printf("relations %d %d %d\n", (int)(LONG_MAX >= INT_MAX),
                (int)(ULONG_MAX >= UINT_MAX), (int)(LLONG_MAX >= LONG_MAX));
    return 0;
}
