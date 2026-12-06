#ifndef _MATH_H_
#define _MATH_H_

typedef float float_t;
typedef double double_t;

#define HUGE_VAL (__builtin_huge_val())
#define HUGE_VALF (__builtin_huge_valf())
#define INFINITY (__builtin_inff())
#define NAN (__builtin_nanf(""))

#define FP_NAN 0
#define FP_INFINITE 1
#define FP_ZERO 2
#define FP_SUBNORMAL 3
#define FP_NORMAL 4

#ifdef __CPP_WASM__
long long __cppbolt_bits_f64(double);
int __cppbolt_bits_f32(float);

inline long long __cppbolt_bits(double __x) { return __cppbolt_bits_f64(__x); }
inline int __cppbolt_bits(float __x) { return __cppbolt_bits_f32(__x); }
#else
inline long long __cppbolt_bits(double __x) {
    long long __r;
    __builtin_memcpy(&__r, &__x, sizeof __r);
    return __r;
}
inline int __cppbolt_bits(float __x) {
    int __r;
    __builtin_memcpy(&__r, &__x, sizeof __r);
    return __r;
}
#endif

inline int fpclassify(float __x) {
    int __b = __cppbolt_bits(__x);
    int __e = (__b >> 23) & 0xff;
    int __m = __b & 0x7fffff;
    if (__e == 0xff) return __m ? FP_NAN : FP_INFINITE;
    if (__e == 0) return __m ? FP_SUBNORMAL : FP_ZERO;
    return FP_NORMAL;
}

inline int fpclassify(double __x) {
    long long __b = __cppbolt_bits(__x);
    int __e = (int)((__b >> 52) & 0x7ff);
    long long __m = __b & 0xfffffffffffffLL;
    if (__e == 0x7ff) return __m ? FP_NAN : FP_INFINITE;
    if (__e == 0) return __m ? FP_SUBNORMAL : FP_ZERO;
    return FP_NORMAL;
}

inline int isfinite(float __x) { int __c = fpclassify(__x); return __c != FP_NAN && __c != FP_INFINITE; }
inline int isfinite(double __x) { int __c = fpclassify(__x); return __c != FP_NAN && __c != FP_INFINITE; }
inline int isinf(float __x) { return fpclassify(__x) == FP_INFINITE; }
inline int isinf(double __x) { return fpclassify(__x) == FP_INFINITE; }
inline int isnan(float __x) { return fpclassify(__x) == FP_NAN; }
inline int isnan(double __x) { return fpclassify(__x) == FP_NAN; }
inline int isnormal(float __x) { return fpclassify(__x) == FP_NORMAL; }
inline int isnormal(double __x) { return fpclassify(__x) == FP_NORMAL; }
inline int signbit(float __x) { return __cppbolt_bits(__x) < 0; }
inline int signbit(double __x) { return __cppbolt_bits(__x) < 0; }

template<typename _Tp>
inline int fpclassify(_Tp __x) { return fpclassify((double)__x); }
template<typename _Tp>
inline int isfinite(_Tp __x) { return isfinite((double)__x); }
template<typename _Tp>
inline int isinf(_Tp __x) { return isinf((double)__x); }
template<typename _Tp>
inline int isnan(_Tp __x) { return isnan((double)__x); }
template<typename _Tp>
inline int isnormal(_Tp __x) { return isnormal((double)__x); }
template<typename _Tp>
inline int signbit(_Tp __x) { return signbit((double)__x); }

template<typename _Tp, typename _Up>
inline bool isgreater(_Tp __x, _Up __y) { return __x > __y; }
template<typename _Tp, typename _Up>
inline bool isgreaterequal(_Tp __x, _Up __y) { return __x >= __y; }
template<typename _Tp, typename _Up>
inline bool isless(_Tp __x, _Up __y) { return __x < __y; }
template<typename _Tp, typename _Up>
inline bool islessequal(_Tp __x, _Up __y) { return __x <= __y; }
template<typename _Tp, typename _Up>
inline bool islessgreater(_Tp __x, _Up __y) { return __x < __y || __x > __y; }
template<typename _Tp, typename _Up>
inline bool isunordered(_Tp __x, _Up __y) { return isnan(__x) || isnan(__y); }

#ifdef __CPP_WASM__
double __cppbolt_sqrt_f64(double);
float __cppbolt_sqrt_f32(float);
double __cppbolt_fabs_f64(double);
float __cppbolt_fabs_f32(float);
double __cppbolt_floor_f64(double);
float __cppbolt_floor_f32(float);
double __cppbolt_ceil_f64(double);
float __cppbolt_ceil_f32(float);

inline double sqrt(double __x) { return __cppbolt_sqrt_f64(__x); }
inline float sqrtf(float __x) { return __cppbolt_sqrt_f32(__x); }
inline double fabs(double __x) { return __cppbolt_fabs_f64(__x); }
inline float fabsf(float __x) { return __cppbolt_fabs_f32(__x); }
inline double floor(double __x) { return __cppbolt_floor_f64(__x); }
inline float floorf(float __x) { return __cppbolt_floor_f32(__x); }
inline double ceil(double __x) { return __cppbolt_ceil_f64(__x); }
inline float ceilf(float __x) { return __cppbolt_ceil_f32(__x); }

double sin(double);
double cos(double);
double tan(double);
double pow(double, double);
double exp(double);
double log(double);
#else
inline double sqrt(double __x) { return __builtin_sqrt(__x); }
inline float sqrtf(float __x) { return __builtin_sqrtf(__x); }
inline double fabs(double __x) { return __builtin_fabs(__x); }
inline float fabsf(float __x) { return __builtin_fabsf(__x); }
inline double floor(double __x) { return __builtin_floor(__x); }
inline float floorf(float __x) { return __builtin_floorf(__x); }
inline double ceil(double __x) { return __builtin_ceil(__x); }
inline float ceilf(float __x) { return __builtin_ceilf(__x); }
inline double sin(double __x) { return __builtin_sin(__x); }
inline double cos(double __x) { return __builtin_cos(__x); }
inline double tan(double __x) { return __builtin_tan(__x); }
inline double pow(double __x, double __y) { return __builtin_pow(__x, __y); }
inline double exp(double __x) { return __builtin_exp(__x); }
inline double log(double __x) { return __builtin_log(__x); }
#endif

#endif
