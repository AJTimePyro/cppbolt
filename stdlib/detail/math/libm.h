#ifndef _DETAIL_MATH_LIBM_H_
#define _DETAIL_MATH_LIBM_H_

#include <float.h>

// The WebAssembly implementations are ports of musl 1.2.5 (MIT license) or
// fdlibm (Sun Microsystems permissive notice); the original notices are kept
// with each function.

inline unsigned long long __cppbolt_u64_bits(double __x) {
    return (unsigned long long)__cppbolt_bits_f64(__x);
}

inline double __cppbolt_u64_from(unsigned long long __b) {
    return __cppbolt_from_bits_f64((long long)__b);
}

inline unsigned int __cppbolt_u32_bits(float __x) {
    return (unsigned int)__cppbolt_bits_f32(__x);
}

inline float __cppbolt_u32_from(unsigned int __b) {
    return __cppbolt_from_bits_f32((int)__b);
}

#ifdef __CPP_WASM__
inline int __cppbolt_clz64(unsigned long long __x) {
    int __n = 0;
    if (__x == 0) return 64;
    while (!(__x & (1ULL << 63))) {
        __x <<= 1;
        __n++;
    }
    return __n;
}

// musl src/math/fma.c, which builds on Dekker's exact product and TwoSum.
struct __cppbolt_num {
    unsigned long long m;
    int e;
    int sign;
};

inline __cppbolt_num __cppbolt_normalize(double __x) {
    unsigned long long __ix = __cppbolt_u64_bits(__x);
    int __e = (int)(__ix >> 52);
    int __sign = __e & 0x800;
    __e &= 0x7ff;
    if (!__e) {
        __ix = __cppbolt_u64_bits(__x * 9223372036854775808.0);
        __e = (int)(__ix >> 52) & 0x7ff;
        __e = __e ? __e - 63 : 0x800;
    }
    __ix &= (1ULL << 52) - 1;
    __ix |= 1ULL << 52;
    __ix <<= 1;
    __e -= 0x3ff + 52 + 1;
    __cppbolt_num __r = {__ix, __e, __sign};
    return __r;
}

inline void __cppbolt_mul64(unsigned long long* __hi, unsigned long long* __lo,
                            unsigned long long __x, unsigned long long __y) {
    unsigned long long __t1, __t2, __t3;
    unsigned long long __xlo = (unsigned int)__x, __xhi = __x >> 32;
    unsigned long long __ylo = (unsigned int)__y, __yhi = __y >> 32;
    __t1 = __xlo * __ylo;
    __t2 = __xlo * __yhi + __xhi * __ylo;
    __t3 = __xhi * __yhi;
    *__lo = __t1 + (__t2 << 32);
    *__hi = __t3 + (__t2 >> 32) + (__t1 > *__lo);
}

inline double __cppbolt_fma_impl(double __x, double __y, double __z) {
    const int __zeroinfnan = 0x7ff - 0x3ff - 52 - 1;
    __cppbolt_num __nx = __cppbolt_normalize(__x);
    __cppbolt_num __ny = __cppbolt_normalize(__y);
    __cppbolt_num __nz = __cppbolt_normalize(__z);

    if (__nx.e >= __zeroinfnan || __ny.e >= __zeroinfnan) return __x * __y + __z;
    if (__nz.e >= __zeroinfnan) {
        if (__nz.e > __zeroinfnan) return __x * __y + __z;
        return __z;
    }

    unsigned long long __rhi, __rlo, __zhi, __zlo;
    __cppbolt_mul64(&__rhi, &__rlo, __nx.m, __ny.m);

    int __e = __nx.e + __ny.e;
    int __d = __nz.e - __e;
    if (__d > 0) {
        if (__d < 64) {
            __zlo = __nz.m << __d;
            __zhi = __nz.m >> (64 - __d);
        } else {
            __zlo = 0;
            __zhi = __nz.m;
            __e = __nz.e - 64;
            __d -= 64;
            if (__d == 0) {
            } else if (__d < 64) {
                __rlo = __rhi << (64 - __d) | __rlo >> __d | !!(__rlo << (64 - __d));
                __rhi = __rhi >> __d;
            } else {
                __rlo = 1;
                __rhi = 0;
            }
        }
    } else {
        __zhi = 0;
        __d = -__d;
        if (__d == 0) {
            __zlo = __nz.m;
        } else if (__d < 64) {
            __zlo = __nz.m >> __d | !!(__nz.m << (64 - __d));
        } else {
            __zlo = 1;
        }
    }

    int __sign = __nx.sign ^ __ny.sign;
    int __samesign = !(__sign ^ __nz.sign);
    int __nonzero = 1;
    if (__samesign) {
        __rlo += __zlo;
        __rhi += __zhi + (__rlo < __zlo);
    } else {
        unsigned long long __t = __rlo;
        __rlo -= __zlo;
        __rhi = __rhi - __zhi - (__t < __rlo);
        if (__rhi >> 63) {
            __rlo = -__rlo;
            __rhi = -__rhi - !!__rlo;
            __sign = !__sign;
        }
        __nonzero = !!__rhi;
    }

    if (__nonzero) {
        __e += 64;
        __d = __cppbolt_clz64(__rhi) - 1;
        __rhi = __rhi << __d | __rlo >> (64 - __d) | !!(__rlo << __d);
    } else if (__rlo) {
        __d = __cppbolt_clz64(__rlo) - 1;
        if (__d < 0) __rhi = __rlo >> 1 | (__rlo & 1);
        else __rhi = __rlo << __d;
    } else {
        return __x * __y + __z;
    }
    __e -= __d;

    long long __i = (long long)__rhi;
    if (__sign) __i = -__i;
    double __r = (double)__i;

    if (__e < -1022 - 62) {
        if (__e == -1022 - 63) {
            double __c = 9223372036854775808.0;
            if (__sign) __c = -__c;
            if (__r == __c) {
                float __fltmin = 1.0842021401737618e-19 * FLT_MIN * (float)__r;
                return DBL_MIN / FLT_MIN * __fltmin;
            }
            if (__rhi << 53) {
                __i = (long long)(__rhi >> 1 | (__rhi & 1) | 1ULL << 62);
                if (__sign) __i = -__i;
                __r = (double)__i;
                __r = 2 * __r - __c;
                double tiny = DBL_MIN / FLT_MIN * __r;
                __r += (double)(tiny * tiny) * (__r - __r);
            }
        } else {
            __d = 10;
            __i = (long long)((__rhi >> __d | !!(__rhi << (64 - __d))) << __d);
            if (__sign) __i = -__i;
            __r = (double)__i;
        }
    }
    return scalbn(__r, __e);
}

// musl src/math/fmaf.c. WebAssembly always rounds to nearest, so the
// rounding-mode bail-out is not needed.
inline float __cppbolt_fmaf_impl(float __x, float __y, float __z) {
    double __xy = (double)__x * __y;
    double __result = __xy + __z;
    unsigned long long __u = __cppbolt_u64_bits(__result);
    int __e = (int)(__u >> 52 & 0x7ff);
    if ((__u & 0x1fffffff) != 0x10000000 || __e == 0x7ff ||
        (__result - __xy == __z && __result - __z == __xy)) {
        return (float)__result;
    }
    double __err;
    int __neg = (int)(__u >> 63);
    if (__neg == (__z > __xy)) __err = __xy - __result + __z;
    else __err = __z - __result + __xy;
    if (__neg == (__err < 0)) __u++;
    else __u--;
    return (float)__cppbolt_u64_from(__u);
}

// musl src/math/remquo.c
inline double __cppbolt_remquo_impl(double __x, double __y, int* __quo) {
    unsigned long long __ux = __cppbolt_u64_bits(__x);
    unsigned long long __uy = __cppbolt_u64_bits(__y);
    int __ex = (int)(__ux >> 52) & 0x7ff;
    int __ey = (int)(__uy >> 52) & 0x7ff;
    int __sx = (int)(__ux >> 63);
    int __sy = (int)(__uy >> 63);
    unsigned int __q;
    unsigned long long __i;
    unsigned long long __uxi = __ux;

    *__quo = 0;
    if (__uy << 1 == 0 || isnan(__y) || __ex == 0x7ff) return (__x * __y) / (__x * __y);
    if (__ux << 1 == 0) return __x;

    if (!__ex) {
        for (__i = __uxi << 12; __i >> 63 == 0; __ex--, __i <<= 1)
            ;
        __uxi <<= -__ex + 1;
    } else {
        __uxi &= 0x000fffffffffffffULL;
        __uxi |= 1ULL << 52;
    }
    if (!__ey) {
        for (__i = __uy << 12; __i >> 63 == 0; __ey--, __i <<= 1)
            ;
        __uy <<= -__ey + 1;
    } else {
        __uy &= 0x000fffffffffffffULL;
        __uy |= 1ULL << 52;
    }

    __q = 0;
    if (__ex < __ey) {
        if (__ex + 1 != __ey) return __x;
    } else {
        for (; __ex > __ey; __ex--) {
            __i = __uxi - __uy;
            if (__i >> 63 == 0) {
                __uxi = __i;
                __q++;
            }
            __uxi <<= 1;
            __q <<= 1;
        }
        __i = __uxi - __uy;
        if (__i >> 63 == 0) {
            __uxi = __i;
            __q++;
        }
        if (__uxi == 0) __ex = -60;
        else
            for (; __uxi >> 52 == 0; __uxi <<= 1, __ex--)
                ;
    }
    if (__ex > 0) {
        __uxi -= 1ULL << 52;
        __uxi |= (unsigned long long)__ex << 52;
    } else {
        __uxi >>= -__ex + 1;
    }
    __x = __cppbolt_u64_from(__uxi);
    if (__sy) __y = -__y;
    if (__ex == __ey || (__ex + 1 == __ey && (2 * __x > __y || (2 * __x == __y && __q % 2)))) {
        __x -= __y;
        __q++;
    }
    __q &= 0x7fffffff;
    *__quo = __sx ^ __sy ? -(int)__q : (int)__q;
    return __sx ? -__x : __x;
}

// musl src/math/remquof.c
inline float __cppbolt_remquof_impl(float __x, float __y, int* __quo) {
    unsigned int __ux = __cppbolt_u32_bits(__x);
    unsigned int __uy = __cppbolt_u32_bits(__y);
    int __ex = (int)(__ux >> 23) & 0xff;
    int __ey = (int)(__uy >> 23) & 0xff;
    int __sx = (int)(__ux >> 31);
    int __sy = (int)(__uy >> 31);
    unsigned int __q;
    unsigned int __i;
    unsigned int __uxi = __ux;

    *__quo = 0;
    if (__uy << 1 == 0 || isnan(__y) || __ex == 0xff) return (__x * __y) / (__x * __y);
    if (__ux << 1 == 0) return __x;

    if (!__ex) {
        for (__i = __uxi << 9; __i >> 31 == 0; __ex--, __i <<= 1)
            ;
        __uxi <<= -__ex + 1;
    } else {
        __uxi &= 0x007fffffu;
        __uxi |= 1u << 23;
    }
    if (!__ey) {
        for (__i = __uy << 9; __i >> 31 == 0; __ey--, __i <<= 1)
            ;
        __uy <<= -__ey + 1;
    } else {
        __uy &= 0x007fffffu;
        __uy |= 1u << 23;
    }

    __q = 0;
    if (__ex < __ey) {
        if (__ex + 1 != __ey) return __x;
    } else {
        for (; __ex > __ey; __ex--) {
            __i = __uxi - __uy;
            if (__i >> 31 == 0) {
                __uxi = __i;
                __q++;
            }
            __uxi <<= 1;
            __q <<= 1;
        }
        __i = __uxi - __uy;
        if (__i >> 31 == 0) {
            __uxi = __i;
            __q++;
        }
        if (__uxi == 0) __ex = -30;
        else
            for (; __uxi >> 23 == 0; __uxi <<= 1, __ex--)
                ;
    }
    if (__ex > 0) {
        __uxi -= 1u << 23;
        __uxi |= (unsigned int)__ex << 23;
    } else {
        __uxi >>= -__ex + 1;
    }
    __x = __cppbolt_u32_from(__uxi);
    if (__sy) __y = -__y;
    if (__ex == __ey || (__ex + 1 == __ey && (2 * __x > __y || (2 * __x == __y && __q % 2)))) {
        __x -= __y;
        __q++;
    }
    __q &= 0x7fffffff;
    *__quo = __sx ^ __sy ? -(int)__q : (int)__q;
    return __sx ? -__x : __x;
}
#endif

inline double fma(double __x, double __y, double __z) {
#ifdef __CPP_WASM__
    double __r = __cppbolt_fma_impl(__x, __y, __z);
    if (isinf(__r) && isfinite(__x) && isfinite(__y) && isfinite(__z)) errno = ERANGE;
    else if (isnan(__r) && isinf(__x) && __y == 0.0) errno = EDOM;
    return __r;
#else
    return __builtin_fma(__x, __y, __z);
#endif
}

inline float fmaf(float __x, float __y, float __z) {
#ifdef __CPP_WASM__
    float __r = __cppbolt_fmaf_impl(__x, __y, __z);
    if (isinf(__r) && isfinite(__x) && isfinite(__y) && isfinite(__z)) errno = ERANGE;
    else if (isnan(__r) && isinf(__x) && __y == 0.0f) errno = EDOM;
    return __r;
#else
    return __builtin_fmaf(__x, __y, __z);
#endif
}

inline long double fmal(long double __x, long double __y, long double __z) {
#ifdef __CPP_WASM__
    return (long double)fma((double)__x, (double)__y, (double)__z);
#else
    return __builtin_fmal(__x, __y, __z);
#endif
}

inline double remquo(double __x, double __y, int* __quo) {
#ifdef __CPP_WASM__
    if (__y == 0.0 || isinf(__x)) errno = EDOM;
    return __cppbolt_remquo_impl(__x, __y, __quo);
#else
    return __builtin_remquo(__x, __y, __quo);
#endif
}

inline float remquof(float __x, float __y, int* __quo) {
#ifdef __CPP_WASM__
    if (__y == 0.0f || isinf(__x)) errno = EDOM;
    return __cppbolt_remquof_impl(__x, __y, __quo);
#else
    return __builtin_remquof(__x, __y, __quo);
#endif
}

inline long double remquol(long double __x, long double __y, int* __quo) {
#ifdef __CPP_WASM__
    int __q = 0;
    long double __r = (long double)remquo((double)__x, (double)__y, &__q);
    *__quo = __q;
    return __r;
#else
    return __builtin_remquol(__x, __y, __quo);
#endif
}

inline double remainder(double __x, double __y) {
    int __q;
    return remquo(__x, __y, &__q);
}

inline float remainderf(float __x, float __y) {
    int __q;
    return remquof(__x, __y, &__q);
}

inline long double remainderl(long double __x, long double __y) {
    int __q;
    return remquol(__x, __y, &__q);
}

#ifdef __CPP_WASM__
// musl src/math/erf.c and erff.c (fdlibm origin).
static const double __cppbolt_erf_erx = 8.45062911510467529297e-01;
static const double __cppbolt_erf_efx8 = 1.02703333676410069053e+00;
static const double __cppbolt_erf_pp0 = 1.28379167095512558561e-01;
static const double __cppbolt_erf_pp1 = -3.25042107247001499370e-01;
static const double __cppbolt_erf_pp2 = -2.84817495755985104766e-02;
static const double __cppbolt_erf_pp3 = -5.77027029648944159157e-03;
static const double __cppbolt_erf_pp4 = -2.37630166566501626084e-05;
static const double __cppbolt_erf_qq1 = 3.97917223959155352819e-01;
static const double __cppbolt_erf_qq2 = 6.50222499887672944485e-02;
static const double __cppbolt_erf_qq3 = 5.08130628187576562776e-03;
static const double __cppbolt_erf_qq4 = 1.32494738004321644526e-04;
static const double __cppbolt_erf_qq5 = -3.96022827877536812320e-06;
static const double __cppbolt_erf_pa0 = -2.36211856075265944077e-03;
static const double __cppbolt_erf_pa1 = 4.14856118683748331666e-01;
static const double __cppbolt_erf_pa2 = -3.72207876035701323847e-01;
static const double __cppbolt_erf_pa3 = 3.18346619901161753674e-01;
static const double __cppbolt_erf_pa4 = -1.10894694282396677476e-01;
static const double __cppbolt_erf_pa5 = 3.54783043256182359371e-02;
static const double __cppbolt_erf_pa6 = -2.16637559486879084300e-03;
static const double __cppbolt_erf_qa1 = 1.06420880400844228286e-01;
static const double __cppbolt_erf_qa2 = 5.40397917702171048937e-01;
static const double __cppbolt_erf_qa3 = 7.18286544141962662868e-02;
static const double __cppbolt_erf_qa4 = 1.26171219808761642112e-01;
static const double __cppbolt_erf_qa5 = 1.36370839120290507362e-02;
static const double __cppbolt_erf_qa6 = 1.19844998467991074170e-02;
static const double __cppbolt_erf_ra0 = -9.86494403484714822705e-03;
static const double __cppbolt_erf_ra1 = -6.93858572707181764372e-01;
static const double __cppbolt_erf_ra2 = -1.05586262253232909814e+01;
static const double __cppbolt_erf_ra3 = -6.23753324503260060396e+01;
static const double __cppbolt_erf_ra4 = -1.62396669462573470355e+02;
static const double __cppbolt_erf_ra5 = -1.84605092906711035994e+02;
static const double __cppbolt_erf_ra6 = -8.12874355063065934246e+01;
static const double __cppbolt_erf_ra7 = -9.81432934416914548592e+00;
static const double __cppbolt_erf_sa1 = 1.96512716674392571292e+01;
static const double __cppbolt_erf_sa2 = 1.37657754143519042600e+02;
static const double __cppbolt_erf_sa3 = 4.34565877475229228821e+02;
static const double __cppbolt_erf_sa4 = 6.45387271733267880336e+02;
static const double __cppbolt_erf_sa5 = 4.29008140027567833386e+02;
static const double __cppbolt_erf_sa6 = 1.08635005541779435134e+02;
static const double __cppbolt_erf_sa7 = 6.57024977031928170135e+00;
static const double __cppbolt_erf_sa8 = -6.04244152148580987438e-02;
static const double __cppbolt_erf_rb0 = -9.86494292470009928597e-03;
static const double __cppbolt_erf_rb1 = -7.99283237680523006574e-01;
static const double __cppbolt_erf_rb2 = -1.77579549177547519889e+01;
static const double __cppbolt_erf_rb3 = -1.60636384855821916062e+02;
static const double __cppbolt_erf_rb4 = -6.37566443368389627722e+02;
static const double __cppbolt_erf_rb5 = -1.02509513161107724954e+03;
static const double __cppbolt_erf_rb6 = -4.83519191608651397019e+02;
static const double __cppbolt_erf_sb1 = 3.03380607434824582924e+01;
static const double __cppbolt_erf_sb2 = 3.25792512996573918826e+02;
static const double __cppbolt_erf_sb3 = 1.53672958608443695994e+03;
static const double __cppbolt_erf_sb4 = 3.19985821950859553908e+03;
static const double __cppbolt_erf_sb5 = 2.55305040643316442583e+03;
static const double __cppbolt_erf_sb6 = 4.74528541206955367215e+02;
static const double __cppbolt_erf_sb7 = -2.24409524465858183362e+01;

inline double __cppbolt_erfc1(double __x) {
    double __s = fabs(__x) - 1;
    double __P = __cppbolt_erf_pa0 + __s * (__cppbolt_erf_pa1 + __s * (__cppbolt_erf_pa2 + __s * (__cppbolt_erf_pa3 + __s * (__cppbolt_erf_pa4 + __s * (__cppbolt_erf_pa5 + __s * __cppbolt_erf_pa6)))));
    double __Q = 1 + __s * (__cppbolt_erf_qa1 + __s * (__cppbolt_erf_qa2 + __s * (__cppbolt_erf_qa3 + __s * (__cppbolt_erf_qa4 + __s * (__cppbolt_erf_qa5 + __s * __cppbolt_erf_qa6)))));
    return 1 - __cppbolt_erf_erx - __P / __Q;
}

inline double __cppbolt_erfc2(unsigned int __ix, double __x) {
    double __s, __R, __S, __z;
    if (__ix < 0x3ff40000) return __cppbolt_erfc1(__x);
    __x = fabs(__x);
    __s = 1 / (__x * __x);
    if (__ix < 0x4006db6d) {
        __R = __cppbolt_erf_ra0 + __s * (__cppbolt_erf_ra1 + __s * (__cppbolt_erf_ra2 + __s * (__cppbolt_erf_ra3 + __s * (__cppbolt_erf_ra4 + __s * (__cppbolt_erf_ra5 + __s * (__cppbolt_erf_ra6 + __s * __cppbolt_erf_ra7))))));
        __S = 1.0 + __s * (__cppbolt_erf_sa1 + __s * (__cppbolt_erf_sa2 + __s * (__cppbolt_erf_sa3 + __s * (__cppbolt_erf_sa4 + __s * (__cppbolt_erf_sa5 + __s * (__cppbolt_erf_sa6 + __s * (__cppbolt_erf_sa7 + __s * __cppbolt_erf_sa8)))))));
    } else {
        __R = __cppbolt_erf_rb0 + __s * (__cppbolt_erf_rb1 + __s * (__cppbolt_erf_rb2 + __s * (__cppbolt_erf_rb3 + __s * (__cppbolt_erf_rb4 + __s * (__cppbolt_erf_rb5 + __s * __cppbolt_erf_rb6)))));
        __S = 1.0 + __s * (__cppbolt_erf_sb1 + __s * (__cppbolt_erf_sb2 + __s * (__cppbolt_erf_sb3 + __s * (__cppbolt_erf_sb4 + __s * (__cppbolt_erf_sb5 + __s * (__cppbolt_erf_sb6 + __s * __cppbolt_erf_sb7))))));
    }
    __z = __x;
    __z = __cppbolt_u64_from(__cppbolt_u64_bits(__z) & (((1ULL << 32) - 1) << 32));
    return exp(-__z * __z - 0.5625) * exp((__z - __x) * (__z + __x) + __R / __S) / __x;
}

// musl src/math/erff.c and erfcf (float coefficients).
static const float __cppbolt_erff_erx = 8.4506291151e-01f;
static const float __cppbolt_erff_efx8 = 1.0270333290e+00f;
static const float __cppbolt_erff_pp0 = 1.2837916613e-01f;
static const float __cppbolt_erff_pp1 = -3.2504209876e-01f;
static const float __cppbolt_erff_pp2 = -2.8481749818e-02f;
static const float __cppbolt_erff_pp3 = -5.7702702470e-03f;
static const float __cppbolt_erff_pp4 = -2.3763017452e-05f;
static const float __cppbolt_erff_qq1 = 3.9791721106e-01f;
static const float __cppbolt_erff_qq2 = 6.5022252500e-02f;
static const float __cppbolt_erff_qq3 = 5.0813062117e-03f;
static const float __cppbolt_erff_qq4 = 1.3249473704e-04f;
static const float __cppbolt_erff_qq5 = -3.9602282413e-06f;
static const float __cppbolt_erff_pa0 = -2.3621185683e-03f;
static const float __cppbolt_erff_pa1 = 4.1485610604e-01f;
static const float __cppbolt_erff_pa2 = -3.7220788002e-01f;
static const float __cppbolt_erff_pa3 = 3.1834661961e-01f;
static const float __cppbolt_erff_pa4 = -1.1089469492e-01f;
static const float __cppbolt_erff_pa5 = 3.5478305072e-02f;
static const float __cppbolt_erff_pa6 = -2.1663755178e-03f;
static const float __cppbolt_erff_qa1 = 1.0642088205e-01f;
static const float __cppbolt_erff_qa2 = 5.4039794207e-01f;
static const float __cppbolt_erff_qa3 = 7.1828655899e-02f;
static const float __cppbolt_erff_qa4 = 1.2617121637e-01f;
static const float __cppbolt_erff_qa5 = 1.3637083583e-02f;
static const float __cppbolt_erff_qa6 = 1.1984500103e-02f;
static const float __cppbolt_erff_ra0 = -9.8649440333e-03f;
static const float __cppbolt_erff_ra1 = -6.9385856390e-01f;
static const float __cppbolt_erff_ra2 = -1.0558626175e+01f;
static const float __cppbolt_erff_ra3 = -6.2375331879e+01f;
static const float __cppbolt_erff_ra4 = -1.6239666748e+02f;
static const float __cppbolt_erff_ra5 = -1.8460508728e+02f;
static const float __cppbolt_erff_ra6 = -8.1287437439e+01f;
static const float __cppbolt_erff_ra7 = -9.8143291473e+00f;
static const float __cppbolt_erff_sa1 = 1.9651271820e+01f;
static const float __cppbolt_erff_sa2 = 1.3765776062e+02f;
static const float __cppbolt_erff_sa3 = 4.3456588745e+02f;
static const float __cppbolt_erff_sa4 = 6.4538726807e+02f;
static const float __cppbolt_erff_sa5 = 4.2900814819e+02f;
static const float __cppbolt_erff_sa6 = 1.0863500214e+02f;
static const float __cppbolt_erff_sa7 = 6.5702495575e+00f;
static const float __cppbolt_erff_sa8 = -6.0424413532e-02f;
static const float __cppbolt_erff_rb0 = -9.8649431020e-03f;
static const float __cppbolt_erff_rb1 = -7.9928326607e-01f;
static const float __cppbolt_erff_rb2 = -1.7757955551e+01f;
static const float __cppbolt_erff_rb3 = -1.6063638306e+02f;
static const float __cppbolt_erff_rb4 = -6.3756646729e+02f;
static const float __cppbolt_erff_rb5 = -1.0250950928e+03f;
static const float __cppbolt_erff_rb6 = -4.8351919556e+02f;
static const float __cppbolt_erff_sb1 = 3.0338060379e+01f;
static const float __cppbolt_erff_sb2 = 3.2579251099e+02f;
static const float __cppbolt_erff_sb3 = 1.5367296143e+03f;
static const float __cppbolt_erff_sb4 = 3.1998581543e+03f;
static const float __cppbolt_erff_sb5 = 2.5530502930e+03f;
static const float __cppbolt_erff_sb6 = 4.7452853394e+02f;
static const float __cppbolt_erff_sb7 = -2.2440952301e+01f;

inline float __cppbolt_erfc1f(float __x) {
    float __s = fabsf(__x) - 1;
    float __P = __cppbolt_erff_pa0 + __s * (__cppbolt_erff_pa1 + __s * (__cppbolt_erff_pa2 + __s * (__cppbolt_erff_pa3 + __s * (__cppbolt_erff_pa4 + __s * (__cppbolt_erff_pa5 + __s * __cppbolt_erff_pa6)))));
    float __Q = 1 + __s * (__cppbolt_erff_qa1 + __s * (__cppbolt_erff_qa2 + __s * (__cppbolt_erff_qa3 + __s * (__cppbolt_erff_qa4 + __s * (__cppbolt_erff_qa5 + __s * __cppbolt_erff_qa6)))));
    return 1 - __cppbolt_erff_erx - __P / __Q;
}

inline float __cppbolt_erfc2f(unsigned int __ix, float __x) {
    float __s, __R, __S, __z;
    if (__ix < 0x3fa00000) return __cppbolt_erfc1f(__x);
    __x = fabsf(__x);
    __s = 1 / (__x * __x);
    if (__ix < 0x4036db6d) {
        __R = __cppbolt_erff_ra0 + __s * (__cppbolt_erff_ra1 + __s * (__cppbolt_erff_ra2 + __s * (__cppbolt_erff_ra3 + __s * (__cppbolt_erff_ra4 + __s * (__cppbolt_erff_ra5 + __s * (__cppbolt_erff_ra6 + __s * __cppbolt_erff_ra7))))));
        __S = 1.0f + __s * (__cppbolt_erff_sa1 + __s * (__cppbolt_erff_sa2 + __s * (__cppbolt_erff_sa3 + __s * (__cppbolt_erff_sa4 + __s * (__cppbolt_erff_sa5 + __s * (__cppbolt_erff_sa6 + __s * (__cppbolt_erff_sa7 + __s * __cppbolt_erff_sa8)))))));
    } else {
        __R = __cppbolt_erff_rb0 + __s * (__cppbolt_erff_rb1 + __s * (__cppbolt_erff_rb2 + __s * (__cppbolt_erff_rb3 + __s * (__cppbolt_erff_rb4 + __s * (__cppbolt_erff_rb5 + __s * __cppbolt_erff_rb6)))));
        __S = 1.0f + __s * (__cppbolt_erff_sb1 + __s * (__cppbolt_erff_sb2 + __s * (__cppbolt_erff_sb3 + __s * (__cppbolt_erff_sb4 + __s * (__cppbolt_erff_sb5 + __s * (__cppbolt_erff_sb6 + __s * __cppbolt_erff_sb7))))));
    }
    __z = __x;
    __z = __cppbolt_u32_from(__cppbolt_u32_bits(__z) & 0xffffe000u);
    return expf(-__z * __z - 0.5625f) * expf((__z - __x) * (__z + __x) + __R / __S) / __x;
}
#endif

inline double erf(double __x) {
#ifdef __CPP_WASM__
    unsigned int __ix = (unsigned int)(__cppbolt_u64_bits(__x) >> 32);
    int __sign = (int)(__ix >> 31);
    __ix &= 0x7fffffff;
    if (__ix >= 0x7ff00000) return 1 - 2 * __sign + 1 / __x;
    if (__ix < 0x3feb0000) {
        if (__ix < 0x3e300000) return 0.125 * (8 * __x + __cppbolt_erf_efx8 * __x);
        double __z = __x * __x;
        double __r = __cppbolt_erf_pp0 + __z * (__cppbolt_erf_pp1 + __z * (__cppbolt_erf_pp2 + __z * (__cppbolt_erf_pp3 + __z * __cppbolt_erf_pp4)));
        double __s = 1.0 + __z * (__cppbolt_erf_qq1 + __z * (__cppbolt_erf_qq2 + __z * (__cppbolt_erf_qq3 + __z * (__cppbolt_erf_qq4 + __z * __cppbolt_erf_qq5))));
        double __y = __r / __s;
        return __x + __x * __y;
    }
    double __y;
    if (__ix < 0x40180000) __y = 1 - __cppbolt_erfc2(__ix, __x);
    else __y = 1 - DBL_MIN;
    return __sign ? -__y : __y;
#else
    return __builtin_erf(__x);
#endif
}

inline float erff(float __x) {
#ifdef __CPP_WASM__
    unsigned int __ix = __cppbolt_u32_bits(__x);
    int __sign = (int)(__ix >> 31);
    __ix &= 0x7fffffff;
    if (__ix >= 0x7f800000) return 1 - 2 * __sign + 1 / __x;
    if (__ix < 0x3f580000) {
        if (__ix < 0x31800000) return 0.125f * (8 * __x + __cppbolt_erff_efx8 * __x);
        float __z = __x * __x;
        float __r = __cppbolt_erff_pp0 + __z * (__cppbolt_erff_pp1 + __z * (__cppbolt_erff_pp2 + __z * (__cppbolt_erff_pp3 + __z * __cppbolt_erff_pp4)));
        float __s = 1 + __z * (__cppbolt_erff_qq1 + __z * (__cppbolt_erff_qq2 + __z * (__cppbolt_erff_qq3 + __z * (__cppbolt_erff_qq4 + __z * __cppbolt_erff_qq5))));
        float __y = __r / __s;
        return __x + __x * __y;
    }
    float __y;
    if (__ix < 0x40c00000) __y = 1 - __cppbolt_erfc2f(__ix, __x);
    else __y = 1 - 7.52316384526264005099e-37f;
    return __sign ? -__y : __y;
#else
    return __builtin_erff(__x);
#endif
}

inline long double erfl(long double __x) {
#ifdef __CPP_WASM__
    return (long double)erf((double)__x);
#else
    return __builtin_erfl(__x);
#endif
}

inline double erfc(double __x) {
#ifdef __CPP_WASM__
    unsigned int __ix = (unsigned int)(__cppbolt_u64_bits(__x) >> 32);
    int __sign = (int)(__ix >> 31);
    __ix &= 0x7fffffff;
    if (__ix >= 0x7ff00000) return 2 * __sign + 1 / __x;
    if (__ix < 0x3feb0000) {
        if (__ix < 0x3c700000) return 1.0 - __x;
        double __z = __x * __x;
        double __r = __cppbolt_erf_pp0 + __z * (__cppbolt_erf_pp1 + __z * (__cppbolt_erf_pp2 + __z * (__cppbolt_erf_pp3 + __z * __cppbolt_erf_pp4)));
        double __s = 1.0 + __z * (__cppbolt_erf_qq1 + __z * (__cppbolt_erf_qq2 + __z * (__cppbolt_erf_qq3 + __z * (__cppbolt_erf_qq4 + __z * __cppbolt_erf_qq5))));
        double __y = __r / __s;
        if (__sign || __ix < 0x3fd00000) return 1.0 - (__x + __x * __y);
        return 0.5 - (__x - 0.5 + __x * __y);
    }
    double __y;
    if (__ix < 0x403c0000) __y = __sign ? 2 - __cppbolt_erfc2(__ix, __x) : __cppbolt_erfc2(__ix, __x);
    else __y = __sign ? 2 - DBL_MIN : DBL_MIN * DBL_MIN;
    if (__y == 0.0) errno = ERANGE;
    return __y;
#else
    return __builtin_erfc(__x);
#endif
}

inline float erfcf(float __x) {
#ifdef __CPP_WASM__
    unsigned int __ix = __cppbolt_u32_bits(__x);
    int __sign = (int)(__ix >> 31);
    __ix &= 0x7fffffff;
    if (__ix >= 0x7f800000) return 2 * __sign + 1 / __x;
    if (__ix < 0x3f580000) {
        if (__ix < 0x23800000) return 1.0f - __x;
        float __z = __x * __x;
        float __r = __cppbolt_erff_pp0 + __z * (__cppbolt_erff_pp1 + __z * (__cppbolt_erff_pp2 + __z * (__cppbolt_erff_pp3 + __z * __cppbolt_erff_pp4)));
        float __s = 1.0f + __z * (__cppbolt_erff_qq1 + __z * (__cppbolt_erff_qq2 + __z * (__cppbolt_erff_qq3 + __z * (__cppbolt_erff_qq4 + __z * __cppbolt_erff_qq5))));
        float __y = __r / __s;
        if (__sign || __ix < 0x3e800000) return 1.0f - (__x + __x * __y);
        return 0.5f - (__x - 0.5f + __x * __y);
    }
    if (__ix < 0x41e00000) return __sign ? 2 - __cppbolt_erfc2f(__ix, __x) : __cppbolt_erfc2f(__ix, __x);
    float __y = __sign ? 2 - 7.52316384526264005099e-37f : 7.52316384526264005099e-37f * 7.52316384526264005099e-37f;
    if (__y == 0.0f) errno = ERANGE;
    return __y;
#else
    return __builtin_erfcf(__x);
#endif
}

inline long double erfcl(long double __x) {
#ifdef __CPP_WASM__
    return (long double)erfc((double)__x);
#else
    return __builtin_erfcl(__x);
#endif
}

#ifdef __CPP_WASM__
// musl src/math/tgamma.c (Public Domain).
static const double __cppbolt_gamma_pi = 3.141592653589793238462643383279502884;

inline double __cppbolt_gamma_sinpi(double __x) {
    int __n;
    __x = __x * 0.5;
    __x = 2 * (__x - floor(__x));
    __n = (int)(4 * __x);
    __n = (__n + 1) / 2;
    __x -= __n * 0.5;
    __x *= __cppbolt_gamma_pi;
    switch (__n) {
    default:
    case 0: return sin(__x);
    case 1: return cos(__x);
    case 2: return sin(-__x);
    case 3: return -cos(__x);
    }
}

static const int __cppbolt_gamma_N = 12;
static const double __cppbolt_gamma_gmhalf = 5.524680040776729583740234375;
static const double __cppbolt_gamma_Snum[] = {
    23531376880.410759688572007674451636754734846804940,
    42919803642.649098768957899047001988850926355848959,
    35711959237.355668049440185451547166705960488635843,
    17921034426.037209699919755754458931112671403265390,
    6039542586.3520280050642916443072979210699388420708,
    1439720407.3117216736632230727949123939715485786772,
    248874557.86205415651146038641322942321632125127801,
    31426415.585400194380614231628318205362874684987640,
    2876370.6289353724412254090516208496135991145378768,
    186056.26539522349504029498971604569928220784236328,
    8071.6720023658162106380029022722506138218516325024,
    210.82427775157934587250973392071336271166969580291,
    2.5066282746310002701649081771338373386264310793408,
};
static const double __cppbolt_gamma_Sden[] = {
    0, 39916800, 120543840, 150917976, 105258076, 45995730, 13339535,
    2637558, 357423, 32670, 1925, 66, 1,
};
static const double __cppbolt_gamma_fact[] = {
    1, 1, 2, 6, 24, 120, 720, 5040.0, 40320.0, 362880.0, 3628800.0, 39916800.0,
    479001600.0, 6227020800.0, 87178291200.0, 1307674368000.0, 20922789888000.0,
    355687428096000.0, 6402373705728000.0, 121645100408832000.0,
    2432902008176640000.0, 51090942171709440000.0, 1124000727777607680000.0,
};

inline double __cppbolt_gamma_S(double __x) {
    double __num = 0, __den = 0;
    int __i;
    if (__x < 8) {
        for (__i = __cppbolt_gamma_N; __i >= 0; __i--) {
            __num = __num * __x + __cppbolt_gamma_Snum[__i];
            __den = __den * __x + __cppbolt_gamma_Sden[__i];
        }
    } else {
        for (__i = 0; __i <= __cppbolt_gamma_N; __i++) {
            __num = __num / __x + __cppbolt_gamma_Snum[__i];
            __den = __den / __x + __cppbolt_gamma_Sden[__i];
        }
    }
    return __num / __den;
}

inline double __cppbolt_tgamma_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    double __absx, __y, __dy, __z, __r;
    unsigned int __ix = (unsigned int)(__u >> 32) & 0x7fffffff;
    int __sign = (int)(__u >> 63);

    if (__ix >= 0x7ff00000) return __x + __builtin_huge_val();
    if (__ix < (0x3ff - 54) << 20) return 1 / __x;
    if (__x == floor(__x)) {
        if (__sign) return 0 / 0.0;
        if (__x <= sizeof(__cppbolt_gamma_fact) / sizeof(*__cppbolt_gamma_fact))
            return __cppbolt_gamma_fact[(int)__x - 1];
    }
    if (__ix >= 0x40670000) {
        if (__sign) {
            if (floor(__x) * 0.5 == floor(__x * 0.5)) return 0;
            return -0.0;
        }
        __x *= 8.98846567431157953865e307;
        return __x;
    }
    __absx = __sign ? -__x : __x;
    __y = __absx + __cppbolt_gamma_gmhalf;
    if (__absx > __cppbolt_gamma_gmhalf) {
        __dy = __y - __absx;
        __dy -= __cppbolt_gamma_gmhalf;
    } else {
        __dy = __y - __cppbolt_gamma_gmhalf;
        __dy -= __absx;
    }
    __z = __absx - 0.5;
    __r = __cppbolt_gamma_S(__absx) * exp(-__y);
    if (__x < 0) {
        __r = -__cppbolt_gamma_pi / (__cppbolt_gamma_sinpi(__absx) * __absx * __r);
        __dy = -__dy;
        __z = -__z;
    }
    __r += __dy * (__cppbolt_gamma_gmhalf + 0.5) * __r / __y;
    __z = pow(__y, 0.5 * __z);
    __y = __r * __z * __z;
    return __y;
}

// musl src/math/lgamma_r.c (fdlibm origin).
static const double __cppbolt_lg_pi = 3.14159265358979311600e+00;
static const double __cppbolt_lg_a0 = 7.72156649015328655494e-02;
static const double __cppbolt_lg_a1 = 3.22467033424113591611e-01;
static const double __cppbolt_lg_a2 = 6.73523010531292681824e-02;
static const double __cppbolt_lg_a3 = 2.05808084325167332806e-02;
static const double __cppbolt_lg_a4 = 7.38555086081402883957e-03;
static const double __cppbolt_lg_a5 = 2.89051383673415629091e-03;
static const double __cppbolt_lg_a6 = 1.19270763183362067845e-03;
static const double __cppbolt_lg_a7 = 5.10069792153511336608e-04;
static const double __cppbolt_lg_a8 = 2.20862790713908385557e-04;
static const double __cppbolt_lg_a9 = 1.08011567247583939954e-04;
static const double __cppbolt_lg_a10 = 2.52144565451257326939e-05;
static const double __cppbolt_lg_a11 = 4.48640949618915160150e-05;
static const double __cppbolt_lg_tc = 1.46163214496836224576e+00;
static const double __cppbolt_lg_tf = -1.21486290535849611461e-01;
static const double __cppbolt_lg_tt = -3.63867699703950536541e-18;
static const double __cppbolt_lg_t0 = 4.83836122723810047042e-01;
static const double __cppbolt_lg_t1 = -1.47587722994593911752e-01;
static const double __cppbolt_lg_t2 = 6.46249402391333854778e-02;
static const double __cppbolt_lg_t3 = -3.27885410759859649565e-02;
static const double __cppbolt_lg_t4 = 1.79706750811820387126e-02;
static const double __cppbolt_lg_t5 = -1.03142241298341437450e-02;
static const double __cppbolt_lg_t6 = 6.10053870246291332635e-03;
static const double __cppbolt_lg_t7 = -3.68452016781138256760e-03;
static const double __cppbolt_lg_t8 = 2.25964780900612472250e-03;
static const double __cppbolt_lg_t9 = -1.40346469989232843813e-03;
static const double __cppbolt_lg_t10 = 8.81081882437654011382e-04;
static const double __cppbolt_lg_t11 = -5.38595305356740546715e-04;
static const double __cppbolt_lg_t12 = 3.15632070903625950361e-04;
static const double __cppbolt_lg_t13 = -3.12754168375120860518e-04;
static const double __cppbolt_lg_t14 = 3.35529192635519073543e-04;
static const double __cppbolt_lg_u0 = -7.72156649015328655494e-02;
static const double __cppbolt_lg_u1 = 6.32827064025093366517e-01;
static const double __cppbolt_lg_u2 = 1.45492250137234768737e+00;
static const double __cppbolt_lg_u3 = 9.77717527963372745603e-01;
static const double __cppbolt_lg_u4 = 2.28963728064692451092e-01;
static const double __cppbolt_lg_u5 = 1.33810918536787660377e-02;
static const double __cppbolt_lg_v1 = 2.45597793713041134822e+00;
static const double __cppbolt_lg_v2 = 2.12848976379893395361e+00;
static const double __cppbolt_lg_v3 = 7.69285150456672783825e-01;
static const double __cppbolt_lg_v4 = 1.04222645593369134254e-01;
static const double __cppbolt_lg_v5 = 3.21709242282423911810e-03;
static const double __cppbolt_lg_s0 = -7.72156649015328655494e-02;
static const double __cppbolt_lg_s1 = 2.14982415960608852501e-01;
static const double __cppbolt_lg_s2 = 3.25778796408930981787e-01;
static const double __cppbolt_lg_s3 = 1.46350472652464452805e-01;
static const double __cppbolt_lg_s4 = 2.66422703033638609560e-02;
static const double __cppbolt_lg_s5 = 1.84028451407337715652e-03;
static const double __cppbolt_lg_s6 = 3.19475326584100867617e-05;
static const double __cppbolt_lg_r1 = 1.39200533467621045958e+00;
static const double __cppbolt_lg_r2 = 7.21935547567138069525e-01;
static const double __cppbolt_lg_r3 = 1.71933865632803078993e-01;
static const double __cppbolt_lg_r4 = 1.86459191715652901344e-02;
static const double __cppbolt_lg_r5 = 7.77942496381893596434e-04;
static const double __cppbolt_lg_r6 = 7.32668430744625636189e-06;
static const double __cppbolt_lg_w0 = 4.18938533204672725052e-01;
static const double __cppbolt_lg_w1 = 8.33333333333329678849e-02;
static const double __cppbolt_lg_w2 = -2.77777777728775536470e-03;
static const double __cppbolt_lg_w3 = 7.93650558643019558500e-04;
static const double __cppbolt_lg_w4 = -5.95187557450339963135e-04;
static const double __cppbolt_lg_w5 = 8.36339918996282139126e-04;
static const double __cppbolt_lg_w6 = -1.63092934096575273989e-03;

inline double __cppbolt_lgamma_sinpi(double __x) {
    int __n;
    __x = 2.0 * (__x * 0.5 - floor(__x * 0.5));
    __n = (int)(__x * 4.0);
    __n = (__n + 1) / 2;
    __x -= __n * 0.5f;
    __x *= __cppbolt_lg_pi;
    switch (__n) {
    default:
    case 0: return sin(__x);
    case 1: return cos(__x);
    case 2: return sin(-__x);
    case 3: return -cos(__x);
    }
}

inline double __cppbolt_lgamma_r_impl(double __x, int* __signgamp) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    double __t, __y, __z, __nadj, __p, __p1, __p2, __p3, __q, __r, __w;
    unsigned int __ix;
    int __sign, __i;

    *__signgamp = 1;
    __sign = (int)(__u >> 63);
    __ix = (unsigned int)(__u >> 32) & 0x7fffffff;
    if (__ix >= 0x7ff00000) return __x * __x;
    if (__ix < (0x3ff - 70) << 20) {
        if (__sign) {
            __x = -__x;
            *__signgamp = -1;
        }
        return -log(__x);
    }
    if (__sign) {
        __x = -__x;
        __t = __cppbolt_lgamma_sinpi(__x);
        if (__t == 0.0) return 1.0 / (__x - __x);
        if (__t > 0.0) *__signgamp = -1;
        else __t = -__t;
        __nadj = log(__cppbolt_lg_pi / (__t * __x));
    }
    if ((__ix == 0x3ff00000 || __ix == 0x40000000) && (unsigned int)__u == 0) {
        __r = 0;
    } else if (__ix < 0x40000000) {
        if (__ix <= 0x3feccccc) {
            __r = -log(__x);
            if (__ix >= 0x3FE76944) {
                __y = 1.0 - __x;
                __i = 0;
            } else if (__ix >= 0x3FCDA661) {
                __y = __x - (__cppbolt_lg_tc - 1.0);
                __i = 1;
            } else {
                __y = __x;
                __i = 2;
            }
        } else {
            __r = 0.0;
            if (__ix >= 0x3FFBB4C3) {
                __y = 2.0 - __x;
                __i = 0;
            } else if (__ix >= 0x3FF3B4C4) {
                __y = __x - __cppbolt_lg_tc;
                __i = 1;
            } else {
                __y = __x - 1.0;
                __i = 2;
            }
        }
        switch (__i) {
        case 0:
            __z = __y * __y;
            __p1 = __cppbolt_lg_a0 + __z * (__cppbolt_lg_a2 + __z * (__cppbolt_lg_a4 + __z * (__cppbolt_lg_a6 + __z * (__cppbolt_lg_a8 + __z * __cppbolt_lg_a10))));
            __p2 = __z * (__cppbolt_lg_a1 + __z * (__cppbolt_lg_a3 + __z * (__cppbolt_lg_a5 + __z * (__cppbolt_lg_a7 + __z * (__cppbolt_lg_a9 + __z * __cppbolt_lg_a11)))));
            __p = __y * __p1 + __p2;
            __r += (__p - 0.5 * __y);
            break;
        case 1:
            __z = __y * __y;
            __w = __z * __y;
            __p1 = __cppbolt_lg_t0 + __w * (__cppbolt_lg_t3 + __w * (__cppbolt_lg_t6 + __w * (__cppbolt_lg_t9 + __w * __cppbolt_lg_t12)));
            __p2 = __cppbolt_lg_t1 + __w * (__cppbolt_lg_t4 + __w * (__cppbolt_lg_t7 + __w * (__cppbolt_lg_t10 + __w * __cppbolt_lg_t13)));
            __p3 = __cppbolt_lg_t2 + __w * (__cppbolt_lg_t5 + __w * (__cppbolt_lg_t8 + __w * (__cppbolt_lg_t11 + __w * __cppbolt_lg_t14)));
            __p = __z * __p1 - (__cppbolt_lg_tt - __w * (__p2 + __y * __p3));
            __r += __cppbolt_lg_tf + __p;
            break;
        case 2:
            __p1 = __y * (__cppbolt_lg_u0 + __y * (__cppbolt_lg_u1 + __y * (__cppbolt_lg_u2 + __y * (__cppbolt_lg_u3 + __y * (__cppbolt_lg_u4 + __y * __cppbolt_lg_u5)))));
            __p2 = 1.0 + __y * (__cppbolt_lg_v1 + __y * (__cppbolt_lg_v2 + __y * (__cppbolt_lg_v3 + __y * (__cppbolt_lg_v4 + __y * __cppbolt_lg_v5))));
            __r += -0.5 * __y + __p1 / __p2;
        }
    } else if (__ix < 0x40200000) {
        __i = (int)__x;
        __y = __x - (double)__i;
        __p = __y * (__cppbolt_lg_s0 + __y * (__cppbolt_lg_s1 + __y * (__cppbolt_lg_s2 + __y * (__cppbolt_lg_s3 + __y * (__cppbolt_lg_s4 + __y * (__cppbolt_lg_s5 + __y * __cppbolt_lg_s6))))));
        __q = 1.0 + __y * (__cppbolt_lg_r1 + __y * (__cppbolt_lg_r2 + __y * (__cppbolt_lg_r3 + __y * (__cppbolt_lg_r4 + __y * (__cppbolt_lg_r5 + __y * __cppbolt_lg_r6)))));
        __r = 0.5 * __y + __p / __q;
        __z = 1.0;
        switch (__i) {
        case 7: __z *= __y + 6.0;
        case 6: __z *= __y + 5.0;
        case 5: __z *= __y + 4.0;
        case 4: __z *= __y + 3.0;
        case 3: __z *= __y + 2.0;
            __r += log(__z);
            break;
        }
    } else if (__ix < 0x43900000) {
        __t = log(__x);
        __z = 1.0 / __x;
        __y = __z * __z;
        __w = __cppbolt_lg_w0 + __z * (__cppbolt_lg_w1 + __y * (__cppbolt_lg_w2 + __y * (__cppbolt_lg_w3 + __y * (__cppbolt_lg_w4 + __y * (__cppbolt_lg_w5 + __y * __cppbolt_lg_w6)))));
        __r = (__x - 0.5) * (__t - 1.0) + __w;
    } else {
        __r = __x * (log(__x) - 1.0);
    }
    if (__sign) __r = __nadj - __r;
    return __r;
}
#endif

inline double tgamma(double __x) {
#ifdef __CPP_WASM__
    double __r = __cppbolt_tgamma_impl(__x);
    if (isfinite(__x)) {
        if (isinf(__r)) errno = ERANGE;
        else if (__r == 0.0) errno = ERANGE;
        else if (isnan(__r)) errno = EDOM;
    }
    return __r;
#else
    return __builtin_tgamma(__x);
#endif
}

inline float tgammaf(float __x) {
#ifdef __CPP_WASM__
    double __d = __cppbolt_tgamma_impl((double)__x);
    if (isfinite(__x)) {
        if (isinf(__d)) errno = ERANGE;
        else if (__d == 0.0) errno = ERANGE;
        else if (isnan(__d)) errno = EDOM;
    }
    return __cppbolt_float_range(__d, (float)__d);
#else
    return __builtin_tgammaf(__x);
#endif
}

inline long double tgammal(long double __x) {
#ifdef __CPP_WASM__
    return (long double)tgamma((double)__x);
#else
    return __builtin_tgammal(__x);
#endif
}

inline double lgamma(double __x) {
#ifdef __CPP_WASM__
    int __sign = 1;
    double __r = __cppbolt_lgamma_r_impl(__x, &__sign);
    if (isfinite(__x)) {
        if (isinf(__r)) errno = ERANGE;
    }
    return __r;
#else
    return __builtin_lgamma(__x);
#endif
}

inline float lgammaf(float __x) {
#ifdef __CPP_WASM__
    int __sign = 1;
    double __r = __cppbolt_lgamma_r_impl((double)__x, &__sign);
    if (isfinite(__x) && isinf(__r)) errno = ERANGE;
    return __cppbolt_float_range(__r, (float)__r);
#else
    return __builtin_lgammaf(__x);
#endif
}

inline long double lgammal(long double __x) {
#ifdef __CPP_WASM__
    return (long double)lgamma((double)__x);
#else
    return __builtin_lgammal(__x);
#endif
}

// C++ [c.math] additions.
inline float fma(float __x, float __y, float __z) { return fmaf(__x, __y, __z); }
inline long double fma(long double __x, long double __y, long double __z) {
    return fmal(__x, __y, __z);
}
inline float remquo(float __x, float __y, int* __quo) { return remquof(__x, __y, __quo); }
inline long double remquo(long double __x, long double __y, int* __quo) {
    return remquol(__x, __y, __quo);
}
inline float remainder(float __x, float __y) { return remainderf(__x, __y); }
inline long double remainder(long double __x, long double __y) {
    return remainderl(__x, __y);
}
inline float erf(float __x) { return erff(__x); }
inline long double erf(long double __x) { return erfl(__x); }
inline float erfc(float __x) { return erfcf(__x); }
inline long double erfc(long double __x) { return erfcl(__x); }
inline float tgamma(float __x) { return tgammaf(__x); }
inline long double tgamma(long double __x) { return tgammal(__x); }
inline float lgamma(float __x) { return lgammaf(__x); }
inline long double lgamma(long double __x) { return lgammal(__x); }

template<typename _Tp, typename _Up, typename _Vp>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value
                                  && std::is_arithmetic<_Vp>::value,
                              __promote3_t<_Tp, _Up, _Vp> >::type
fma(_Tp __x, _Up __y, _Vp __z) {
    return fma((__promote3_t<_Tp, _Up, _Vp>)__x,
               (__promote3_t<_Tp, _Up, _Vp>)__y,
               (__promote3_t<_Tp, _Up, _Vp>)__z);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
remainder(_Tp __x, _Up __y) {
    return remainder((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
remquo(_Tp __x, _Up __y, int* __quo) {
    return remquo((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y, __quo);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type erf(_Tp __x) {
    return erf((double)__x);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type erfc(_Tp __x) {
    return erfc((double)__x);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type tgamma(_Tp __x) {
    return tgamma((double)__x);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type lgamma(_Tp __x) {
    return lgamma((double)__x);
}

#endif
