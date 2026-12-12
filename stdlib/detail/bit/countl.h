#ifndef _MINI_STL_DETAIL_BIT_COUNTL_H_
#define _MINI_STL_DETAIL_BIT_COUNTL_H_

#include <compat/compiler/compiler.h>
#include <limits>

_LIBCPP_BEGIN_NAMESPACE_STD

// Number of leading zero bits in the value; the full width for zero.
template <class _Tp>
constexpr int __countl_zero(_Tp __t) noexcept {
    const int __digits = numeric_limits<_Tp>::digits;
    int __count = 0;
    for (int __bit = __digits - 1; __bit >= 0; --__bit) {
        if ((__t >> __bit) & _Tp(1))
            break;
        ++__count;
    }
    return __count;
}

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_BIT_COUNTL_H_
