//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

#ifndef _LIBCPP___TYPE_TRAITS_MAKE_SIGNED_H
#define _LIBCPP___TYPE_TRAITS_MAKE_SIGNED_H

#include <compat/compiler/compiler.h>
#include <detail/type_traits/builtins.h>
#include <detail/type_traits/is_integral.h>

#if !defined(_LIBCPP_HAS_NO_PRAGMA_SYSTEM_HEADER)
#  pragma GCC system_header
#endif

_LIBCPP_BEGIN_NAMESPACE_STD

// cppbolt adaptation: upstream selects the signed twin via `__type_list` and
// `is_enum`, then restores cv with `__copy_cv_t`. cppbolt has no enum base or
// 128-bit types, so the upstream specializations are written out directly for
// its integer types.
template <class _Tp, class = void>
struct __cppbolt_make_signed {};

// clang-format off
template <> struct __cppbolt_make_signed<bool, void> {};
template <> struct __cppbolt_make_signed<char, void> {typedef signed char type;};
template <> struct __cppbolt_make_signed<signed char, void> {typedef signed char type;};
template <> struct __cppbolt_make_signed<unsigned char, void> {typedef signed char type;};
template <> struct __cppbolt_make_signed<short, void> {typedef short     type;};
template <> struct __cppbolt_make_signed<unsigned short, void> {typedef short     type;};
template <> struct __cppbolt_make_signed<int, void> {typedef int       type;};
template <> struct __cppbolt_make_signed<unsigned int, void> {typedef int       type;};
template <> struct __cppbolt_make_signed<long, void> {typedef long      type;};
template <> struct __cppbolt_make_signed<unsigned long, void> {typedef long      type;};
template <> struct __cppbolt_make_signed<long long, void> {typedef long long type;};
template <> struct __cppbolt_make_signed<unsigned long long, void> {typedef long long type;};
// clang-format on

template <class _Tp>
using __make_signed_t = typename __cppbolt_make_signed<_Tp>::type;

template <class _Tp>
struct _LIBCPP_NO_SPECIALIZATIONS make_signed {
  using type _LIBCPP_NODEBUG = __make_signed_t<_Tp>;
};

#if _LIBCPP_STD_VER >= 14
template <class _Tp>
using make_signed_t = __make_signed_t<_Tp>;
#endif

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP___TYPE_TRAITS_MAKE_SIGNED_H
