// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5),
// libcxx/include/__memory/uses_allocator.h and
// libcxx/include/__memory/uses_allocator_construction.h.

#ifndef _LIBCPP_DETAIL_MEMORY_USES_ALLOCATOR_H
#define _LIBCPP_DETAIL_MEMORY_USES_ALLOCATOR_H

#include <compat/compiler/compiler.h>
#include <detail/type_traits/integral_constant.h>
#include <detail/type_traits/void_t.h>
#include <new>
#include <type_traits>
#include <utility>

#if _LIBCPP_STD_VER >= 17

_LIBCPP_BEGIN_NAMESPACE_STD

struct _LIBCPP_EXPORTED_FROM_ABI allocator_arg_t {
  explicit constexpr allocator_arg_t() noexcept {}
};

inline constexpr std::allocator_arg_t allocator_arg = std::allocator_arg_t();

template <class _Tp, class = void>
struct __has_allocator_type : false_type {};

template <class _Tp>
struct __has_allocator_type<_Tp, __void_t<typename _Tp::allocator_type> > : true_type {};

template <class _Tp, class _Alloc, bool = __has_allocator_type<_Tp>::value>
struct __uses_allocator
    : public integral_constant<bool, is_convertible<_Alloc, typename _Tp::allocator_type>::value> {};

template <class _Tp, class _Alloc>
struct __uses_allocator<_Tp, _Alloc, false> : public false_type {};

template <class _Tp, class _Alloc>
struct uses_allocator : public __uses_allocator<_Tp, _Alloc> {};

template <class _Tp, class _Alloc>
inline constexpr bool uses_allocator_v = uses_allocator<_Tp, _Alloc>::value;

// C++17 [allocator.uses.construction] selector:
// 0: T(args...)
// 1: T(allocator_arg, alloc, args...)
// 2: T(args..., alloc)
// 3: uses_allocator_v<T, Alloc> is true but neither 1 nor 2 is constructible (ill-formed).
template <class _Tp, class _Alloc, class... _Args>
struct __uses_alloc_ctor_imp {
  typedef typename conditional<
      !uses_allocator<_Tp, _Alloc>::value,
      integral_constant<int, 0>,
      typename conditional<
          is_constructible<_Tp, allocator_arg_t, _Alloc&, _Args...>::value,
          integral_constant<int, 1>,
          typename conditional<
              is_constructible<_Tp, _Args..., _Alloc&>::value,
              integral_constant<int, 2>,
              integral_constant<int, 3> >::type>::type>::type type;
};

template <class _Tp, class _Alloc, class... _Args>
struct __uses_alloc_ctor {
  typedef typename __uses_alloc_ctor_imp<_Tp, _Alloc, _Args...>::type type;
};

template <class _Tp, class _Alloc, class... _Args>
_LIBCPP_HIDE_FROM_ABI void __user_alloc_construct_impl(
    integral_constant<int, 0>, _Tp* __p, const _Alloc&, _Args&&... __args) {
  ::new ((void*)__p) _Tp(static_cast<_Args&&>(__args)...);
}

template <class _Tp, class _Alloc, class... _Args>
_LIBCPP_HIDE_FROM_ABI void __user_alloc_construct_impl(
    integral_constant<int, 1>, _Tp* __p, _Alloc& __a, _Args&&... __args) {
  ::new ((void*)__p) _Tp(allocator_arg, __a, static_cast<_Args&&>(__args)...);
}

template <class _Tp, class _Alloc, class... _Args>
_LIBCPP_HIDE_FROM_ABI void __user_alloc_construct_impl(
    integral_constant<int, 2>, _Tp* __p, _Alloc& __a, _Args&&... __args) {
  ::new ((void*)__p) _Tp(static_cast<_Args&&>(__args)..., __a);
}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_STD_VER >= 17

#endif // _LIBCPP_DETAIL_MEMORY_USES_ALLOCATOR_H
