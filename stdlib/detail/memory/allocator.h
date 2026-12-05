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
// `libcxx/include/__memory/allocator.h`. The C++17 members are retained,
// including `allocator<void>` and the deprecated address/construct/destroy
// interface. Constant-evaluation allocation is not available in cppbolt, so
// every allocation goes through the global replaceable functions.

#ifndef _LIBCPP_DETAIL_MEMORY_ALLOCATOR_H
#define _LIBCPP_DETAIL_MEMORY_ALLOCATOR_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/memory/addressof.h>
#include <detail/memory/allocator_traits.h>
#include <detail/memory/construct_at.h>
#include <detail/new/exceptions.h>
#include <detail/type_traits/is_const.h>
#include <detail/type_traits/is_same.h>
#include <detail/type_traits/is_void.h>
#include <new>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

template <>
class allocator<void> {
public:
  typedef void* pointer;
  typedef const void* const_pointer;
  typedef void value_type;

  template <class _Up>
  struct rebind {
    typedef allocator<_Up> other;
  };
};

template <class _Tp>
class allocator {
  static_assert(!is_const<_Tp>::value, "std::allocator does not support const types");

public:
  typedef size_t size_type;
  typedef ptrdiff_t difference_type;
  typedef _Tp value_type;
  typedef true_type propagate_on_container_move_assignment;
  typedef true_type is_always_equal;

  typedef _Tp* pointer;
  typedef const _Tp* const_pointer;
  typedef _Tp& reference;
  typedef const _Tp& const_reference;

  template <class _Up>
  struct rebind {
    typedef allocator<_Up> other;
  };

  _LIBCPP_HIDE_FROM_ABI allocator() _NOEXCEPT {}
  _LIBCPP_HIDE_FROM_ABI allocator(const allocator&) _NOEXCEPT {}
  template <class _Up>
  _LIBCPP_HIDE_FROM_ABI allocator(const allocator<_Up>&) _NOEXCEPT {}

  _LIBCPP_HIDE_FROM_ABI pointer allocate(size_type __n) {
    if (__n > this->max_size())
      std::__throw_bad_array_new_length();
    size_type __bytes = __n * sizeof(_Tp);
    void* __p;
    if (alignof(_Tp) > alignof(__cppbolt_max_align_t))
      __p = operator new(__bytes, static_cast<align_val_t>(alignof(_Tp)));
    else
      __p = operator new(__bytes);
    if (__p == nullptr)
      std::__throw_bad_alloc();
    return static_cast<pointer>(__p);
  }

  _LIBCPP_HIDE_FROM_ABI pointer allocate(size_type __n, const void*) {
    return allocate(__n);
  }

  _LIBCPP_HIDE_FROM_ABI void deallocate(pointer __p, size_type) _NOEXCEPT {
    if (alignof(_Tp) > alignof(__cppbolt_max_align_t))
      operator delete(static_cast<void*>(__p), static_cast<align_val_t>(alignof(_Tp)));
    else
      operator delete(static_cast<void*>(__p));
  }

  _LIBCPP_HIDE_FROM_ABI pointer address(reference __x) const _NOEXCEPT {
    return std::addressof(__x);
  }
  _LIBCPP_HIDE_FROM_ABI const_pointer address(const_reference __x) const _NOEXCEPT {
    return std::addressof(__x);
  }

  _LIBCPP_HIDE_FROM_ABI size_type max_size() const _NOEXCEPT {
    return size_type(~0) / sizeof(_Tp);
  }

  template <class _Up, class... _Args>
  _LIBCPP_HIDE_FROM_ABI void construct(_Up* __p, _Args&&... __args) {
    std::__construct_at(__p, static_cast<_Args&&>(__args)...);
  }

  _LIBCPP_HIDE_FROM_ABI void destroy(pointer __p) {
    std::__destroy_at(__p);
  }
};

template <class _Tp, class _Up>
inline _LIBCPP_HIDE_FROM_ABI bool operator==(const allocator<_Tp>&, const allocator<_Up>&) _NOEXCEPT {
  return true;
}

template <class _Tp, class _Up>
inline _LIBCPP_HIDE_FROM_ABI bool operator!=(const allocator<_Tp>&, const allocator<_Up>&) _NOEXCEPT {
  return false;
}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_ALLOCATOR_H
