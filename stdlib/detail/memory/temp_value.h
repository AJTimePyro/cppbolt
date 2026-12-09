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
// `libcxx/include/__memory/temp_value.h`. cppbolt has no union support, so the
// value lives in an aligned byte buffer constructed through the allocator.

#ifndef _LIBCPP_DETAIL_MEMORY_TEMP_VALUE_H
#define _LIBCPP_DETAIL_MEMORY_TEMP_VALUE_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/memory/allocator_traits.h>

_LIBCPP_BEGIN_NAMESPACE_STD

// Holds one value constructed through an allocator so modifiers can take a
// copy of an argument that aliases an element before shifting the container.
template <class _Tp, class _Alloc>
struct __temp_value {
  typedef allocator_traits<_Alloc> _Traits;

  _Alloc& __a_;
  alignas(_Tp) unsigned char __buf_[sizeof(_Tp)];

  template <class... _Args>
  explicit __temp_value(_Alloc& __a, _Args&&... __args) : __a_(__a) {
    _Traits::construct(__a_, __get(), static_cast<_Args&&>(__args)...);
  }

  ~__temp_value() { _Traits::destroy(__a_, __get()); }

  operator _Tp&() { return *__get(); }
  _Tp& get() { return *__get(); }

private:
  _Tp* __get() { return reinterpret_cast<_Tp*>(__buf_); }
};

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_TEMP_VALUE_H
