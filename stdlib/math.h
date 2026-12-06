#ifndef _MATH_H_
#define _MATH_H_

typedef float float_t;
typedef double double_t;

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
