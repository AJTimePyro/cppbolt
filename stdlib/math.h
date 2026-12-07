#ifndef _MATH_H_
#define _MATH_H_

// C++ <math.h> for cppbolt's C++ frontend. cppbolt compiles C sources as C++
// too, so this is not a standalone C11 header: the C names are overloaded C++
// functions.

#include <detail/type_traits/enable_if.h>
#include <detail/type_traits/is_arithmetic.h>
#include <detail/type_traits/is_integral.h>
#include <errno.h>
#include <fenv.h>

typedef float float_t;
typedef double double_t;

#define HUGE_VAL (__builtin_huge_val())
#define HUGE_VALF (__builtin_huge_valf())
#define HUGE_VALL (__builtin_huge_vall())
#define INFINITY (__builtin_inff())
#define NAN (__builtin_nanf(""))

#define FP_NAN 0
#define FP_INFINITE 1
#define FP_ZERO 2
#define FP_SUBNORMAL 3
#define FP_NORMAL 4

/* WebAssembly cannot observe IEEE floating-point exceptions, so errors are
   reported through errno only. */
#define MATH_ERRNO 1
#define MATH_ERREXCEPT 2
#define math_errhandling MATH_ERRNO

#ifdef __CPP_WASM__
long long __cppbolt_bits_f64(double);
int __cppbolt_bits_f32(float);
double __cppbolt_from_bits_f64(long long);
float __cppbolt_from_bits_f32(int);
float __cppbolt_copysign_f32(float, float);
double __cppbolt_copysign_f64(double, double);
#else
inline long long __cppbolt_bits_f64(double __x) { return __builtin_bit_cast(long long, __x); }
inline int __cppbolt_bits_f32(float __x) { return __builtin_bit_cast(int, __x); }
inline double __cppbolt_from_bits_f64(long long __b) { return __builtin_bit_cast(double, __b); }
inline float __cppbolt_from_bits_f32(int __b) { return __builtin_bit_cast(float, __b); }
inline float __cppbolt_copysign_f32(float __x, float __y) { return __builtin_copysignf(__x, __y); }
inline double __cppbolt_copysign_f64(double __x, double __y) { return __builtin_copysign(__x, __y); }
#endif

#define FP_ILOGB0 (-2147483647 - 1)
#define FP_ILOGBNAN (-2147483647 - 1)

inline int fpclassify(float __x) {
    int __b = __cppbolt_bits_f32(__x);
    int __e = (__b >> 23) & 0xff;
    int __m = __b & 0x7fffff;
    if (__e == 0xff) return __m ? FP_NAN : FP_INFINITE;
    if (__e == 0) return __m ? FP_SUBNORMAL : FP_ZERO;
    return FP_NORMAL;
}

inline int fpclassify(double __x) {
    long long __b = __cppbolt_bits_f64(__x);
    int __e = (int)((__b >> 52) & 0x7ff);
    long long __m = __b & 0xfffffffffffffLL;
    if (__e == 0x7ff) return __m ? FP_NAN : FP_INFINITE;
    if (__e == 0) return __m ? FP_SUBNORMAL : FP_ZERO;
    return FP_NORMAL;
}

// long double is binary64 on cppbolt, so the double inspection is exact.
inline int fpclassify(long double __x) { return fpclassify((double)__x); }

inline bool isfinite(float __x) { int __c = fpclassify(__x); return __c != FP_NAN && __c != FP_INFINITE; }
inline bool isfinite(double __x) { int __c = fpclassify(__x); return __c != FP_NAN && __c != FP_INFINITE; }
inline bool isfinite(long double __x) { return isfinite((double)__x); }
inline bool isinf(float __x) { return fpclassify(__x) == FP_INFINITE; }
inline bool isinf(double __x) { return fpclassify(__x) == FP_INFINITE; }
inline bool isinf(long double __x) { return isinf((double)__x); }
inline bool isnan(float __x) { return fpclassify(__x) == FP_NAN; }
inline bool isnan(double __x) { return fpclassify(__x) == FP_NAN; }
inline bool isnan(long double __x) { return isnan((double)__x); }
inline bool isnormal(float __x) { return fpclassify(__x) == FP_NORMAL; }
inline bool isnormal(double __x) { return fpclassify(__x) == FP_NORMAL; }
inline bool isnormal(long double __x) { return isnormal((double)__x); }
inline bool signbit(float __x) { return __cppbolt_bits_f32(__x) < 0; }
inline bool signbit(double __x) { return __cppbolt_bits_f64(__x) < 0; }
inline bool signbit(long double __x) { return signbit((double)__x); }

template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, int>::type
fpclassify(_Tp __x) { return fpclassify((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, bool>::type
isfinite(_Tp __x) { return isfinite((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, bool>::type
isinf(_Tp __x) { return isinf((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, bool>::type
isnan(_Tp __x) { return isnan((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, bool>::type
isnormal(_Tp __x) { return isnormal((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, bool>::type
signbit(_Tp __x) { return signbit((double)__x); }

inline bool isgreater(float __x, float __y) { return __x > __y; }
inline bool isgreater(double __x, double __y) { return __x > __y; }
inline bool isgreater(long double __x, long double __y) { return __x > __y; }
inline bool isgreaterequal(float __x, float __y) { return __x >= __y; }
inline bool isgreaterequal(double __x, double __y) { return __x >= __y; }
inline bool isgreaterequal(long double __x, long double __y) { return __x >= __y; }
inline bool isless(float __x, float __y) { return __x < __y; }
inline bool isless(double __x, double __y) { return __x < __y; }
inline bool isless(long double __x, long double __y) { return __x < __y; }
inline bool islessequal(float __x, float __y) { return __x <= __y; }
inline bool islessequal(double __x, double __y) { return __x <= __y; }
inline bool islessequal(long double __x, long double __y) { return __x <= __y; }
inline bool islessgreater(float __x, float __y) { return __x < __y || __x > __y; }
inline bool islessgreater(double __x, double __y) { return __x < __y || __x > __y; }
inline bool islessgreater(long double __x, long double __y) { return __x < __y || __x > __y; }
inline bool isunordered(float __x, float __y) { return isnan(__x) || isnan(__y); }
inline bool isunordered(double __x, double __y) { return isnan(__x) || isnan(__y); }
inline bool isunordered(long double __x, long double __y) { return isnan(__x) || isnan(__y); }

// The usual arithmetic conversions promote to long double when any operand
// is long double, otherwise to double ([c.math]/11).
template<typename _Tp, typename _Up>
struct __promote2 {
    typedef double type;
};
template<typename _Tp>
struct __promote2<_Tp, long double> {
    typedef long double type;
};
template<typename _Up>
struct __promote2<long double, _Up> {
    typedef long double type;
};
template<>
struct __promote2<long double, long double> {
    typedef long double type;
};
template<typename _Tp, typename _Up>
using __promote_t = typename __promote2<_Tp, _Up>::type;

template<typename _Tp, typename _Up, typename _Vp>
struct __promote3 {
    typedef typename __promote2<typename __promote2<_Tp, _Up>::type, _Vp>::type type;
};
template<typename _Tp, typename _Up, typename _Vp>
using __promote3_t = typename __promote3<_Tp, _Up, _Vp>::type;

// The float,float overload above wins for two floats, so these templates only
// serve mixed or integer operands.
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              bool>::type
isgreater(_Tp __x, _Up __y) {
    return isgreater((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              bool>::type
isgreaterequal(_Tp __x, _Up __y) {
    return isgreaterequal((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              bool>::type
isless(_Tp __x, _Up __y) {
    return isless((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              bool>::type
islessequal(_Tp __x, _Up __y) {
    return islessequal((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              bool>::type
islessgreater(_Tp __x, _Up __y) {
    return islessgreater((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              bool>::type
isunordered(_Tp __x, _Up __y) {
    return isunordered((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}

#ifdef __CPP_WASM__
double __cppbolt_sqrt_f64(double);
float __cppbolt_sqrt_f32(float);
double __cppbolt_fabs_f64(double);
float __cppbolt_fabs_f32(float);
double __cppbolt_floor_f64(double);
float __cppbolt_floor_f32(float);
double __cppbolt_ceil_f64(double);
float __cppbolt_ceil_f32(float);

inline double fabs(double __x) { return __cppbolt_fabs_f64(__x); }
inline float fabsf(float __x) { return __cppbolt_fabs_f32(__x); }
// floor and ceil must ignore the rounding mode, and a zero result keeps the
// sign of the operand.
inline double floor(double __x) {
    double __r = __cppbolt_floor_f64(__x);
    return __r == 0.0 ? (signbit(__x) ? -0.0 : 0.0) : __r;
}
inline float floorf(float __x) {
    float __r = __cppbolt_floor_f32(__x);
    return __r == 0.0f ? (signbit(__x) ? -0.0f : 0.0f) : __r;
}
inline double ceil(double __x) {
    double __r = __cppbolt_ceil_f64(__x);
    return __r == 0.0 ? (signbit(__x) ? -0.0 : 0.0) : __r;
}
inline float ceilf(float __x) {
    float __r = __cppbolt_ceil_f32(__x);
    return __r == 0.0f ? (signbit(__x) ? -0.0f : 0.0f) : __r;
}

double __cppbolt_sin_f64(double);
double __cppbolt_cos_f64(double);
double __cppbolt_tan_f64(double);
double __cppbolt_pow_f64(double, double);
double __cppbolt_exp_f64(double);
double __cppbolt_log_f64(double);

inline double __cppbolt_raw_sqrt(double __x) { return __cppbolt_sqrt_f64(__x); }
inline float __cppbolt_raw_sqrtf(float __x) { return __cppbolt_sqrt_f32(__x); }
inline double __cppbolt_raw_sin(double __x) { return __cppbolt_sin_f64(__x); }
inline double __cppbolt_raw_cos(double __x) { return __cppbolt_cos_f64(__x); }
inline double __cppbolt_raw_tan(double __x) { return __cppbolt_tan_f64(__x); }
inline double __cppbolt_raw_pow(double __x, double __y) { return __cppbolt_pow_f64(__x, __y); }
inline double __cppbolt_raw_exp(double __x) { return __cppbolt_exp_f64(__x); }
inline double __cppbolt_raw_log(double __x) { return __cppbolt_log_f64(__x); }
#else
inline double fabs(double __x) { return __builtin_fabs(__x); }
inline float fabsf(float __x) { return __builtin_fabsf(__x); }
inline double floor(double __x) {
    double __r = __builtin_floor(__x);
    return __r == 0.0 ? (signbit(__x) ? -0.0 : 0.0) : __r;
}
inline float floorf(float __x) {
    float __r = __builtin_floorf(__x);
    return __r == 0.0f ? (signbit(__x) ? -0.0f : 0.0f) : __r;
}
inline double ceil(double __x) {
    double __r = __builtin_ceil(__x);
    return __r == 0.0 ? (signbit(__x) ? -0.0 : 0.0) : __r;
}
inline float ceilf(float __x) {
    float __r = __builtin_ceilf(__x);
    return __r == 0.0f ? (signbit(__x) ? -0.0f : 0.0f) : __r;
}

inline double __cppbolt_raw_sqrt(double __x) { return __builtin_sqrt(__x); }
inline float __cppbolt_raw_sqrtf(float __x) { return __builtin_sqrtf(__x); }
inline double __cppbolt_raw_sin(double __x) { return __builtin_sin(__x); }
inline double __cppbolt_raw_cos(double __x) { return __builtin_cos(__x); }
inline double __cppbolt_raw_tan(double __x) { return __builtin_tan(__x); }
inline double __cppbolt_raw_pow(double __x, double __y) { return __builtin_pow(__x, __y); }
inline double __cppbolt_raw_exp(double __x) { return __builtin_exp(__x); }
inline double __cppbolt_raw_log(double __x) { return __builtin_log(__x); }
#endif

// C11 7.12.1: domain errors set EDOM, pole and range errors set ERANGE.
inline double sqrt(double __x) {
    if (__x < 0.0) errno = EDOM;
    return __cppbolt_raw_sqrt(__x);
}
inline float sqrtf(float __x) {
    if (__x < 0.0f) errno = EDOM;
    return __cppbolt_raw_sqrtf(__x);
}
inline double sin(double __x) {
    if (isinf(__x)) errno = EDOM;
    return __cppbolt_raw_sin(__x);
}
inline double cos(double __x) {
    if (isinf(__x)) errno = EDOM;
    return __cppbolt_raw_cos(__x);
}
inline double tan(double __x) {
    if (isinf(__x)) errno = EDOM;
    return __cppbolt_raw_tan(__x);
}
inline double exp(double __x) {
    double __r = __cppbolt_raw_exp(__x);
    if (isfinite(__x) && (isinf(__r) || __r == 0.0)) errno = ERANGE;
    return __r;
}
inline double log(double __x) {
    if (__x < 0.0) errno = EDOM;
    else if (__x == 0.0) errno = ERANGE;
    return __cppbolt_raw_log(__x);
}
inline double pow(double __x, double __y) {
    if (__x == 1.0 || (__x == -1.0 && isinf(__y))) {
        return 1.0;
    }
    double __r = __cppbolt_raw_pow(__x, __y);
    if (isfinite(__x) && isfinite(__y)) {
        if (isnan(__r) && __x < 0.0) errno = EDOM;
        else if (isinf(__r) || (__r == 0.0 && __x != 0.0)) errno = ERANGE;
    }
    return __r;
}

inline long double sqrtl(long double __x) { return (long double)sqrt((double)__x); }
inline long double fabsl(long double __x) { return (long double)fabs((double)__x); }
inline long double floorl(long double __x) { return (long double)floor((double)__x); }
inline long double ceill(long double __x) { return (long double)ceil((double)__x); }
inline long double sqrt(long double __x) { return sqrtl(__x); }
inline long double fabs(long double __x) { return fabsl(__x); }
inline long double floor(long double __x) { return floorl(__x); }
inline long double ceil(long double __x) { return ceill(__x); }
inline long double sin(long double __x) { return (long double)sin((double)__x); }
inline long double cos(long double __x) { return (long double)cos((double)__x); }
inline long double tan(long double __x) { return (long double)tan((double)__x); }
inline long double exp(long double __x) { return (long double)exp((double)__x); }
inline long double log(long double __x) { return (long double)log((double)__x); }
inline long double pow(long double __x, long double __y) { return (long double)pow((double)__x, (double)__y); }
inline long double sinl(long double __x) { return sin(__x); }
inline long double cosl(long double __x) { return cos(__x); }
inline long double tanl(long double __x) { return tan(__x); }
inline long double expl(long double __x) { return exp(__x); }
inline long double logl(long double __x) { return log(__x); }
inline long double powl(long double __x, long double __y) { return pow(__x, __y); }

inline float abs(float __x) { return fabsf(__x); }
inline double abs(double __x) { return fabs(__x); }
inline long double abs(long double __x) { return fabsl(__x); }

// The f32 wrappers compute in double and round once to float. A finite
// nonzero double that does not fit a float is a range error, matching the
// native float functions; a subnormal float result is not.
inline float __cppbolt_float_range(double __d, float __f) {
    if (isfinite(__d) && __d != 0.0 && (isinf(__f) || __f == 0.0f)) errno = ERANGE;
    return __f;
}

// The f32 wrappers reuse the f64 host imports: the host computes these in
// double anyway, so an f32 import would perform the same work.
inline float sinf(float __x) { return (float)sin((double)__x); }
inline float cosf(float __x) { return (float)cos((double)__x); }
inline float tanf(float __x) { return (float)tan((double)__x); }
inline float expf(float __x) {
    double __d = exp((double)__x);
    return __cppbolt_float_range(__d, (float)__d);
}
inline float logf(float __x) { return (float)log((double)__x); }
inline float powf(float __x, float __y) {
    double __d = pow((double)__x, (double)__y);
    return __cppbolt_float_range(__d, (float)__d);
}

inline float sin(float __x) { return sinf(__x); }
inline float cos(float __x) { return cosf(__x); }
inline float tan(float __x) { return tanf(__x); }
inline float exp(float __x) { return expf(__x); }
inline float log(float __x) { return logf(__x); }
inline float pow(float __x, float __y) { return powf(__x, __y); }

template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
sin(_Tp __x) { return sin((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
cos(_Tp __x) { return cos((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
tan(_Tp __x) { return tan((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
exp(_Tp __x) { return exp((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
log(_Tp __x) { return log((double)__x); }
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
pow(_Tp __x, _Up __y) { return pow((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y); }

inline double trunc(double __x) { return __x < 0.0 ? ceil(__x) : floor(__x); }
inline float truncf(float __x) { return __x < 0.0f ? ceilf(__x) : floorf(__x); }
inline long double truncl(long double __x) { return (long double)trunc((double)__x); }

inline double round(double __x) {
    if (!isfinite(__x) || __x == 0.0) return __x;
    double __t = trunc(__x);
    if (fabs(__x - __t) >= 0.5) {
        __t += __x < 0.0 ? -1.0 : 1.0;
    }
    return __t;
}

inline float roundf(float __x) {
    if (!isfinite(__x) || __x == 0.0f) return __x;
    return (float)round((double)__x);
}

// Round to nearest, ties to even. A halfway case implies |x| < 2^52, so the
// integer part fits in long long.
inline double __cppbolt_nearest_even(double __x) {
    double __t = trunc(__x);
    double __d = __x - __t;
    if (__d > 0.5) return __t + 1.0;
    if (__d < -0.5) return __t - 1.0;
    if ((__d == 0.5 || __d == -0.5) && ((long long)__t) % 2 != 0) {
        return __d > 0.0 ? __t + 1.0 : __t - 1.0;
    }
    return __t;
}

inline double nearbyint(double __x) {
    int __mode = fegetround();
    if (__mode == FE_DOWNWARD) return floor(__x);
    if (__mode == FE_UPWARD) return ceil(__x);
    if (__mode == FE_TOWARDZERO) return trunc(__x);
    return __cppbolt_nearest_even(__x);
}

inline float nearbyintf(float __x) { return (float)nearbyint((double)__x); }
inline long double nearbyintl(long double __x) {
    return (long double)nearbyint((double)__x);
}

// rint differs from nearbyint only by raising FE_INEXACT, which is
// unobservable here, so both share the implementation.
inline double rint(double __x) { return nearbyint(__x); }
inline float rintf(float __x) { return nearbyintf(__x); }
inline long double rintl(long double __x) { return nearbyintl(__x); }

inline bool __cppbolt_fits_long(double __x) {
    if (sizeof(long) == 4) {
        return __x >= -2147483648.0 && __x < 2147483648.0;
    }
    return __x >= -9223372036854775808.0 && __x < 9223372036854775808.0;
}

inline bool __cppbolt_fits_llong(double __x) {
    return __x >= -9223372036854775808.0 && __x < 9223372036854775808.0;
}

inline long __cppbolt_long_min() { return -((long)(((unsigned long)-1) >> 1)) - 1; }
inline long long __cppbolt_llong_min() {
    return -((long long)(((unsigned long long)-1) >> 1)) - 1;
}

// The casts below truncate, so every value is range-checked first: Wasm
// i32/i64 truncation traps on NaN, infinity and overflow.
inline long lrint(double __x) {
    double __r = rint(__x);
    if (!__cppbolt_fits_long(__r)) {
        errno = EDOM;
        return __cppbolt_long_min();
    }
    return (long)__r;
}

inline long long llrint(double __x) {
    double __r = rint(__x);
    if (!__cppbolt_fits_llong(__r)) {
        errno = EDOM;
        return __cppbolt_llong_min();
    }
    return (long long)__r;
}

inline long lround(double __x) {
    double __r = round(__x);
    if (!__cppbolt_fits_long(__r)) {
        errno = EDOM;
        return __cppbolt_long_min();
    }
    return (long)__r;
}

inline long long llround(double __x) {
    double __r = round(__x);
    if (!__cppbolt_fits_llong(__r)) {
        errno = EDOM;
        return __cppbolt_llong_min();
    }
    return (long long)__r;
}

inline long lrintf(float __x) { return lrint((double)__x); }
inline long lrintl(long double __x) { return lrint((double)__x); }
inline long long llrintf(float __x) { return llrint((double)__x); }
inline long long llrintl(long double __x) { return llrint((double)__x); }
inline long lroundf(float __x) { return lround((double)__x); }
inline long lroundl(long double __x) { return lround((double)__x); }
inline long long llroundf(float __x) { return llround((double)__x); }
inline long long llroundl(long double __x) { return llround((double)__x); }

inline double frexp(double __x, int* __e) {
    long long __b = __cppbolt_bits_f64(__x);
    int __ex = (int)((__b >> 52) & 0x7ff);
    if (__ex == 0x7ff || __x == 0.0) {
        *__e = 0;
        return __x;
    }
    if (__ex == 0) {
        __x *= 18014398509481984.0; // 2^54
        __b = __cppbolt_bits_f64(__x);
        __ex = (int)((__b >> 52) & 0x7ff);
        *__e = __ex - 1022 - 54;
    } else {
        *__e = __ex - 1022;
    }
    double __r = __cppbolt_from_bits_f64((__b & 0x000fffffffffffffLL) | (1022LL << 52));
    return __b < 0 ? -__r : __r;
}

inline float frexpf(float __x, int* __e) {
    if (__x == 0.0f || !isfinite(__x)) {
        *__e = 0;
        return __x;
    }
    return (float)frexp((double)__x, __e);
}

inline double __cppbolt_ldexp(double __x, int __n) {
    if (__x == 0.0 || !isfinite(__x)) return __x;
    long long __b = __cppbolt_bits_f64(__x);
    bool __neg = __b < 0;
    int __ex = (int)((__b >> 52) & 0x7ff);
    long long __target = (long long)__ex + __n;
    if (__ex == 0) {
        // Normalize subnormals so the exponent arithmetic below is uniform.
        __x *= 18014398509481984.0; // 2^54
        __b = __cppbolt_bits_f64(__x);
        __ex = (int)((__b >> 52) & 0x7ff);
        __target = (long long)__ex + __n - 54;
    }
    if (__target >= 0x7ff) return __neg ? -__builtin_huge_val() : __builtin_huge_val();
    if (__target <= 0) {
        if (__target < -52) return __neg ? -0.0 : 0.0;
        // Keep the significand normal, then scale by 2^-1022 once so the
        // subnormal result is rounded exactly once.
        __b = (__b & 0x000fffffffffffffLL) | ((__target + 1022) << 52);
        __x = __cppbolt_from_bits_f64(__b) * __cppbolt_from_bits_f64((long long)1 << 52);
        return __neg ? -__x : __x;
    }
    __b = (__b & 0x000fffffffffffffLL) | (__target << 52);
    __x = __cppbolt_from_bits_f64(__b);
    return __neg ? -__x : __x;
}

inline double ldexp(double __x, int __n) {
    double __r = __cppbolt_ldexp(__x, __n);
    if (isfinite(__x) && __x != 0.0 && (isinf(__r) || __r == 0.0)) errno = ERANGE;
    return __r;
}

inline float ldexpf(float __x, int __n) {
    double __d = ldexp((double)__x, __n);
    return __cppbolt_float_range(__d, (float)__d);
}

inline double hypot(double __x, double __y) {
    __x = fabs(__x);
    __y = fabs(__y);
    if (isinf(__x) || isinf(__y)) return __builtin_huge_val();
    if (isnan(__x) || isnan(__y)) return __x + __y;
    if (__x < __y) {
        double __t = __x;
        __x = __y;
        __y = __t;
    }
    if (__x == 0.0) return 0.0;
    double __r = __y / __x;
    __r = __x * sqrt(1.0 + __r * __r);
    if (isinf(__r)) errno = ERANGE;
    return __r;
}

inline float hypotf(float __x, float __y) {
    double __d = hypot((double)__x, (double)__y);
    return __cppbolt_float_range(__d, (float)__d);
}
inline float hypot(float __x, float __y) { return hypotf(__x, __y); }
inline long double hypotl(long double __x, long double __y) {
    return (long double)hypot((double)__x, (double)__y);
}
inline long double hypot(long double __x, long double __y) { return hypotl(__x, __y); }

inline double hypot(double __x, double __y, double __z) {
    __x = fabs(__x);
    __y = fabs(__y);
    __z = fabs(__z);
    if (isinf(__x) || isinf(__y) || isinf(__z)) return __builtin_huge_val();
    if (isnan(__x) || isnan(__y) || isnan(__z)) return __x + __y + __z;
    double __m = __x > __y ? __x : __y;
    if (__z > __m) __m = __z;
    if (__m == 0.0) return 0.0;
    // Scale the largest argument into [0.5, 1) so the sum of squares stays in
    // [0.25, 3) and one final ldexp does the single rounding.
    int __e = 0;
    frexp(__m, &__e);
    __x = __cppbolt_ldexp(__x, -__e);
    __y = __cppbolt_ldexp(__y, -__e);
    __z = __cppbolt_ldexp(__z, -__e);
    double __r = __cppbolt_ldexp(sqrt(__x * __x + __y * __y + __z * __z), __e);
    if (isinf(__r)) errno = ERANGE;
    return __r;
}

inline float hypot(float __x, float __y, float __z) {
    // The double computation is exact for float inputs except for the final
    // cast, which rounds once.
    return (float)hypot((double)__x, (double)__y, (double)__z);
}

inline long double hypot(long double __x, long double __y, long double __z) {
    return (long double)hypot((double)__x, (double)__y, (double)__z);
}

inline float trunc(float __x) { return truncf(__x); }
inline float round(float __x) { return roundf(__x); }
inline float frexp(float __x, int* __e) { return frexpf(__x, __e); }
inline float ldexp(float __x, int __n) { return ldexpf(__x, __n); }
inline long double trunc(long double __x) { return truncl(__x); }
inline long double roundl(long double __x) { return (long double)round((double)__x); }
inline long double round(long double __x) { return roundl(__x); }
inline long double frexpl(long double __x, int* __e) { return (long double)frexp((double)__x, __e); }
inline long double frexp(long double __x, int* __e) { return frexpl(__x, __e); }
inline long double ldexpl(long double __x, int __n) { return (long double)ldexp((double)__x, __n); }
inline long double ldexp(long double __x, int __n) { return ldexpl(__x, __n); }
inline float nearbyint(float __x) { return nearbyintf(__x); }
inline long double nearbyint(long double __x) { return nearbyintl(__x); }
inline float rint(float __x) { return rintf(__x); }
inline long double rint(long double __x) { return rintl(__x); }
inline long lrint(float __x) { return lrintf(__x); }
inline long lrint(long double __x) { return lrintl(__x); }
inline long long llrint(float __x) { return llrintf(__x); }
inline long long llrint(long double __x) { return llrintl(__x); }
inline long lround(float __x) { return lroundf(__x); }
inline long lround(long double __x) { return lroundl(__x); }
inline long long llround(float __x) { return llroundf(__x); }
inline long long llround(long double __x) { return llroundl(__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
trunc(_Tp __x) { return trunc((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
round(_Tp __x) { return round((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
frexp(_Tp __x, int* __e) { return frexp((double)__x, __e); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
ldexp(_Tp __x, int __n) { return ldexp((double)__x, __n); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
nearbyint(_Tp __x) { return nearbyint((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, double>::type
rint(_Tp __x) { return rint((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, long>::type
lrint(_Tp __x) { return lrint((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, long long>::type
llrint(_Tp __x) { return llrint((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, long>::type
lround(_Tp __x) { return lround((double)__x); }
template<typename _Tp>
inline typename std::enable_if<std::is_integral<_Tp>::value, long long>::type
llround(_Tp __x) { return llround((double)__x); }
template<typename _Tp, typename _Up>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value,
                              __promote_t<_Tp, _Up> >::type
hypot(_Tp __x, _Up __y) {
    return hypot((__promote_t<_Tp, _Up>)__x, (__promote_t<_Tp, _Up>)__y);
}
template<typename _Tp, typename _Up, typename _Vp>
inline typename std::enable_if<std::is_arithmetic<_Tp>::value && std::is_arithmetic<_Up>::value
                                  && std::is_arithmetic<_Vp>::value,
                              __promote3_t<_Tp, _Up, _Vp> >::type
hypot(_Tp __x, _Up __y, _Vp __z) {
    return hypot((__promote3_t<_Tp, _Up, _Vp>)__x,
                 (__promote3_t<_Tp, _Up, _Vp>)__y,
                 (__promote3_t<_Tp, _Up, _Vp>)__z);
}

#include <detail/math/bits.h>
#include <detail/math/libm.h>
#include <detail/math/transcendental.h>

#endif
