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
// `libcxx/include/__memory/to_address.h`. Only the C++17 internal helper is
// imported; `std::to_address` is a C++20 interface.

#ifndef _LIBCPP_DETAIL_MEMORY_TO_ADDRESS_H
#define _LIBCPP_DETAIL_MEMORY_TO_ADDRESS_H

#include <detail/memory/addressof.h>
#include <detail/memory/pointer_traits.h>
#include <type_traits>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Tp>
inline _Tp* __cppbolt_to_address(_Tp* __p) _NOEXCEPT {
  return __p;
}

template <class _Ptr>
inline typename pointer_traits<_Ptr>::element_type*
__cppbolt_to_address(const _Ptr& __p) _NOEXCEPT;

template <class _Ptr>
inline auto __cppbolt_to_address_impl(const _Ptr& __p, int) _NOEXCEPT
    -> decltype(pointer_traits<_Ptr>::to_address(__p)) {
  return pointer_traits<_Ptr>::to_address(__p);
}

template <class _Ptr>
inline typename pointer_traits<_Ptr>::element_type*
__cppbolt_to_address_impl(const _Ptr& __p, long) _NOEXCEPT {
  return std::__cppbolt_to_address(__p.operator->());
}

template <class _Ptr>
inline typename pointer_traits<_Ptr>::element_type*
__cppbolt_to_address(const _Ptr& __p) _NOEXCEPT {
  return std::__cppbolt_to_address_impl(__p, 0);
}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_TO_ADDRESS_H
