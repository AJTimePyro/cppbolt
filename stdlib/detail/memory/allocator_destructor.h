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
// `libcxx/include/__memory/allocator_destructor.h`. The allocator is stored by
// pointer so the deleter is default-constructible, which cppbolt's unique_ptr
// needs because it cannot forward constructor arguments to a deleter base.

#ifndef _LIBCPP_DETAIL_MEMORY_ALLOCATOR_DESTRUCTOR_H
#define _LIBCPP_DETAIL_MEMORY_ALLOCATOR_DESTRUCTOR_H

#include <compat/compiler/compiler.h>
#include <detail/memory/addressof.h>
#include <detail/memory/allocator_traits.h>

_LIBCPP_BEGIN_NAMESPACE_STD

// Deleter that returns a block to its allocator; pairs with unique_ptr to hold
// a freshly allocated block until it is safe to hand it to a container.
template <class _Alloc>
class __allocator_destructor {
  typedef allocator_traits<_Alloc> __alloc_traits;

public:
  typedef typename __alloc_traits::pointer pointer;
  typedef typename __alloc_traits::size_type size_type;

private:
  _Alloc* __alloc_;
  size_type __s_;

public:
  __allocator_destructor() _NOEXCEPT : __alloc_(nullptr), __s_(0) {}
  __allocator_destructor(_Alloc& __a, size_type __s) _NOEXCEPT : __alloc_(std::addressof(__a)), __s_(__s) {}
  void operator()(pointer __p) _NOEXCEPT {
    if (__alloc_)
      __alloc_traits::deallocate(*__alloc_, __p, __s_);
  }
};

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_ALLOCATOR_DESTRUCTOR_H
