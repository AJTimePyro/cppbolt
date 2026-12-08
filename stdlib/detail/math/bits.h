#ifndef _DETAIL_MATH_BITS_H_
#define _DETAIL_MATH_BITS_H_

// Bit-manipulation math families. The WebAssembly implementations are ports
// of musl 1.2.5 (MIT license); the original notices are kept per function.

#ifdef __CPP_WASM__
// musl src/math/fmod.c
inline double __cppbolt_fmod_impl(double __x, double __y) {
    unsigned long long __ux = (unsigned long long)__cppbolt_bits_f64(__x);
    unsigned long long __uy = (unsigned long long)__cppbolt_bits_f64(__y);
    int __ex = (int)(__ux >> 52) & 0x7ff;
    int __ey = (int)(__uy >> 52) & 0x7ff;
    int __sx = (int)(__ux >> 63);
    unsigned long long __i;
    unsigned long long __uxi = __ux;

    if (__uy << 1 == 0 || isnan(__y) || __ex == 0x7ff) return (__x * __y) / (__x * __y);
    if (__uxi << 1 <= __uy << 1) {
        if (__uxi << 1 == __uy << 1) return 0 * __x;
        return __x;
    }
    if (!__ex) {
        for (__i = __uxi << 12; __i >> 63 == 0; __ex--, __i <<= 1)
            ;
        __uxi <<= -__ex + 1;
    } else {
        __uxi &= ~0ULL >> 12;
        __uxi |= 1ULL << 52;
    }
    if (!__ey) {
        for (__i = __uy << 12; __i >> 63 == 0; __ey--, __i <<= 1)
            ;
        __uy <<= -__ey + 1;
    } else {
        __uy &= ~0ULL >> 12;
        __uy |= 1ULL << 52;
    }
    for (; __ex > __ey; __ex--) {
        __i = __uxi - __uy;
        if (__i >> 63 == 0) {
            if (__i == 0) return 0 * __x;
            __uxi = __i;
        }
        __uxi <<= 1;
    }
    __i = __uxi - __uy;
    if (__i >> 63 == 0) {
        if (__i == 0) return 0 * __x;
        __uxi = __i;
    }
    for (; __uxi >> 52 == 0; __uxi <<= 1, __ex--)
        ;
    if (__ex > 0) {
        __uxi -= 1ULL << 52;
        __uxi |= (unsigned long long)__ex << 52;
    } else {
        __uxi >>= -__ex + 1;
    }
    __uxi |= (unsigned long long)__sx << 63;
    return __cppbolt_from_bits_f64((long long)__uxi);
}

// musl src/math/fmodf.c
inline float __cppbolt_fmodf_impl(float __x, float __y) {
    unsigned int __ux = (unsigned int)__cppbolt_bits_f32(__x);
    unsigned int __uy = (unsigned int)__cppbolt_bits_f32(__y);
    int __ex = (int)(__ux >> 23) & 0xff;
    int __ey = (int)(__uy >> 23) & 0xff;
    unsigned int __sx = __ux & 0x80000000u;
    unsigned int __i;
    unsigned int __uxi = __ux;

    if (__uy << 1 == 0 || isnan(__y) || __ex == 0xff) return (__x * __y) / (__x * __y);
    if (__uxi << 1 <= __uy << 1) {
        if (__uxi << 1 == __uy << 1) return 0 * __x;
        return __x;
    }
    if (!__ex) {
        for (__i = __uxi << 9; __i >> 31 == 0; __ex--, __i <<= 1)
            ;
        __uxi <<= -__ex + 1;
    } else {
        __uxi &= ~0u >> 9;
        __uxi |= 1u << 23;
    }
    if (!__ey) {
        for (__i = __uy << 9; __i >> 31 == 0; __ey--, __i <<= 1)
            ;
        __uy <<= -__ey + 1;
    } else {
        __uy &= ~0u >> 9;
        __uy |= 1u << 23;
    }
    for (; __ex > __ey; __ex--) {
        __i = __uxi - __uy;
        if (__i >> 31 == 0) {
            if (__i == 0) return 0 * __x;
            __uxi = __i;
        }
        __uxi <<= 1;
    }
    __i = __uxi - __uy;
    if (__i >> 31 == 0) {
        if (__i == 0) return 0 * __x;
        __uxi = __i;
    }
    for (; __uxi >> 23 == 0; __uxi <<= 1, __ex--)
        ;
    if (__ex > 0) {
        __uxi -= 1u << 23;
        __uxi |= (unsigned int)__ex << 23;
    } else {
        __uxi >>= -__ex + 1;
    }
    __uxi |= __sx;
    return __cppbolt_from_bits_f32((int)__uxi);
}

// musl src/math/nextafter.c
inline double __cppbolt_nextafter_impl(double __x, double __y) {
    unsigned long long __ux = (unsigned long long)__cppbolt_bits_f64(__x);
    unsigned long long __uy = (unsigned long long)__cppbolt_bits_f64(__y);
    unsigned long long __ax, __ay;
    if (isnan(__x) || isnan(__y)) return __x + __y;
    if (__ux == __uy) return __y;
    __ax = __ux & (~0ULL >> 1);
    __ay = __uy & (~0ULL >> 1);
    if (__ax == 0) {
        if (__ay == 0) return __y;
        __ux = (__uy & (1ULL << 63)) | 1;
    } else if (__ax > __ay || ((__ux ^ __uy) & (1ULL << 63))) {
        __ux--;
    } else {
        __ux++;
    }
    if ((__ux >> 52 & 0x7ff) == 0x7ff && isfinite(__x)) errno = ERANGE;
    return __cppbolt_from_bits_f64((long long)__ux);
}

// musl src/math/nextafterf.c
inline float __cppbolt_nextafterf_impl(float __x, float __y) {
    unsigned int __ux = (unsigned int)__cppbolt_bits_f32(__x);
    unsigned int __uy = (unsigned int)__cppbolt_bits_f32(__y);
    unsigned int __ax, __ay;
    if (isnan(__x) || isnan(__y)) return __x + __y;
    if (__ux == __uy) return __y;
    __ax = __ux & 0x7fffffffu;
    __ay = __uy & 0x7fffffffu;
    if (__ax == 0) {
        if (__ay == 0) return __y;
        __ux = (__uy & 0x80000000u) | 1;
    } else if (__ax > __ay || ((__ux ^ __uy) & 0x80000000u)) {
        __ux--;
    } else {
        __ux++;
    }
    if ((__ux & 0x7f800000u) == 0x7f800000u && isfinite(__x)) errno = ERANGE;
    return __cppbolt_from_bits_f32((int)__ux);
}

// musl src/math/modf.c
inline double __cppbolt_modf_impl(double __x, double* __iptr) {
    unsigned long long __u = (unsigned long long)__cppbolt_bits_f64(__x);
    unsigned long long __mask;
    int __e = (int)(__u >> 52 & 0x7ff) - 0x3ff;
    if (__e >= 52) {
        *__iptr = __x;
        if (__e == 0x400 && __u << 12 != 0) return __x;
        __u &= 1ULL << 63;
        return __cppbolt_from_bits_f64((long long)__u);
    }
    if (__e < 0) {
        __u &= 1ULL << 63;
        *__iptr = __cppbolt_from_bits_f64((long long)__u);
        return __x;
    }
    __mask = ~0ULL >> 12 >> __e;
    if ((__u & __mask) == 0) {
        *__iptr = __x;
        __u &= 1ULL << 63;
        return __cppbolt_from_bits_f64((long long)__u);
    }
    __u &= ~__mask;
    *__iptr = __cppbolt_from_bits_f64((long long)__u);
    return __x - *__iptr;
}

// musl src/math/modff.c
inline float __cppbolt_modff_impl(float __x, float* __iptr) {
    unsigned int __u = (unsigned int)__cppbolt_bits_f32(__x);
    unsigned int __mask;
    int __e = (int)(__u >> 23 & 0xff) - 0x7f;
    if (__e >= 23) {
        *__iptr = __x;
        if (__e == 0x80 && __u << 9 != 0) return __x;
        __u &= 0x80000000u;
        return __cppbolt_from_bits_f32((int)__u);
    }
    if (__e < 0) {
        __u &= 0x80000000u;
        *__iptr = __cppbolt_from_bits_f32((int)__u);
        return __x;
    }
    __mask = 0x007fffffu >> __e;
    if ((__u & __mask) == 0) {
        *__iptr = __x;
        __u &= 0x80000000u;
        return __cppbolt_from_bits_f32((int)__u);
    }
    __u &= ~__mask;
    *__iptr = __cppbolt_from_bits_f32((int)__u);
    return __x - *__iptr;
}
#endif

inline double fmod(double __x, double __y) {
#ifdef __CPP_WASM__
    if (__y == 0.0 || isinf(__x)) errno = EDOM;
    return __cppbolt_fmod_impl(__x, __y);
#else
    return __builtin_fmod(__x, __y);
#endif
}

inline float fmodf(float __x, float __y) {
#ifdef __CPP_WASM__
    if (__y == 0.0f || isinf(__x)) errno = EDOM;
    return __cppbolt_fmodf_impl(__x, __y);
#else
    return __builtin_fmodf(__x, __y);
#endif
}

inline long double fmodl(long double __x, long double __y) {
#ifdef __CPP_WASM__
    return (long double)fmod((double)__x, (double)__y);
#else
    return __builtin_fmodl(__x, __y);
#endif
}

inline double copysign(double __x, double __y) { return __cppbolt_copysign_f64(__x, __y); }
inline float copysignf(float __x, float __y) { return __cppbolt_copysign_f32(__x, __y); }
inline long double copysignl(long double __x, long double __y) {
    return (long double)__cppbolt_copysign_f64((double)__x, (double)__y);
}

inline double fdim(double __x, double __y) {
    if (isnan(__x)) return __x;
    if (isnan(__y)) return __y;
    if (__x > __y) {
        double __r = __x - __y;
        if (isinf(__r) && isfinite(__x) && isfinite(__y)) errno = ERANGE;
        return __r;
    }
    return 0.0;
}

inline float fdimf(float __x, float __y) {
    if (isnan(__x)) return __x;
    if (isnan(__y)) return __y;
    if (__x > __y) {
        float __r = __x - __y;
        if (isinf(__r) && isfinite(__x) && isfinite(__y)) errno = ERANGE;
        return __r;
    }
    return 0.0f;
}

inline long double fdiml(long double __x, long double __y) {
    return (long double)fdim((double)__x, (double)__y);
}

inline double fmax(double __x, double __y) {
    if (isnan(__x)) return __y;
    if (isnan(__y)) return __x;
    if (signbit(__x) != signbit(__y)) return signbit(__x) ? __y : __x;
    return __x < __y ? __y : __x;
}

inline float fmaxf(float __x, float __y) {
    if (isnan(__x)) return __y;
    if (isnan(__y)) return __x;
    if (signbit(__x) != signbit(__y)) return signbit(__x) ? __y : __x;
    return __x < __y ? __y : __x;
}

inline long double fmaxl(long double __x, long double __y) {
    return (long double)fmax((double)__x, (double)__y);
}

inline double fmin(double __x, double __y) {
    if (isnan(__x)) return __y;
    if (isnan(__y)) return __x;
    if (signbit(__x) != signbit(__y)) return signbit(__x) ? __x : __y;
    return __x < __y ? __x : __y;
}

inline float fminf(float __x, float __y) {
    if (isnan(__x)) return __y;
    if (isnan(__y)) return __x;
    if (signbit(__x) != signbit(__y)) return signbit(__x) ? __x : __y;
    return __x < __y ? __x : __y;
}

inline long double fminl(long double __x, long double __y) {
    return (long double)fmin((double)__x, (double)__y);
}

inline double modf(double __x, double* __iptr) {
#ifdef __CPP_WASM__
    return __cppbolt_modf_impl(__x, __iptr);
#else
    return __builtin_modf(__x, __iptr);
#endif
}

inline float modff(float __x, float* __iptr) {
#ifdef __CPP_WASM__
    return __cppbolt_modff_impl(__x, __iptr);
#else
    return __builtin_modff(__x, __iptr);
#endif
}

inline long double modfl(long double __x, long double* __iptr) {
#ifdef __CPP_WASM__
    double __i = 0.0;
    long double __f = (long double)modf((double)__x, &__i);
    *__iptr = (long double)__i;
    return __f;
#else
    return __builtin_modfl(__x, __iptr);
#endif
}

inline int ilogb(double __x) {
#ifdef __CPP_WASM__
    unsigned long long __i = (unsigned long long)__cppbolt_bits_f64(__x);
    int __e = (int)(__i >> 52 & 0x7ff);
    if (!__e) {
        __i <<= 12;
        if (__i == 0) {
            errno = EDOM;
            return FP_ILOGB0;
        }
        for (__e = -0x3ff; __i >> 63 == 0; __e--, __i <<= 1)
            ;
        return __e;
    }
    if (__e == 0x7ff) {
        errno = EDOM;
        return __i << 12 ? FP_ILOGBNAN : 2147483647;
    }
    return __e - 0x3ff;
#else
    return __builtin_ilogb(__x);
#endif
}

inline int ilogbf(float __x) {
#ifdef __CPP_WASM__
    unsigned int __i = (unsigned int)__cppbolt_bits_f32(__x);
    int __e = (int)(__i >> 23 & 0xff);
    if (!__e) {
        __i <<= 9;
        if (__i == 0) {
            errno = EDOM;
            return FP_ILOGB0;
        }
        for (__e = -0x7f; __i >> 31 == 0; __e--, __i <<= 1)
            ;
        return __e;
    }
    if (__e == 0xff) {
        errno = EDOM;
        return __i << 9 ? FP_ILOGBNAN : 2147483647;
    }
    return __e - 0x7f;
#else
    return __builtin_ilogbf(__x);
#endif
}

inline int ilogbl(long double __x) {
#ifdef __CPP_WASM__
    return ilogb((double)__x);
#else
    return __builtin_ilogbl(__x);
#endif
}

inline double logb(double __x) {
    if (!isfinite(__x)) return __x * __x;
    if (__x == 0.0) {
        errno = ERANGE;
        return -__builtin_huge_val();
    }
    return (double)ilogb(__x);
}

inline float logbf(float __x) {
    if (!isfinite(__x)) return __x * __x;
    if (__x == 0.0f) {
        errno = ERANGE;
        return -__builtin_huge_valf();
    }
    return (float)ilogbf(__x);
}

inline long double logbl(long double __x) {
    return (long double)logb((double)__x);
}

// scalbn and ldexp are the same operation: scale by two to an int exponent.
inline double scalbn(double __x, int __n) { return ldexp(__x, __n); }
inline float scalbnf(float __x, int __n) { return ldexpf(__x, __n); }
inline long double scalbnl(long double __x, int __n) { return ldexpl(__x, __n); }

inline double scalbln(double __x, long __n) {
    if (__n > 2147483647L) __n = 2147483647L;
    else if (__n < -2147483647L - 1) __n = -2147483647L - 1;
    return scalbn(__x, (int)__n);
}

inline float scalblnf(float __x, long __n) {
    if (__n > 2147483647L) __n = 2147483647L;
    else if (__n < -2147483647L - 1) __n = -2147483647L - 1;
    return scalbnf(__x, (int)__n);
}

inline long double scalblnl(long double __x, long __n) {
    if (__n > 2147483647L) __n = 2147483647L;
    else if (__n < -2147483647L - 1) __n = -2147483647L - 1;
    return scalbnl(__x, (int)__n);
}

inline double nextafter(double __x, double __y) {
#ifdef __CPP_WASM__
    return __cppbolt_nextafter_impl(__x, __y);
#else
    return __builtin_nextafter(__x, __y);
#endif
}

inline float nextafterf(float __x, float __y) {
#ifdef __CPP_WASM__
    return __cppbolt_nextafterf_impl(__x, __y);
#else
    return __builtin_nextafterf(__x, __y);
#endif
}

inline long double nextafterl(long double __x, long double __y) {
#ifdef __CPP_WASM__
    return (long double)nextafter((double)__x, (double)__y);
#else
    return __builtin_nextafterl(__x, __y);
#endif
}

inline double nexttoward(double __x, long double __y) {
#ifdef __CPP_WASM__
    if (isnan(__x) || isnan(__y)) return __x + (double)__y;
    if ((long double)__x == __y) return (double)__y;
    return __x < __y ? nextafter(__x, __builtin_huge_val())
                     : nextafter(__x, -__builtin_huge_val());
#else
    return __builtin_nexttoward(__x, __y);
#endif
}

inline float nexttowardf(float __x, long double __y) {
#ifdef __CPP_WASM__
    if (isnan(__x) || isnan(__y)) return __x + (float)__y;
    if ((long double)__x == __y) return (float)__y;
    return __x < __y ? nextafterf(__x, __builtin_huge_valf())
                     : nextafterf(__x, -__builtin_huge_valf());
#else
    return __builtin_nexttowardf(__x, __y);
#endif
}

inline long double nexttowardl(long double __x, long double __y) {
#ifdef __CPP_WASM__
    return (long double)nexttoward((double)__x, __y);
#else
    return __builtin_nexttowardl(__x, __y);
#endif
}

inline double nan(const char* __tag) {
    (void)__tag;
    return __builtin_nan("");
}

inline float nanf(const char* __tag) {
    (void)__tag;
    return __builtin_nanf("");
}

inline long double nanl(const char* __tag) {
    (void)__tag;
    return __builtin_nanl("");
}

// C++ [c.math] additions: float and long double overloads plus a promoted
// template for integral and mixed arguments.
inline float fmod(float __x, float __y) { return fmodf(__x, __y); }
inline long double fmod(long double __x, long double __y) { return fmodl(__x, __y); }
inline float copysign(float __x, float __y) { return copysignf(__x, __y); }
inline long double copysign(long double __x, long double __y) {
    return copysignl(__x, __y);
}
inline float fdim(float __x, float __y) { return fdimf(__x, __y); }
inline long double fdim(long double __x, long double __y) { return fdiml(__x, __y); }
inline float fmax(float __x, float __y) { return fmaxf(__x, __y); }
inline long double fmax(long double __x, long double __y) { return fmaxl(__x, __y); }
inline float fmin(float __x, float __y) { return fminf(__x, __y); }
inline long double fmin(long double __x, long double __y) { return fminl(__x, __y); }
inline float modf(float __x, float* __iptr) { return modff(__x, __iptr); }
inline long double modf(long double __x, long double* __iptr) { return modfl(__x, __iptr); }
inline float logb(float __x) { return logbf(__x); }
inline long double logb(long double __x) { return logbl(__x); }
inline float scalbn(float __x, int __n) { return scalbnf(__x, __n); }
inline long double scalbn(long double __x, int __n) { return scalbnl(__x, __n); }
inline float scalbln(float __x, long __n) { return scalblnf(__x, __n); }
inline long double scalbln(long double __x, long __n) { return scalblnl(__x, __n); }
inline float nextafter(float __x, float __y) { return nextafterf(__x, __y); }
inline long double nextafter(long double __x, long double __y) {
    return nextafterl(__x, __y);
}
inline float nexttoward(float __x, long double __y) { return nexttowardf(__x, __y); }
inline long double nexttoward(long double __x, long double __y) {
    return nexttowardl(__x, __y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
fmod(_Tp __x, _Up __y) {
    return fmod((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
copysign(_Tp __x, _Up __y) {
    return copysign((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
fdim(_Tp __x, _Up __y) {
    return fdim((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
fmax(_Tp __x, _Up __y) {
    return fmax((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
fmin(_Tp __x, _Up __y) {
    return fmin((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
modf(_Tp __x, double* __iptr) {
    return modf((double)__x, __iptr);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, int>::type ilogb(_Tp __x) {
    return ilogb((double)__x);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type logb(_Tp __x) {
    return logb((double)__x);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
scalbn(_Tp __x, int __n) {
    return scalbn((double)__x, __n);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
scalbln(_Tp __x, long __n) {
    return scalbln((double)__x, __n);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
nextafter(_Tp __x, _Up __y) {
    return nextafter((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}

#endif
