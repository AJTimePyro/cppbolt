#ifndef _MINI_STL_DETAIL_BIT_COUNTR_H_
#define _MINI_STL_DETAIL_BIT_COUNTR_H_

#include <compat/compiler/compiler.h>
#include <limits>

_LIBCPP_BEGIN_NAMESPACE_STD

// Number of trailing zero bits in the value; the full width for zero.
template <class _Tp>
constexpr int __countr_zero(_Tp __t) noexcept {
    const int __digits = numeric_limits<_Tp>::digits;
#if defined(__CPP_WASM__) || (defined(__has_builtin) && __has_builtin(__builtin_ctzg))
    return __builtin_ctzg(__t, __digits);
#else
    if (__t == 0)
        return __digits;
    int __count = 0;
    while (((__t >> __count) & _Tp(1)) == 0)
        ++__count;
    return __count;
#endif
}

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_BIT_COUNTR_H_
