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
// `libcxx/include/__memory/pointer_traits.h`. The C++17 interface is kept:
// element type detection, difference type fallback, explicit and implicit
// rebinding, pointer_to, and the raw-pointer specialization. The C++20
// `to_address` helpers and C++23 facilities are outside this target.

#ifndef _LIBCPP_DETAIL_MEMORY_POINTER_TRAITS_H
#define _LIBCPP_DETAIL_MEMORY_POINTER_TRAITS_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/memory/addressof.h>
#include <detail/type_traits/conditional.h>
#include <detail/type_traits/detected_or.h>
#include <detail/type_traits/enable_if.h>
#include <detail/type_traits/integral_constant.h>
#include <detail/type_traits/is_same.h>
#include <detail/type_traits/is_void.h>
#include <detail/type_traits/nat.h>
#include <detail/type_traits/void_t.h>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Ptr>
struct __pointer_traits_element_type_impl {};

template <template <class, class...> class _Sp, class _Tp, class... _Args>
struct __pointer_traits_element_type_impl<_Sp<_Tp, _Args...> > {
  using type _LIBCPP_NODEBUG = _Tp;
};

template <class _Ptr, class = void>
struct __pointer_traits_element_type : __pointer_traits_element_type_impl<_Ptr> {};

template <class _Ptr>
struct __pointer_traits_element_type<_Ptr, __void_t<typename _Ptr::element_type> > {
  using type _LIBCPP_NODEBUG = typename _Ptr::element_type;
};

template <class _Tp, class _Up>
struct __pointer_traits_rebind_impl {
  static_assert(!is_same<_Tp, _Tp>::value, "Cannot rebind pointer; add a rebind member to your pointer");
};

template <template <class, class...> class _Sp, class _Tp, class... _Args, class _Up>
struct __pointer_traits_rebind_impl<_Sp<_Tp, _Args...>, _Up> {
  using type _LIBCPP_NODEBUG = _Sp<_Up, _Args...>;
};

template <class _Tp, class _Up, class = void>
struct __pointer_traits_rebind : __pointer_traits_rebind_impl<_Tp, _Up> {};

template <class _Tp, class _Up>
struct __pointer_traits_rebind<_Tp, _Up, __void_t<typename _Tp::template rebind<_Up> > > {
  using type _LIBCPP_NODEBUG = typename _Tp::template rebind<_Up>;
};

template <class _Tp>
using __difference_type_member _LIBCPP_NODEBUG = typename _Tp::difference_type;

template <class _Ptr, class = void>
struct __pointer_traits_impl {};

template <class _Ptr>
struct __pointer_traits_impl<_Ptr, __void_t<typename __pointer_traits_element_type<_Ptr>::type> > {
  typedef _Ptr pointer;
  typedef typename __pointer_traits_element_type<pointer>::type element_type;
  using difference_type = __detected_or_t<ptrdiff_t, __difference_type_member, pointer>;

  template <class _Up>
  using rebind = typename __pointer_traits_rebind<pointer, _Up>::type;

public:
  _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 static pointer
  pointer_to(__conditional_t<is_void<element_type>::value, __nat, element_type>& __r) {
    return pointer::pointer_to(__r);
  }
};

// cppbolt adaptation: an alias template inherited from a base class is not
// reachable through the derived name, so forward `rebind` here.
template <class _Ptr>
struct pointer_traits : __pointer_traits_impl<_Ptr> {
  template <class _Up>
  using rebind = typename __pointer_traits_impl<_Ptr>::template rebind<_Up>;
};

template <class _Tp>
struct pointer_traits<_Tp*> {
  typedef _Tp* pointer;
  typedef _Tp element_type;
  typedef ptrdiff_t difference_type;

  template <class _Up>
  using rebind = _Up*;

public:
  _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 static pointer
  pointer_to(__conditional_t<is_void<element_type>::value, __nat, element_type>& __r) _NOEXCEPT {
    return std::addressof(__r);
  }
};

template <class _From, class _To>
using __rebind_pointer_t _LIBCPP_NODEBUG = typename pointer_traits<_From>::template rebind<_To>;

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_MEMORY_POINTER_TRAITS_H
