#ifndef _MINI_STL_FENV_H_
#define _MINI_STL_FENV_H_

#ifdef __CPP_WASM__
// WebAssembly MVP has no floating-point exception status and no dynamic
// rounding mode: arithmetic always rounds to nearest. The rounding mode below
// is software state consulted by the <math.h> rounding functions only.
#define FE_TONEAREST 0
#define FE_DOWNWARD 0x400
#define FE_UPWARD 0x800
#define FE_TOWARDZERO 0xc00

// Floating-point exceptions are not observable, so every flag is unsupported.
#define FE_INVALID 0
#define FE_DIVBYZERO 0
#define FE_OVERFLOW 0
#define FE_UNDERFLOW 0
#define FE_INEXACT 0
#define FE_ALL_EXCEPT 0

typedef int fenv_t;
typedef int fexcept_t;

#define FE_DFL_ENV ((const fenv_t*)-1)

inline int* __cppbolt_rounding_mode() {
    static int __mode = FE_TONEAREST;
    return &__mode;
}

inline int fegetround() { return *__cppbolt_rounding_mode(); }

inline int fesetround(int __mode) {
    if (__mode != FE_TONEAREST && __mode != FE_DOWNWARD && __mode != FE_UPWARD &&
        __mode != FE_TOWARDZERO) {
        return 1;
    }
    *__cppbolt_rounding_mode() = __mode;
    return 0;
}

inline int feclearexcept(int) { return 0; }
inline int fetestexcept(int) { return 0; }
inline int feraiseexcept(int) { return 0; }
inline int fegetexceptflag(fexcept_t* __flagp, int) {
    *__flagp = 0;
    return 0;
}
inline int fesetexceptflag(const fexcept_t*, int) { return 0; }

inline int fegetenv(fenv_t* __envp) {
    *__envp = fegetround();
    return 0;
}
inline int fesetenv(const fenv_t* __envp) {
    return fesetround(__envp == FE_DFL_ENV ? FE_TONEAREST : *__envp);
}
inline int feholdexcept(fenv_t* __envp) {
    *__envp = fegetround();
    return 0;
}
inline int feupdateenv(const fenv_t* __envp) { return fesetenv(__envp); }
#else
#include_next <fenv.h>
#endif

#endif
