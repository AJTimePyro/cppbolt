// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5)
// `libcxx/include/__memory/construct_at.h`. The assertion helpers and C++20
// array recursion are omitted; the C++17 internal and public entry points are
// kept.

#ifndef _LIBCPP_DETAIL_MEMORY_CONSTRUCT_AT_H
#define _LIBCPP_DETAIL_MEMORY_CONSTRUCT_AT_H

#include <compat/compiler/compiler.h>
#include <detail/memory/addressof.h>
#include <new>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

// cppbolt does not need the upstream decltype SFINAE guard here; keeping it
// breaks substitution for constructor arguments with a class type.
template <class _Tp, class... _Args>
_LIBCPP_HIDE_FROM_ABI _Tp* __construct_at(_Tp* __location, _Args&&... __args) {
  return ::new (static_cast<void*>(__location)) _Tp(static_cast<_Args&&>(__args)...);
}

template <class _Tp>
_LIBCPP_HIDE_FROM_ABI void __destroy_at(_Tp* __loc) {
  __loc->~_Tp();
}

// cppbolt compatibility: vector still calls the public spelling directly.
template <class _Tp, class... _Args>
_LIBCPP_HIDE_FROM_ABI _Tp* construct_at(_Tp* __p, _Args&&... __args) {
  return std::__construct_at(__p, static_cast<_Args&&>(__args)...);
}

#if _LIBCPP_STD_VER >= 17
template <class _Tp>
_LIBCPP_HIDE_FROM_ABI void destroy_at(_Tp* __loc) {
  std::__destroy_at(__loc);
}
#endif

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_CONSTRUCT_AT_H
