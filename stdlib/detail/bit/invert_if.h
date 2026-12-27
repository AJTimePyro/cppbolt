//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5)
// `libcxx/include/__bit/invert_if.h`.

#ifndef _MINI_STL_DETAIL_BIT_INVERT_IF_H_
#define _MINI_STL_DETAIL_BIT_INVERT_IF_H_

#include <compat/compiler/compiler.h>

_LIBCPP_BEGIN_NAMESPACE_STD

template <bool _Invert, class _Tp>
_LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX14 _Tp __invert_if(_Tp __v) {
    if (_Invert)
        return ~__v;
    return __v;
}

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_BIT_INVERT_IF_H_
