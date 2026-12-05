//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5)
// `libcxx/include/__type_traits/is_empty.h`. cppbolt accepts `__is_empty(T)`
// as a constant initializer but not as a non-type template argument, so the
// trait carries the same members directly instead of deriving from
// `integral_constant<bool, __is_empty(T)>`.

#ifndef _LIBCPP_DETAIL_TYPE_TRAITS_IS_EMPTY_H
#define _LIBCPP_DETAIL_TYPE_TRAITS_IS_EMPTY_H

#include <compat/compiler/compiler.h>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Tp>
struct _LIBCPP_NO_SPECIALIZATIONS is_empty {
  static constexpr bool value = __is_empty(_Tp);
  typedef bool value_type;
  typedef is_empty type;
  _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR operator bool() const _NOEXCEPT { return value; }
  _LIBCPP_HIDE_FROM_ABI constexpr bool operator()() const _NOEXCEPT { return value; }
};

#if _LIBCPP_STD_VER >= 17
template <class _Tp>
inline constexpr bool is_empty_v = __is_empty(_Tp);
#endif

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_TYPE_TRAITS_IS_EMPTY_H
