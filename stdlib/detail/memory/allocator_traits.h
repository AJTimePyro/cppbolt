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
// `libcxx/include/__memory/allocator_traits.h`. The C++17 interface is kept:
// optional member detection, fallback types, rebinding, allocation with hints,
// custom construct/destroy dispatch, max_size and SOCCC. `<limits>` is absent
// from cppbolt, so the max_size fallback uses the width of size_type directly.
// `reference` / `const_reference` are retained from the former cppbolt shim
// because vector consumes them.

#ifndef _LIBCPP_DETAIL_MEMORY_ALLOCATOR_TRAITS_H
#define _LIBCPP_DETAIL_MEMORY_ALLOCATOR_TRAITS_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/memory/fwd.h>
#include <detail/memory/construct_at.h>
#include <detail/memory/pointer_traits.h>
#include <detail/type_traits/conditional.h>
#include <detail/type_traits/detected_or.h>
#include <detail/type_traits/enable_if.h>
#include <detail/type_traits/is_empty.h>
#include <detail/type_traits/is_same.h>
#include <detail/type_traits/make_unsigned.h>
#include <detail/type_traits/remove_reference.h>
#include <detail/type_traits/void_t.h>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Tp>
using __pointer_member _LIBCPP_NODEBUG = typename _Tp::pointer;

template <class _Tp, class _Alloc>
using __pointer _LIBCPP_NODEBUG = __detected_or_t<_Tp*, __pointer_member, __libcpp_remove_reference_t<_Alloc> >;

template <class _Alloc, template <class> class _Alias, class _Ptr, class _Tp, class = void>
struct __rebind_or_alias_pointer {
  using type _LIBCPP_NODEBUG = typename pointer_traits<_Ptr>::template rebind<_Tp>;
};

template <class _Ptr, class _Alloc, class _Tp, template <class> class _Alias>
struct __rebind_or_alias_pointer<_Alloc, _Alias, _Ptr, _Tp, __void_t<_Alias<_Alloc> > > {
  using type _LIBCPP_NODEBUG = _Alias<_Alloc>;
};

template <class _Alloc>
using __const_pointer_member _LIBCPP_NODEBUG = typename _Alloc::const_pointer;

template <class _Tp, class _Ptr, class _Alloc>
using __const_pointer_t _LIBCPP_NODEBUG =
    typename __rebind_or_alias_pointer<_Alloc, __const_pointer_member, _Ptr, const _Tp>::type;

template <class _Alloc>
using __reference_member _LIBCPP_NODEBUG = typename _Alloc::reference;

template <class _Tp, class _Alloc>
using __reference _LIBCPP_NODEBUG = __detected_or_t<_Tp&, __reference_member, _Alloc>;

template <class _Alloc>
using __const_reference_member _LIBCPP_NODEBUG = typename _Alloc::const_reference;

template <class _Tp, class _Alloc>
using __const_reference _LIBCPP_NODEBUG = __detected_or_t<const _Tp&, __const_reference_member, _Alloc>;

template <class _Alloc>
using __void_pointer_member _LIBCPP_NODEBUG = typename _Alloc::void_pointer;

template <class _Ptr, class _Alloc>
using __void_pointer_t _LIBCPP_NODEBUG =
    typename __rebind_or_alias_pointer<_Alloc, __void_pointer_member, _Ptr, void>::type;

template <class _Alloc>
using __const_void_pointer_member _LIBCPP_NODEBUG = typename _Alloc::const_void_pointer;

template <class _Ptr, class _Alloc>
using __const_void_pointer_t _LIBCPP_NODEBUG =
    typename __rebind_or_alias_pointer<_Alloc, __const_void_pointer_member, _Ptr, const void>::type;

template <class _Tp>
using __size_type_member _LIBCPP_NODEBUG = typename _Tp::size_type;

template <class _Alloc, class _DiffType>
using __size_type _LIBCPP_NODEBUG = __detected_or_t<__make_unsigned_t<_DiffType>, __size_type_member, _Alloc>;

template <class _Alloc, class _Ptr, class = void>
struct __alloc_traits_difference_type {
  using type _LIBCPP_NODEBUG = typename pointer_traits<_Ptr>::difference_type;
};

template <class _Alloc, class _Ptr>
struct __alloc_traits_difference_type<_Alloc, _Ptr, __void_t<typename _Alloc::difference_type> > {
  using type _LIBCPP_NODEBUG = typename _Alloc::difference_type;
};

template <class _Tp>
using __propagate_on_container_copy_assignment_member _LIBCPP_NODEBUG =
    typename _Tp::propagate_on_container_copy_assignment;

template <class _Alloc>
using __propagate_on_container_copy_assignment _LIBCPP_NODEBUG =
    __detected_or_t<false_type, __propagate_on_container_copy_assignment_member, _Alloc>;

template <class _Tp>
using __propagate_on_container_move_assignment_member _LIBCPP_NODEBUG =
    typename _Tp::propagate_on_container_move_assignment;

template <class _Alloc>
using __propagate_on_container_move_assignment _LIBCPP_NODEBUG =
    __detected_or_t<false_type, __propagate_on_container_move_assignment_member, _Alloc>;

template <class _Tp>
using __propagate_on_container_swap_member _LIBCPP_NODEBUG = typename _Tp::propagate_on_container_swap;

template <class _Alloc>
using __propagate_on_container_swap _LIBCPP_NODEBUG =
    __detected_or_t<false_type, __propagate_on_container_swap_member, _Alloc>;

template <class _Tp>
using __is_always_equal_member _LIBCPP_NODEBUG = typename _Tp::is_always_equal;

// Upstream uses `typename is_empty<_Alloc>::type`; cppbolt's `is_empty` is
// not derived from integral_constant, so select the canonical type directly.
template <class _Alloc>
using __is_always_equal _LIBCPP_NODEBUG =
    __detected_or_t<typename conditional<is_empty<_Alloc>::value, true_type, false_type>::type,
                    __is_always_equal_member, _Alloc>;

template <class _Tp, class _Up, class = void>
inline const bool __has_rebind_other_v = false;
template <class _Tp, class _Up>
inline const bool __has_rebind_other_v<_Tp, _Up, __void_t<typename _Tp::template rebind<_Up>::other> > = true;

template <class _Tp, class _Up, bool = __has_rebind_other_v<_Tp, _Up> >
struct __allocator_traits_rebind {
  using type _LIBCPP_NODEBUG = typename _Tp::template rebind<_Up>::other;
};

template <template <class, class...> class _Alloc, class _Tp, class... _Args, class _Up>
struct __allocator_traits_rebind<_Alloc<_Tp, _Args...>, _Up, false> {
  using type _LIBCPP_NODEBUG = _Alloc<_Up, _Args...>;
};

template <class _Alloc, class _Tp>
using __allocator_traits_rebind_t _LIBCPP_NODEBUG = typename __allocator_traits_rebind<_Alloc, _Tp>::type;

template <class _Alloc, class _SizeType, class _ConstVoidPtr, class = void>
inline const bool __has_allocate_hint_v = false;

template <class _Alloc, class _SizeType, class _ConstVoidPtr>
inline const bool __has_allocate_hint_v<
    _Alloc,
    _SizeType,
    _ConstVoidPtr,
    decltype((void)std::declval<_Alloc>().allocate(std::declval<_SizeType>(), std::declval<_ConstVoidPtr>()))> = true;

template <class, class _Alloc, class... _Args>
inline const bool __has_construct_impl = false;

template <class _Alloc, class... _Args>
inline const bool
    __has_construct_impl<decltype((void)std::declval<_Alloc>().construct(std::declval<_Args>()...)), _Alloc, _Args...> =
        true;

template <class _Alloc, class... _Args>
inline const bool __has_construct_v = __has_construct_impl<void, _Alloc, _Args...>;

template <class _Alloc, class _Pointer, class = void>
inline const bool __has_destroy_v = false;

template <class _Alloc, class _Pointer>
inline const bool __has_destroy_v<_Alloc, _Pointer, decltype((void)std::declval<_Alloc>().destroy(std::declval<_Pointer>()))> =
    true;

template <class _Alloc, class = void>
inline const bool __has_max_size_v = false;

template <class _Alloc>
inline const bool __has_max_size_v<_Alloc, decltype((void)std::declval<_Alloc&>().max_size())> = true;

template <class _Alloc, class = void>
inline const bool __has_select_on_container_copy_construction_v = false;

template <class _Alloc>
inline const bool __has_select_on_container_copy_construction_v<
    _Alloc,
    decltype((void)std::declval<const _Alloc&>().select_on_container_copy_construction())> = true;

// cppbolt cannot expand a parameter pack directly inside a dependent
// variable-template argument; the class-template wrappers keep the detection
// in a form it substitutes correctly.
template <class _Alloc, class _Tp, class... _Args>
struct __has_construct_for {
  static const bool value = __has_construct_v<_Alloc, _Tp*, _Args...>;
};

template <class _Alloc, class _Tp>
struct __has_destroy_for {
  static const bool value = __has_destroy_v<_Alloc, _Tp*>;
};

template <class>
struct allocator_traits;

template <class _Alloc>
struct __allocator_traits_base {
  using allocator_type = _Alloc;
  using value_type = typename allocator_type::value_type;
  using pointer = __pointer<value_type, allocator_type>;
  using const_pointer = __const_pointer_t<value_type, pointer, allocator_type>;
  using reference = __reference<value_type, allocator_type>;
  using const_reference = __const_reference<value_type, allocator_type>;
  using void_pointer = __void_pointer_t<pointer, allocator_type>;
  using const_void_pointer = __const_void_pointer_t<pointer, allocator_type>;
  using difference_type = typename __alloc_traits_difference_type<allocator_type, pointer>::type;
  using size_type = __size_type<allocator_type, difference_type>;
  using propagate_on_container_copy_assignment = __propagate_on_container_copy_assignment<allocator_type>;
  using propagate_on_container_move_assignment = __propagate_on_container_move_assignment<allocator_type>;
  using propagate_on_container_swap = __propagate_on_container_swap<allocator_type>;
  using is_always_equal = __is_always_equal<allocator_type>;

  template <class _Tp>
  using rebind_alloc = __allocator_traits_rebind_t<allocator_type, _Tp>;
  template <class _Tp>
  using rebind_traits = allocator_traits<rebind_alloc<_Tp> >;
};

template <class _Tp>
struct __allocator_traits_base<allocator<_Tp> > {
  using allocator_type = allocator<_Tp>;
  using value_type = _Tp;
  using pointer = _Tp*;
  using const_pointer = const _Tp*;
  using reference = _Tp&;
  using const_reference = const _Tp&;
  using void_pointer = void*;
  using const_void_pointer = const void*;
  using difference_type = ptrdiff_t;
  using size_type = size_t;
  using propagate_on_container_copy_assignment = false_type;
  using propagate_on_container_move_assignment = true_type;
  using propagate_on_container_swap = false_type;
  using is_always_equal = true_type;

  template <class _Up>
  using rebind_alloc = allocator<_Up>;
  template <class _Up>
  using rebind_traits = allocator_traits<allocator<_Up> >;
};

template <class _Alloc>
struct allocator_traits : __allocator_traits_base<_Alloc> {
  using __base = __allocator_traits_base<_Alloc>;

  using allocator_type = typename __base::allocator_type;
  using value_type = typename __base::value_type;
  using pointer = typename __base::pointer;
  using const_pointer = typename __base::const_pointer;
  using reference = typename __base::reference;
  using const_reference = typename __base::const_reference;
  using void_pointer = typename __base::void_pointer;
  using const_void_pointer = typename __base::const_void_pointer;
  using difference_type = typename __base::difference_type;
  using size_type = typename __base::size_type;
  using propagate_on_container_copy_assignment = typename __base::propagate_on_container_copy_assignment;
  using propagate_on_container_move_assignment = typename __base::propagate_on_container_move_assignment;
  using propagate_on_container_swap = typename __base::propagate_on_container_swap;
  using is_always_equal = typename __base::is_always_equal;

  // cppbolt cannot reach an alias template through a derived name.
  template <class _Tp>
  using rebind_alloc = typename __base::template rebind_alloc<_Tp>;
  template <class _Tp>
  using rebind_traits = typename __base::template rebind_traits<_Tp>;

  static pointer allocate(allocator_type& __a, size_type __n) {
    return __a.allocate(__n);
  }

  template <class _Ap = _Alloc, __enable_if_t<__has_allocate_hint_v<_Ap, size_type, const_void_pointer>, int> = 0>
  static pointer allocate(allocator_type& __a, size_type __n, const_void_pointer __hint) {
    return __a.allocate(__n, __hint);
  }

  template <class _Ap = _Alloc, __enable_if_t<!__has_allocate_hint_v<_Ap, size_type, const_void_pointer>, int> = 0>
  static pointer allocate(allocator_type& __a, size_type __n, const_void_pointer) {
    return __a.allocate(__n);
  }

  static void deallocate(allocator_type& __a, pointer __p, size_type __n) _NOEXCEPT {
    __a.deallocate(__p, __n);
  }

  template <class _Tp, class... _Args, __enable_if_t<__has_construct_for<allocator_type, _Tp, _Args...>::value, int> = 0>
  static void construct(allocator_type& __a, _Tp* __p, _Args&&... __args) {
    __a.construct(__p, static_cast<_Args&&>(__args)...);
  }

  template <class _Tp, class... _Args, __enable_if_t<!__has_construct_for<allocator_type, _Tp, _Args...>::value, int> = 0>
  static void construct(allocator_type&, _Tp* __p, _Args&&... __args) {
    std::__construct_at(__p, static_cast<_Args&&>(__args)...);
  }

  template <class _Tp, __enable_if_t<__has_destroy_for<allocator_type, _Tp>::value, int> = 0>
  static void destroy(allocator_type& __a, _Tp* __p) {
    __a.destroy(__p);
  }

  template <class _Tp, __enable_if_t<!__has_destroy_for<allocator_type, _Tp>::value, int> = 0>
  static void destroy(allocator_type&, _Tp* __p) {
    std::__destroy_at(__p);
  }

  template <class _Ap = _Alloc, __enable_if_t<__has_max_size_v<const _Ap>, int> = 0>
  static size_type max_size(const allocator_type& __a) _NOEXCEPT {
    return __a.max_size();
  }

  template <class _Ap = _Alloc, __enable_if_t<!__has_max_size_v<const _Ap>, int> = 0>
  static size_type max_size(const allocator_type&) _NOEXCEPT {
    return size_type(-1) / sizeof(value_type);
  }

  template <class _Ap = _Alloc,
            __enable_if_t<__has_select_on_container_copy_construction_v<const _Ap>, int> = 0>
  static allocator_type select_on_container_copy_construction(const allocator_type& __a) {
    return __a.select_on_container_copy_construction();
  }

  template <class _Ap = _Alloc,
            __enable_if_t<!__has_select_on_container_copy_construction_v<const _Ap>, int> = 0>
  static allocator_type select_on_container_copy_construction(const allocator_type& __a) {
    return __a;
  }
};

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_ALLOCATOR_TRAITS_H
