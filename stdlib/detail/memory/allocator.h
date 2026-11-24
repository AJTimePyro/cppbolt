// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5) `libcxx/include/__memory/allocator.h`
// and `libcxx/include/__memory/allocator_traits.h`. cppbolt cannot express fancy
// pointers, the `void` allocator, or detection of optional members. Custom
// allocators must provide the member typedefs, `allocate`, `deallocate`, and
// `max_size`.
//
//===----------------------------------------------------------------------===//

#ifndef _LIBCPP_DETAIL_MEMORY_ALLOCATOR_H
#define _LIBCPP_DETAIL_MEMORY_ALLOCATOR_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <stdlib.h>
#include <new>
#include <type_traits>
#include <utility>
#include <detail/memory/destroy_at.h>

#if _LIBCPP_HAS_EXCEPTIONS
#include <stdexcept>
#endif

_LIBCPP_BEGIN_NAMESPACE_STD

#if _LIBCPP_HAS_EXCEPTIONS
inline void __throw_length_error_for_allocate() { throw length_error("std::allocator"); }
#else
inline void __throw_length_error_for_allocate() { abort(); }
#endif

template <class _Tp>
class allocator {
public:
  typedef _Tp value_type;
  typedef size_t size_type;
  typedef ptrdiff_t difference_type;
  typedef _Tp* pointer;
  typedef const _Tp* const_pointer;
  typedef _Tp& reference;
  typedef const _Tp& const_reference;

  typedef true_type propagate_on_container_move_assignment;
  typedef true_type propagate_on_container_copy_assignment;
  typedef true_type propagate_on_container_swap;
  typedef true_type is_always_equal;

  template <class _Up> struct rebind { typedef allocator<_Up> other; };

  _LIBCPP_HIDE_FROM_ABI allocator() _NOEXCEPT {}
  _LIBCPP_HIDE_FROM_ABI allocator(const allocator&) _NOEXCEPT {}
  template <class _Up> _LIBCPP_HIDE_FROM_ABI allocator(const allocator<_Up>&) _NOEXCEPT {}

  _LIBCPP_HIDE_FROM_ABI pointer allocate(size_type __n) {
    if (alignof(value_type) <= 8)
      return this->__allocate_plain(__n);
    // The wasm malloc only guarantees eight-byte alignment. Keep the raw
    // pointer directly before the aligned payload for deallocate.
    const size_type __align = alignof(value_type);
    void* __raw = malloc(__n * sizeof(value_type) + __align - 1 + sizeof(void*));
    if (__raw == nullptr)
      __throw_length_error_for_allocate();
    unsigned long __aligned =
        ((unsigned long)__raw + sizeof(void*) + __align - 1) & ~(unsigned long)(__align - 1);
    *(unsigned long*)(__aligned - sizeof(void*)) = (unsigned long)__raw;
    return reinterpret_cast<pointer>(__aligned);
  }
  _LIBCPP_HIDE_FROM_ABI void deallocate(pointer __p, size_type) _NOEXCEPT {
    if (alignof(value_type) <= 8) {
      free(__p);
      return;
    }
    free((void*)*(unsigned long*)((unsigned long)__p - sizeof(void*)));
  }

private:
  _LIBCPP_HIDE_FROM_ABI pointer __allocate_plain(size_type __n) {
    pointer __p = static_cast<pointer>(malloc(__n * sizeof(value_type)));
    // wasm malloc returns null when memory.grow fails.
    if (__p == nullptr)
      __throw_length_error_for_allocate();
    return __p;
  }

public:
  _LIBCPP_HIDE_FROM_ABI size_type max_size() const _NOEXCEPT {
    size_type __m = 0;
    --__m;
    return __m / sizeof(value_type);
  }
};

template <class _Tp, class _Up>
_LIBCPP_HIDE_FROM_ABI bool operator==(const allocator<_Tp>&, const allocator<_Up>&) _NOEXCEPT {
  return true;
}
template <class _Tp, class _Up>
_LIBCPP_HIDE_FROM_ABI bool operator!=(const allocator<_Tp>&, const allocator<_Up>&) _NOEXCEPT {
  return false;
}

template <class _Tp>
_LIBCPP_HIDE_FROM_ABI _Tp* addressof(_Tp& __v) _NOEXCEPT {
  return &__v;
}

template <class _Tp, class... _Args>
_LIBCPP_HIDE_FROM_ABI _Tp* construct_at(_Tp* __p, _Args&&... __args) {
  return new ((void*)__p) _Tp(static_cast<_Args&&>(__args)...);
}

#define __CPPbolt_ALLOC_MEMBER_TRAIT(name, member, fallback)                                    \
  template <class _Alloc, class = void>                                                          \
  struct __alloc_##name {                                                                         \
    typedef fallback type;                                                                         \
  };                                                                                              \
  template <class _Alloc>                                                                         \
  struct __alloc_##name<_Alloc, void_t<typename _Alloc::member>> {                               \
    typedef typename _Alloc::member type;                                                          \
  };

__CPPbolt_ALLOC_MEMBER_TRAIT(pointer, pointer, typename _Alloc::value_type*)
__CPPbolt_ALLOC_MEMBER_TRAIT(const_pointer, const_pointer, const typename _Alloc::value_type*)
__CPPbolt_ALLOC_MEMBER_TRAIT(reference, reference, typename _Alloc::value_type&)
__CPPbolt_ALLOC_MEMBER_TRAIT(const_reference, const_reference, const typename _Alloc::value_type&)
__CPPbolt_ALLOC_MEMBER_TRAIT(size_type, size_type, size_t)
__CPPbolt_ALLOC_MEMBER_TRAIT(difference_type, difference_type, ptrdiff_t)
__CPPbolt_ALLOC_MEMBER_TRAIT(pocca, propagate_on_container_copy_assignment, false_type)
__CPPbolt_ALLOC_MEMBER_TRAIT(pocma, propagate_on_container_move_assignment, false_type)
__CPPbolt_ALLOC_MEMBER_TRAIT(pocs, propagate_on_container_swap, false_type)
__CPPbolt_ALLOC_MEMBER_TRAIT(always_equal, is_always_equal, false_type)

#undef __CPPbolt_ALLOC_MEMBER_TRAIT

template <class _Alloc, class = void>
struct __alloc_has_soccc : false_type {};
template <class _Alloc>
struct __alloc_has_soccc<
    _Alloc,
    void_t<decltype(std::declval<const _Alloc&>().select_on_container_copy_construction())>>
    : true_type {};

template <class _Alloc>
_LIBCPP_HIDE_FROM_ABI _Alloc __alloc_select_copy(const _Alloc& __a, false_type) {
  return __a;
}
template <class _Alloc>
_LIBCPP_HIDE_FROM_ABI _Alloc __alloc_select_copy(const _Alloc& __a, true_type) {
  return __a.select_on_container_copy_construction();
}

template <class _Alloc>
struct allocator_traits {
  typedef _Alloc allocator_type;
  typedef typename allocator_type::value_type value_type;
  typedef typename __alloc_size_type<allocator_type>::type size_type;
  typedef typename __alloc_difference_type<allocator_type>::type difference_type;
  typedef typename __alloc_pointer<allocator_type>::type pointer;
  typedef typename __alloc_const_pointer<allocator_type>::type const_pointer;
  typedef typename __alloc_reference<allocator_type>::type reference;
  typedef typename __alloc_const_reference<allocator_type>::type const_reference;
  typedef typename __alloc_pocca<allocator_type>::type propagate_on_container_copy_assignment;
  typedef typename __alloc_pocma<allocator_type>::type propagate_on_container_move_assignment;
  typedef typename __alloc_pocs<allocator_type>::type propagate_on_container_swap;
  typedef typename __alloc_always_equal<allocator_type>::type is_always_equal;

  static _LIBCPP_HIDE_FROM_ABI pointer allocate(allocator_type& __a, size_type __n) {
    return __a.allocate(__n);
  }
  static _LIBCPP_HIDE_FROM_ABI void deallocate(allocator_type& __a, pointer __p, size_type __n) {
    __a.deallocate(__p, __n);
  }
  static _LIBCPP_HIDE_FROM_ABI size_type max_size(const allocator_type& __a) _NOEXCEPT {
    return __a.max_size();
  }
  static _LIBCPP_HIDE_FROM_ABI allocator_type select_on_container_copy_construction(
      const allocator_type& __a) {
    return __alloc_select_copy(__a, __alloc_has_soccc<allocator_type>());
  }
  template <class _Tp, class... _Args>
  static _LIBCPP_HIDE_FROM_ABI void construct(allocator_type&, _Tp* __p, _Args&&... __args) {
    std::construct_at(__p, static_cast<_Args&&>(__args)...);
  }
  template <class _Tp>
  static _LIBCPP_HIDE_FROM_ABI void destroy(allocator_type&, _Tp* __p) {
    std::destroy_at(__p);
  }
};

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_ALLOCATOR_H
