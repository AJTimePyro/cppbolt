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
// `libcxx/include/__memory/swap_allocator.h`.

#ifndef _LIBCPP_DETAIL_MEMORY_SWAP_ALLOCATOR_H
#define _LIBCPP_DETAIL_MEMORY_SWAP_ALLOCATOR_H

#include <compat/compiler/compiler.h>
#include <detail/memory/allocator_traits.h>
#include <detail/type_traits/enable_if.h>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Alloc, class _Traits = allocator_traits<_Alloc>,
          __enable_if_t<_Traits::propagate_on_container_swap::value, int> = 0>
inline void __swap_allocator(_Alloc& __a1, _Alloc& __a2) _NOEXCEPT {
  using std::swap;
  swap(__a1, __a2);
}

template <class _Alloc, class _Traits = allocator_traits<_Alloc>,
          __enable_if_t<!_Traits::propagate_on_container_swap::value, int> = 0>
inline void __swap_allocator(_Alloc&, _Alloc&) _NOEXCEPT {}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_SWAP_ALLOCATOR_H
