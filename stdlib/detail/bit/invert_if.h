#ifndef _MINI_STL_DETAIL_BIT_INVERT_IF_H_
#define _MINI_STL_DETAIL_BIT_INVERT_IF_H_

#include <compat/compiler/compiler.h>

_LIBCPP_BEGIN_NAMESPACE_STD

template <bool _Invert, class _Tp>
constexpr _Tp __invert_if(_Tp __v) {
    if (_Invert) return ~__v;
    return __v;
}

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_BIT_INVERT_IF_H_
