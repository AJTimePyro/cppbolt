#ifndef _DETAIL_MATH_TRANSCENDENTAL_H_
#define _DETAIL_MATH_TRANSCENDENTAL_H_

// Transcendental, hyperbolic and root families. The WebAssembly
// implementations are ports of musl 1.2.5 (MIT license) or fdlibm (Sun
// Microsystems permissive notice); the original notices are kept with each
// function.

#ifdef __CPP_WASM__
// musl src/math/expm1.c (fdlibm origin).
static const double __cppbolt_expm1_o_threshold = 7.09782712893383973096e+02;
static const double __cppbolt_expm1_ln2_hi = 6.93147180369123816490e-01;
static const double __cppbolt_expm1_ln2_lo = 1.90821492927058770002e-10;
static const double __cppbolt_expm1_invln2 = 1.44269504088896338700e+00;
static const double __cppbolt_expm1_Q1 = -3.33333333333331316428e-02;
static const double __cppbolt_expm1_Q2 = 1.58730158725481460165e-03;
static const double __cppbolt_expm1_Q3 = -7.93650757867487942473e-05;
static const double __cppbolt_expm1_Q4 = 4.00821782732936239552e-06;
static const double __cppbolt_expm1_Q5 = -2.01099218183624371326e-07;

inline double __cppbolt_expm1_impl(double __x) {
    double __y, __hi, __lo, __c, __t, __e, __hxs, __hfx, __r1, __twopk;
    unsigned long long __u = __cppbolt_u64_bits(__x);
    unsigned int __hx = (unsigned int)(__u >> 32) & 0x7fffffff;
    int __k, __sign = (int)(__u >> 63);

    if (__hx >= 0x4043687A) {
        if (isnan(__x)) return __x;
        if (__sign) return -1;
        if (__x > __cppbolt_expm1_o_threshold) {
            __x *= 8.98846567431157953865e307;
            return __x;
        }
    }
    if (__hx > 0x3fd62e42) {
        if (__hx < 0x3FF0A2B2) {
            if (!__sign) {
                __hi = __x - __cppbolt_expm1_ln2_hi;
                __lo = __cppbolt_expm1_ln2_lo;
                __k = 1;
            } else {
                __hi = __x + __cppbolt_expm1_ln2_hi;
                __lo = -__cppbolt_expm1_ln2_lo;
                __k = -1;
            }
        } else {
            __k = (int)(__cppbolt_expm1_invln2 * __x + (__sign ? -0.5 : 0.5));
            __t = __k;
            __hi = __x - __t * __cppbolt_expm1_ln2_hi;
            __lo = __t * __cppbolt_expm1_ln2_lo;
        }
        __x = __hi - __lo;
        __c = (__hi - __x) - __lo;
    } else if (__hx < 0x3c900000) {
        return __x;
    } else {
        __k = 0;
    }
    __hfx = 0.5 * __x;
    __hxs = __x * __hfx;
    __r1 = 1.0 + __hxs * (__cppbolt_expm1_Q1 + __hxs * (__cppbolt_expm1_Q2 + __hxs * (__cppbolt_expm1_Q3 + __hxs * (__cppbolt_expm1_Q4 + __hxs * __cppbolt_expm1_Q5))));
    __t = 3.0 - __r1 * __hfx;
    __e = __hxs * ((__r1 - __t) / (6.0 - __x * __t));
    if (__k == 0) return __x - (__x * __e - __hxs);
    __e = __x * (__e - __c) - __c;
    __e -= __hxs;
    if (__k == -1) return 0.5 * (__x - __e) - 0.5;
    if (__k == 1) {
        if (__x < -0.25) return -2.0 * (__e - (__x + 0.5));
        return 1.0 + 2.0 * (__x - __e);
    }
    __u = (unsigned long long)(0x3ff + __k) << 52;
    __twopk = __cppbolt_u64_from(__u);
    if (__k < 0 || __k > 56) {
        __y = __x - __e + 1.0;
        if (__k == 1024) __y = __y * 2.0 * 8.98846567431157953865e307;
        else __y = __y * __twopk;
        return __y - 1.0;
    }
    __u = (unsigned long long)(0x3ff - __k) << 52;
    if (__k < 20) __y = (__x - __e + (1 - __cppbolt_u64_from(__u))) * __twopk;
    else __y = (__x - (__e + __cppbolt_u64_from(__u)) + 1) * __twopk;
    return __y;
}

// musl src/math/log1p.c (fdlibm origin).
static const double __cppbolt_log1p_ln2_hi = 6.93147180369123816490e-01;
static const double __cppbolt_log1p_ln2_lo = 1.90821492927058770002e-10;
static const double __cppbolt_log1p_Lg1 = 6.666666666666735130e-01;
static const double __cppbolt_log1p_Lg2 = 3.999999999940941908e-01;
static const double __cppbolt_log1p_Lg3 = 2.857142874366239149e-01;
static const double __cppbolt_log1p_Lg4 = 2.222219843214978396e-01;
static const double __cppbolt_log1p_Lg5 = 1.818357216161805012e-01;
static const double __cppbolt_log1p_Lg6 = 1.531383769920937332e-01;
static const double __cppbolt_log1p_Lg7 = 1.479819860511658591e-01;

inline double __cppbolt_log1p_impl(double __x) {
    double __hfsq, __f, __c = 0, __s, __z, __R, __w, __t1, __t2, __dk;
    unsigned long long __u = __cppbolt_u64_bits(__x);
    unsigned int __hx = (unsigned int)(__u >> 32);
    unsigned int __hu;
    int __k = 1;

    if (__hx < 0x3fda827a || (__hx >> 31)) {
        if (__hx >= 0xbff00000) {
            if (__x == -1) return __x / 0.0;
            return (__x - __x) / 0.0;
        }
        if (__hx << 1 < 0x3ca00000 << 1) return __x;
        if (__hx <= 0xbfd2bec4) {
            __k = 0;
            __c = 0;
            __f = __x;
        }
    } else if (__hx >= 0x7ff00000) {
        return __x;
    }
    if (__k) {
        __u = __cppbolt_u64_bits(1 + __x);
        __hu = (unsigned int)(__u >> 32);
        __hu += 0x3ff00000 - 0x3fe6a09e;
        __k = (int)(__hu >> 20) - 0x3ff;
        if (__k < 54) {
            __c = __k >= 2 ? 1 - (__cppbolt_u64_from(__u) - __x) : __x - (__cppbolt_u64_from(__u) - 1);
            __c /= __cppbolt_u64_from(__u);
        } else {
            __c = 0;
        }
        __hu = (__hu & 0x000fffff) + 0x3fe6a09e;
        __u = (unsigned long long)__hu << 32 | (__u & 0xffffffffULL);
        __f = __cppbolt_u64_from(__u) - 1;
    }
    __hfsq = 0.5 * __f * __f;
    __s = __f / (2.0 + __f);
    __z = __s * __s;
    __w = __z * __z;
    __t1 = __w * (__cppbolt_log1p_Lg2 + __w * (__cppbolt_log1p_Lg4 + __w * __cppbolt_log1p_Lg6));
    __t2 = __z * (__cppbolt_log1p_Lg1 + __w * (__cppbolt_log1p_Lg3 + __w * (__cppbolt_log1p_Lg5 + __w * __cppbolt_log1p_Lg7)));
    __R = __t2 + __t1;
    __dk = __k;
    return __s * (__hfsq + __R) + (__dk * __cppbolt_log1p_ln2_lo + __c) - __hfsq + __f +
           __dk * __cppbolt_log1p_ln2_hi;
}

// musl src/math/log10.c (fdlibm origin).
static const double __cppbolt_log10_ivln10hi = 4.34294481878168880939e-01;
static const double __cppbolt_log10_ivln10lo = 2.50829467116452752298e-11;
static const double __cppbolt_log10_log10_2hi = 3.01029995663611771306e-01;
static const double __cppbolt_log10_log10_2lo = 3.69423907715893078616e-13;
static const double __cppbolt_log10_Lg1 = 6.666666666666735130e-01;
static const double __cppbolt_log10_Lg2 = 3.999999999940941908e-01;
static const double __cppbolt_log10_Lg3 = 2.857142874366239149e-01;
static const double __cppbolt_log10_Lg4 = 2.222219843214978396e-01;
static const double __cppbolt_log10_Lg5 = 1.818357216161805012e-01;
static const double __cppbolt_log10_Lg6 = 1.531383769920937332e-01;
static const double __cppbolt_log10_Lg7 = 1.479819860511658591e-01;

inline double __cppbolt_log10_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    double __hfsq, __f, __s, __z, __R, __w, __t1, __t2, __dk, __y, __hi, __lo, __val_hi, __val_lo;
    unsigned int __hx = (unsigned int)(__u >> 32);
    int __k = 0;

    if (__hx < 0x00100000 || (__hx >> 31)) {
        if (__u << 1 == 0) return -1 / (__x * __x);
        if (__hx >> 31) return (__x - __x) / 0.0;
        __k -= 54;
        __x *= 18014398509481984.0;
        __u = __cppbolt_u64_bits(__x);
        __hx = (unsigned int)(__u >> 32);
    } else if (__hx >= 0x7ff00000) {
        return __x;
    } else if (__hx == 0x3ff00000 && (unsigned int)__u == 0) {
        return 0;
    }
    __hx += 0x3ff00000 - 0x3fe6a09e;
    __k += (int)(__hx >> 20) - 0x3ff;
    __hx = (__hx & 0x000fffff) + 0x3fe6a09e;
    __u = (unsigned long long)__hx << 32 | (__u & 0xffffffffULL);
    __x = __cppbolt_u64_from(__u);
    __f = __x - 1.0;
    __hfsq = 0.5 * __f * __f;
    __s = __f / (2.0 + __f);
    __z = __s * __s;
    __w = __z * __z;
    __t1 = __w * (__cppbolt_log10_Lg2 + __w * (__cppbolt_log10_Lg4 + __w * __cppbolt_log10_Lg6));
    __t2 = __z * (__cppbolt_log10_Lg1 + __w * (__cppbolt_log10_Lg3 + __w * (__cppbolt_log10_Lg5 + __w * __cppbolt_log10_Lg7)));
    __R = __t2 + __t1;
    __hi = __f - __hfsq;
    __u = __cppbolt_u64_bits(__hi);
    __u &= ~(unsigned long long)0xffffffff;
    __hi = __cppbolt_u64_from(__u);
    __lo = __f - __hi - __hfsq + __s * (__hfsq + __R);
    __val_hi = __hi * __cppbolt_log10_ivln10hi;
    __dk = __k;
    __y = __dk * __cppbolt_log10_log10_2hi;
    __val_lo = __dk * __cppbolt_log10_log10_2lo + (__lo + __hi) * __cppbolt_log10_ivln10lo +
               __lo * __cppbolt_log10_ivln10hi;
    __w = __y + __val_hi;
    __val_lo += (__y - __w) + __val_hi;
    __val_hi = __w;
    return __val_lo + __val_hi;
}

// musl src/math/cbrt.c (fdlibm origin).
static const unsigned int __cppbolt_cbrt_B1 = 715094163;
static const unsigned int __cppbolt_cbrt_B2 = 696219795;
static const double __cppbolt_cbrt_P0 = 1.87595182427177009643;
static const double __cppbolt_cbrt_P1 = -1.88497979543377169875;
static const double __cppbolt_cbrt_P2 = 1.621429720105354466140;
static const double __cppbolt_cbrt_P3 = -0.758397934778766047437;
static const double __cppbolt_cbrt_P4 = 0.145996192886612446982;

inline double __cppbolt_cbrt_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    double __r, __s, __t, __w;
    unsigned int __hx = (unsigned int)(__u >> 32) & 0x7fffffff;
    if (__hx >= 0x7ff00000) return __x + __x;
    if (__hx < 0x00100000) {
        __u = __cppbolt_u64_bits(__x * 18014398509481984.0);
        __hx = (unsigned int)(__u >> 32) & 0x7fffffff;
        if (__hx == 0) return __x;
        __hx = __hx / 3 + __cppbolt_cbrt_B2;
    } else {
        __hx = __hx / 3 + __cppbolt_cbrt_B1;
    }
    __u &= 1ULL << 63;
    __u |= (unsigned long long)__hx << 32;
    __t = __cppbolt_u64_from(__u);
    __r = (__t * __t) * (__t / __x);
    __t = __t * ((__cppbolt_cbrt_P0 + __r * (__cppbolt_cbrt_P1 + __r * __cppbolt_cbrt_P2)) + ((__r * __r) * __r) * (__cppbolt_cbrt_P3 + __r * __cppbolt_cbrt_P4));
    __u = __cppbolt_u64_bits(__t);
    __u = (__u + 0x80000000ULL) & ~0x3fffffffULL;
    __t = __cppbolt_u64_from(__u);
    __s = __t * __t;
    __r = __x / __s;
    __w = __t + __t;
    __r = (__r - __t) / (__w + __r);
    __t = __t + __t * __r;
    return __t;
}

// musl src/math/atan.c (fdlibm origin).
static const double __cppbolt_atan_hi[] = {
    4.63647609000806093515e-01, 7.85398163397448278999e-01,
    9.82793723247329054082e-01, 1.57079632679489655800e+00,
};
static const double __cppbolt_atan_lo[] = {
    2.26987774529616870924e-17, 3.06161699786838301793e-17,
    1.39033110312309984516e-17, 6.12323399573676603587e-17,
};
static const double __cppbolt_atan_T[] = {
    3.33333333333329318027e-01, -1.99999999998764832476e-01,
    1.42857142725034663711e-01, -1.11111104054623557880e-01,
    9.09088713343650656196e-02, -7.69187620504482999495e-02,
    6.66107313738753120669e-02, -5.83357013379057348645e-02,
    4.97687799461593236017e-02, -3.65315727442169155270e-02,
    1.62858201153657823623e-02,
};

inline double __cppbolt_atan_impl(double __x) {
    double __w, __s1, __s2, __z;
    unsigned long long __b = __cppbolt_u64_bits(__x);
    unsigned int __ix = (unsigned int)(__b >> 32);
    unsigned int __sign = __ix >> 31;
    int __id;
    __ix &= 0x7fffffff;
    if (__ix >= 0x44100000) {
        if (isnan(__x)) return __x;
        __z = __cppbolt_atan_hi[3] + 7.52316384526264005099e-37f;
        return __sign ? -__z : __z;
    }
    if (__ix < 0x3fdc0000) {
        if (__ix < 0x3e400000) return __x;
        __id = -1;
    } else {
        __x = fabs(__x);
        if (__ix < 0x3ff30000) {
            if (__ix < 0x3fe60000) {
                __id = 0;
                __x = (2.0 * __x - 1.0) / (2.0 + __x);
            } else {
                __id = 1;
                __x = (__x - 1.0) / (__x + 1.0);
            }
        } else {
            if (__ix < 0x40038000) {
                __id = 2;
                __x = (__x - 1.5) / (1.0 + 1.5 * __x);
            } else {
                __id = 3;
                __x = -1.0 / __x;
            }
        }
    }
    __z = __x * __x;
    __w = __z * __z;
    __s1 = __z * (__cppbolt_atan_T[0] + __w * (__cppbolt_atan_T[2] + __w * (__cppbolt_atan_T[4] + __w * (__cppbolt_atan_T[6] + __w * (__cppbolt_atan_T[8] + __w * __cppbolt_atan_T[10])))));
    __s2 = __w * (__cppbolt_atan_T[1] + __w * (__cppbolt_atan_T[3] + __w * (__cppbolt_atan_T[5] + __w * (__cppbolt_atan_T[7] + __w * __cppbolt_atan_T[9]))));
    if (__id < 0) return __x - __x * (__s1 + __s2);
    __z = __cppbolt_atan_hi[__id] - (__x * (__s1 + __s2) - __cppbolt_atan_lo[__id] - __x);
    return __sign ? -__z : __z;
}

// musl src/math/atan2.c (fdlibm origin).
static const double __cppbolt_atan2_pi = 3.1415926535897931160E+00;
static const double __cppbolt_atan2_pi_lo = 1.2246467991473531772E-16;

inline double __cppbolt_atan2_impl(double __y, double __x) {
    double __z;
    unsigned int __m, __lx, __ly, __ix, __iy;
    if (isnan(__x) || isnan(__y)) return __x + __y;
    unsigned long long __bx = __cppbolt_u64_bits(__x);
    unsigned long long __by = __cppbolt_u64_bits(__y);
    __ix = (unsigned int)(__bx >> 32);
    __lx = (unsigned int)__bx;
    __iy = (unsigned int)(__by >> 32);
    __ly = (unsigned int)__by;
    if ((__ix - 0x3ff00000 | __lx) == 0) return atan(__y);
    __m = ((__iy >> 31) & 1) | ((__ix >> 30) & 2);
    __ix &= 0x7fffffff;
    __iy &= 0x7fffffff;
    if ((__iy | __ly) == 0) {
        switch (__m) {
        case 0:
        case 1: return __y;
        case 2: return __cppbolt_atan2_pi;
        case 3: return -__cppbolt_atan2_pi;
        }
    }
    if ((__ix | __lx) == 0) return __m & 1 ? -__cppbolt_atan2_pi / 2 : __cppbolt_atan2_pi / 2;
    if (__ix == 0x7ff00000) {
        if (__iy == 0x7ff00000) {
            switch (__m) {
            case 0: return __cppbolt_atan2_pi / 4;
            case 1: return -__cppbolt_atan2_pi / 4;
            case 2: return 3 * __cppbolt_atan2_pi / 4;
            case 3: return -3 * __cppbolt_atan2_pi / 4;
            }
        } else {
            switch (__m) {
            case 0: return 0.0;
            case 1: return -0.0;
            case 2: return __cppbolt_atan2_pi;
            case 3: return -__cppbolt_atan2_pi;
            }
        }
    }
    if (__ix + (64 << 20) < __iy || __iy == 0x7ff00000)
        return __m & 1 ? -__cppbolt_atan2_pi / 2 : __cppbolt_atan2_pi / 2;
    if ((__m & 2) && __iy + (64 << 20) < __ix) __z = 0;
    else __z = atan(fabs(__y / __x));
    switch (__m) {
    case 0: return __z;
    case 1: return -__z;
    case 2: return __cppbolt_atan2_pi - (__z - __cppbolt_atan2_pi_lo);
    default: return (__z - __cppbolt_atan2_pi_lo) - __cppbolt_atan2_pi;
    }
}

// musl src/math/asin.c (fdlibm origin).
static const double __cppbolt_asin_pio2_hi = 1.57079632679489655800e+00;
static const double __cppbolt_asin_pio2_lo = 6.12323399573676603587e-17;
static const double __cppbolt_asin_pS0 = 1.66666666666666657415e-01;
static const double __cppbolt_asin_pS1 = -3.25565818622400915405e-01;
static const double __cppbolt_asin_pS2 = 2.01212532134862925881e-01;
static const double __cppbolt_asin_pS3 = -4.00555345006794114027e-02;
static const double __cppbolt_asin_pS4 = 7.91534994289814532176e-04;
static const double __cppbolt_asin_pS5 = 3.47933107596021167570e-05;
static const double __cppbolt_asin_qS1 = -2.40339491173441421878e+00;
static const double __cppbolt_asin_qS2 = 2.02094576023350569471e+00;
static const double __cppbolt_asin_qS3 = -6.88283971605453293030e-01;
static const double __cppbolt_asin_qS4 = 7.70381505559019352791e-02;

inline double __cppbolt_asin_R(double __z) {
    double __p, __q;
    __p = __z * (__cppbolt_asin_pS0 + __z * (__cppbolt_asin_pS1 + __z * (__cppbolt_asin_pS2 + __z * (__cppbolt_asin_pS3 + __z * (__cppbolt_asin_pS4 + __z * __cppbolt_asin_pS5)))));
    __q = 1.0 + __z * (__cppbolt_asin_qS1 + __z * (__cppbolt_asin_qS2 + __z * (__cppbolt_asin_qS3 + __z * __cppbolt_asin_qS4)));
    return __p / __q;
}

inline double __cppbolt_asin_impl(double __x) {
    double __z, __r, __s;
    unsigned long long __b = __cppbolt_u64_bits(__x);
    unsigned int __hx = (unsigned int)(__b >> 32);
    unsigned int __ix = __hx & 0x7fffffff;
    if (__ix >= 0x3ff00000) {
        unsigned int __lx = (unsigned int)__b;
        if ((__ix - 0x3ff00000 | __lx) == 0)
            return __x * __cppbolt_asin_pio2_hi + 7.52316384526264005099e-37f;
        return 0 / (__x - __x);
    }
    if (__ix < 0x3fe00000) {
        if (__ix < 0x3e500000 && __ix >= 0x00100000) return __x;
        return __x + __x * __cppbolt_asin_R(__x * __x);
    }
    __z = (1 - fabs(__x)) * 0.5;
    __s = sqrt(__z);
    __r = __cppbolt_asin_R(__z);
    if (__ix >= 0x3fef3333) {
        __x = __cppbolt_asin_pio2_hi - (2 * (__s + __s * __r) - __cppbolt_asin_pio2_lo);
    } else {
        double __f, __c;
        __f = __s;
        __f = __cppbolt_u64_from(__cppbolt_u64_bits(__f) & (((1ULL << 32) - 1) << 32));
        __c = (__z - __f * __f) / (__s + __f);
        __x = 0.5 * __cppbolt_asin_pio2_hi -
              (2 * __s * __r - (__cppbolt_asin_pio2_lo - 2 * __c) -
               (0.5 * __cppbolt_asin_pio2_hi - 2 * __f));
    }
    if (__hx >> 31) return -__x;
    return __x;
}

// musl src/math/acos.c (fdlibm origin), sharing asin's coefficients.
inline double __cppbolt_acos_impl(double __x) {
    double __z, __w, __s, __c, __df;
    unsigned long long __b = __cppbolt_u64_bits(__x);
    unsigned int __hx = (unsigned int)(__b >> 32);
    unsigned int __ix = __hx & 0x7fffffff;
    if (__ix >= 0x3ff00000) {
        unsigned int __lx = (unsigned int)__b;
        if ((__ix - 0x3ff00000 | __lx) == 0) {
            if (__hx >> 31) return 2 * __cppbolt_asin_pio2_hi + 7.52316384526264005099e-37f;
            return 0;
        }
        return 0 / (__x - __x);
    }
    if (__ix < 0x3fe00000) {
        if (__ix <= 0x3c600000) return __cppbolt_asin_pio2_hi + 7.52316384526264005099e-37f;
        return __cppbolt_asin_pio2_hi - (__x - (__cppbolt_asin_pio2_lo - __x * __cppbolt_asin_R(__x * __x)));
    }
    if (__hx >> 31) {
        __z = (1.0 + __x) * 0.5;
        __s = sqrt(__z);
        __w = __cppbolt_asin_R(__z) * __s - __cppbolt_asin_pio2_lo;
        return 2 * (__cppbolt_asin_pio2_hi - (__s + __w));
    }
    __z = (1.0 - __x) * 0.5;
    __s = sqrt(__z);
    __df = __s;
    __df = __cppbolt_u64_from(__cppbolt_u64_bits(__df) & (((1ULL << 32) - 1) << 32));
    __c = (__z - __df * __df) / (__s + __df);
    __w = __cppbolt_asin_R(__z) * __s + __c;
    return 2 * (__df + __w);
}

// musl src/math/__expo2.c and sinh.c/cosh.c.
inline double __cppbolt_expo2(double __x, double __sign) {
    const int __k = 2043;
    const double __kln2 = 1416.0996898839683;
    double __scale = __cppbolt_u64_from((unsigned long long)(0x3ff + __k / 2) << 52);
    return exp(__x - __kln2) * (__sign * __scale) * __scale;
}

inline double __cppbolt_sinh_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    double __t, __h, __absx;
    unsigned int __w;
    __h = 0.5;
    if (__u >> 63) __h = -__h;
    __u &= 0x7fffffffffffffffULL;
    __absx = __cppbolt_u64_from(__u);
    __w = (unsigned int)(__u >> 32);
    if (__w < 0x40862e42) {
        __t = expm1(__absx);
        if (__w < 0x3ff00000) {
            if (__w < 0x3ff00000 - (26 << 20)) return __x;
            return __h * (2 * __t - __t * __t / (__t + 1));
        }
        return __h * (__t + __t / (__t + 1));
    }
    return __cppbolt_expo2(__absx, 2 * __h);
}

inline double __cppbolt_cosh_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    double __t;
    unsigned int __w;
    __u &= 0x7fffffffffffffffULL;
    __x = __cppbolt_u64_from(__u);
    __w = (unsigned int)(__u >> 32);
    if (__w < 0x3fe62e42) {
        if (__w < 0x3ff00000 - (26 << 20)) return 1;
        __t = expm1(__x);
        return 1 + __t * __t / (2 * (1 + __t));
    }
    if (__w < 0x40862e42) {
        __t = exp(__x);
        return 0.5 * (__t + 1 / __t);
    }
    return __cppbolt_expo2(__x, 1.0);
}

inline double __cppbolt_tanh_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    unsigned int __w;
    int __sign = (int)(__u >> 63);
    double __t;
    __u &= 0x7fffffffffffffffULL;
    __x = __cppbolt_u64_from(__u);
    __w = (unsigned int)(__u >> 32);
    if (__w > 0x3fe193ea) {
        if (__w > 0x40340000) {
            __t = 1 - 0 / __x;
        } else {
            __t = expm1(2 * __x);
            __t = 1 - 2 / (__t + 2);
        }
    } else if (__w > 0x3fd058ae) {
        __t = expm1(2 * __x);
        __t = __t / (__t + 2);
    } else if (__w >= 0x00100000) {
        __t = expm1(-2 * __x);
        __t = -__t / (__t + 2);
    } else {
        __t = __x;
    }
    return __sign ? -__t : __t;
}

inline double __cppbolt_asinh_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    unsigned int __e = (unsigned int)(__u >> 52) & 0x7ff;
    unsigned int __s = (unsigned int)(__u >> 63);
    __u &= 0x7fffffffffffffffULL;
    __x = __cppbolt_u64_from(__u);
    if (__e >= 0x3ff + 26) __x = log(__x) + 0.693147180559945309417232121458176568;
    else if (__e >= 0x3ff + 1) __x = log(2 * __x + 1 / (sqrt(__x * __x + 1) + __x));
    else if (__e >= 0x3ff - 26) __x = log1p(__x + __x * __x / (sqrt(__x * __x + 1) + 1));
    return __s ? -__x : __x;
}

inline double __cppbolt_acosh_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    unsigned int __e = (unsigned int)(__u >> 52) & 0x7ff;
    if (__e < 0x3ff + 1) return log1p(__x - 1 + sqrt((__x - 1) * (__x - 1) + 2 * (__x - 1)));
    if (__e < 0x3ff + 26) return log(2 * __x - 1 / (__x + sqrt(__x * __x - 1)));
    return log(__x) + 0.693147180559945309417232121458176568;
}

inline double __cppbolt_atanh_impl(double __x) {
    unsigned long long __u = __cppbolt_u64_bits(__x);
    unsigned int __e = (unsigned int)(__u >> 52) & 0x7ff;
    unsigned int __s = (unsigned int)(__u >> 63);
    double __y;
    __u &= 0x7fffffffffffffffULL;
    __y = __cppbolt_u64_from(__u);
    if (__e < 0x3ff - 1) {
        if (__e < 0x3ff - 32) {
            if (__e == 0) {
            }
        } else {
            __y = 0.5 * log1p(2 * __y + 2 * __y * __y / (1 - __y));
        }
    } else {
        __y = 0.5 * log1p(2 * (__y / (1 - __y)));
    }
    return __s ? -__y : __y;
}
#endif

inline double expm1(double __x) {
#ifdef __CPP_WASM__
    double __r = __cppbolt_expm1_impl(__x);
    if (__x > 709.782712893383973096) errno = ERANGE;
    return __r;
#else
    return __builtin_expm1(__x);
#endif
}

inline double log1p(double __x) {
#ifdef __CPP_WASM__
    if (__x < -1.0) errno = EDOM;
    else if (__x == -1.0) errno = ERANGE;
    return __cppbolt_log1p_impl(__x);
#else
    return __builtin_log1p(__x);
#endif
}

inline double log10(double __x) {
#ifdef __CPP_WASM__
    if (__x < 0.0) errno = EDOM;
    else if (__x == 0.0) errno = ERANGE;
    return __cppbolt_log10_impl(__x);
#else
    return __builtin_log10(__x);
#endif
}

inline double cbrt(double __x) {
#ifdef __CPP_WASM__
    return __cppbolt_cbrt_impl(__x);
#else
    return __builtin_cbrt(__x);
#endif
}

inline double atan(double __x) {
#ifdef __CPP_WASM__
    return __cppbolt_atan_impl(__x);
#else
    return __builtin_atan(__x);
#endif
}

inline double atan2(double __y, double __x) {
#ifdef __CPP_WASM__
    return __cppbolt_atan2_impl(__y, __x);
#else
    return __builtin_atan2(__y, __x);
#endif
}

inline double asin(double __x) {
#ifdef __CPP_WASM__
    if (__x < -1.0 || __x > 1.0) errno = EDOM;
    return __cppbolt_asin_impl(__x);
#else
    return __builtin_asin(__x);
#endif
}

inline double acos(double __x) {
#ifdef __CPP_WASM__
    if (__x < -1.0 || __x > 1.0) errno = EDOM;
    return __cppbolt_acos_impl(__x);
#else
    return __builtin_acos(__x);
#endif
}

inline double sinh(double __x) {
#ifdef __CPP_WASM__
    double __r = __cppbolt_sinh_impl(__x);
    if (isinf(__r) && isfinite(__x)) errno = ERANGE;
    return __r;
#else
    return __builtin_sinh(__x);
#endif
}

inline double cosh(double __x) {
#ifdef __CPP_WASM__
    double __r = __cppbolt_cosh_impl(__x);
    if (isinf(__r) && isfinite(__x)) errno = ERANGE;
    return __r;
#else
    return __builtin_cosh(__x);
#endif
}

inline double tanh(double __x) {
#ifdef __CPP_WASM__
    return __cppbolt_tanh_impl(__x);
#else
    return __builtin_tanh(__x);
#endif
}

inline double asinh(double __x) {
#ifdef __CPP_WASM__
    return __cppbolt_asinh_impl(__x);
#else
    return __builtin_asinh(__x);
#endif
}

inline double acosh(double __x) {
#ifdef __CPP_WASM__
    if (__x < 1.0) errno = EDOM;
    return __cppbolt_acosh_impl(__x);
#else
    return __builtin_acosh(__x);
#endif
}

inline double atanh(double __x) {
#ifdef __CPP_WASM__
    if (__x < -1.0 || __x > 1.0) errno = EDOM;
    else if (__x == -1.0 || __x == 1.0) errno = ERANGE;
    return __cppbolt_atanh_impl(__x);
#else
    return __builtin_atanh(__x);
#endif
}

inline double exp2(double __x) {
#ifdef __CPP_WASM__
    if (isnan(__x) || __x == __builtin_huge_val()) return __x;
    if (__x == -__builtin_huge_val()) return 0.0;
    double __r = pow(2.0, __x);
    if (isinf(__r)) errno = ERANGE;
    else if (__r == 0.0 && __x != 0.0) errno = ERANGE;
    return __r;
#else
    return __builtin_exp2(__x);
#endif
}

inline double log2(double __x) {
#ifdef __CPP_WASM__
    if (__x > 0.0 && isfinite(__x)) {
        int __e;
        double __m = frexp(__x, &__e);
        if (__m == 0.5) return (double)(__e - 1);
        return log(__m) / 0.6931471805599453 + (double)__e;
    }
    return log(__x) / 0.6931471805599453;
#else
    return __builtin_log2(__x);
#endif
}

// Float wrappers compute in double and round once; long double is binary64.
inline float expm1f(float __x) { return (float)expm1((double)__x); }
inline float log1pf(float __x) { return (float)log1p((double)__x); }
inline float log10f(float __x) { return (float)log10((double)__x); }
inline float cbrtf(float __x) { return (float)cbrt((double)__x); }
inline float atanf(float __x) { return (float)atan((double)__x); }
inline float atan2f(float __y, float __x) { return (float)atan2((double)__y, (double)__x); }
inline float asinf(float __x) { return (float)asin((double)__x); }
inline float acosf(float __x) { return (float)acos((double)__x); }
inline float sinhf(float __x) {
    double __d = sinh((double)__x);
    return __cppbolt_float_range(__d, (float)__d);
}
inline float coshf(float __x) {
    double __d = cosh((double)__x);
    return __cppbolt_float_range(__d, (float)__d);
}
inline float tanhf(float __x) { return (float)tanh((double)__x); }
inline float asinhf(float __x) { return (float)asinh((double)__x); }
inline float acoshf(float __x) { return (float)acosh((double)__x); }
inline float atanhf(float __x) { return (float)atanh((double)__x); }
inline float exp2f(float __x) {
    double __d = exp2((double)__x);
    return __cppbolt_float_range(__d, (float)__d);
}
inline float log2f(float __x) { return (float)log2((double)__x); }

inline long double expm1l(long double __x) { return (long double)expm1((double)__x); }
inline long double log1pl(long double __x) { return (long double)log1p((double)__x); }
inline long double log10l(long double __x) { return (long double)log10((double)__x); }
inline long double cbrtl(long double __x) { return (long double)cbrt((double)__x); }
inline long double atanl(long double __x) { return (long double)atan((double)__x); }
inline long double atan2l(long double __y, long double __x) {
    return (long double)atan2((double)__y, (double)__x);
}
inline long double asinl(long double __x) { return (long double)asin((double)__x); }
inline long double acosl(long double __x) { return (long double)acos((double)__x); }
inline long double sinhl(long double __x) { return (long double)sinh((double)__x); }
inline long double coshl(long double __x) { return (long double)cosh((double)__x); }
inline long double tanhl(long double __x) { return (long double)tanh((double)__x); }
inline long double asinhl(long double __x) { return (long double)asinh((double)__x); }
inline long double acoshl(long double __x) { return (long double)acosh((double)__x); }
inline long double atanhl(long double __x) { return (long double)atanh((double)__x); }
inline long double exp2l(long double __x) { return (long double)exp2((double)__x); }
inline long double log2l(long double __x) { return (long double)log2((double)__x); }

// C++ [c.math] additions.
inline float expm1(float __x) { return expm1f(__x); }
inline long double expm1(long double __x) { return expm1l(__x); }
inline float log1p(float __x) { return log1pf(__x); }
inline long double log1p(long double __x) { return log1pl(__x); }
inline float log10(float __x) { return log10f(__x); }
inline long double log10(long double __x) { return log10l(__x); }
inline float cbrt(float __x) { return cbrtf(__x); }
inline long double cbrt(long double __x) { return cbrtl(__x); }
inline float atan(float __x) { return atanf(__x); }
inline long double atan(long double __x) { return atanl(__x); }
inline float atan2(float __y, float __x) { return atan2f(__y, __x); }
inline long double atan2(long double __y, long double __x) { return atan2l(__y, __x); }
inline float asin(float __x) { return asinf(__x); }
inline long double asin(long double __x) { return asinl(__x); }
inline float acos(float __x) { return acosf(__x); }
inline long double acos(long double __x) { return acosl(__x); }
inline float sinh(float __x) { return sinhf(__x); }
inline long double sinh(long double __x) { return sinhl(__x); }
inline float cosh(float __x) { return coshf(__x); }
inline long double cosh(long double __x) { return coshl(__x); }
inline float tanh(float __x) { return tanhf(__x); }
inline long double tanh(long double __x) { return tanhl(__x); }
inline float asinh(float __x) { return asinhf(__x); }
inline long double asinh(long double __x) { return asinhl(__x); }
inline float acosh(float __x) { return acoshf(__x); }
inline long double acosh(long double __x) { return acoshl(__x); }
inline float atanh(float __x) { return atanhf(__x); }
inline long double atanh(long double __x) { return atanhl(__x); }
inline float exp2(float __x) { return exp2f(__x); }
inline long double exp2(long double __x) { return exp2l(__x); }
inline float log2(float __x) { return log2f(__x); }
inline long double log2(long double __x) { return log2l(__x); }

template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
expm1(_Tp __x) { return expm1((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
log1p(_Tp __x) { return log1p((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
log10(_Tp __x) { return log10((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
cbrt(_Tp __x) { return cbrt((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
atan(_Tp __x) { return atan((double)__x); }
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
atan2(_Tp __y, _Up __x) {
    return atan2((__promote_t<_Tp, _Up>)__y, (__promote_t<_Tp, _Up>)__x);
}
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
asin(_Tp __x) { return asin((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
acos(_Tp __x) { return acos((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
sinh(_Tp __x) { return sinh((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
cosh(_Tp __x) { return cosh((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
tanh(_Tp __x) { return tanh((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
asinh(_Tp __x) { return asinh((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
acosh(_Tp __x) { return acosh((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
atanh(_Tp __x) { return atanh((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
exp2(_Tp __x) { return exp2((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
log2(_Tp __x) { return log2((double)__x); }

#endif
