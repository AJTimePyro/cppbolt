// Every C++17 <climits> macro used in a preprocessor #if expression, plus the
// C++17 [cpp.cond]/4 intmax_t/uintmax_t arithmetic rules. All checks hold on
// both the native LP64 oracle and cppbolt's ILP32 target.
#include <climits>
#include <cstdio>

int main() {
    int checks = 0;
#if CHAR_BIT == 8
    checks += 1;
#endif
#if SCHAR_MIN < 0 && SCHAR_MAX > 0
    checks += 2;
#endif
#if UCHAR_MAX > 254
    checks += 4;
#endif
#if CHAR_MIN == SCHAR_MIN && CHAR_MAX == SCHAR_MAX
    checks += 8;
#endif
#if MB_LEN_MAX >= 1
    checks += 16;
#endif
#if SHRT_MIN < 0 && SHRT_MAX > 0 && USHRT_MAX > SHRT_MAX
    checks += 32;
#endif
#if INT_MIN < 0 && INT_MAX > 0 && UINT_MAX > INT_MAX
    checks += 64;
#endif
#if LONG_MIN < 0 && LONG_MAX > 0 && ULONG_MAX > LONG_MAX
    checks += 128;
#endif
#if LLONG_MIN < 0 && LLONG_MAX > 0 && ULLONG_MAX > LLONG_MAX
    checks += 256;
#endif
#if (0 - 1U) > 0
    checks += 512;
#endif
#if (0 - 1UL) > 0
    checks += 1024;
#endif
#if (0 - 1ULL) > 0
    checks += 2048;
#endif
#if LONG_MAX >= INT_MAX && LLONG_MAX >= LONG_MAX
    checks += 4096;
#endif
#if LLONG_MIN <= LONG_MIN && LONG_MIN <= INT_MIN
    checks += 8192;
#endif
    std::printf("pp checks %d\n", checks);
    return 0;
}
