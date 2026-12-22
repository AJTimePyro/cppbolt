//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

#ifndef _MINI_STL_DETAIL_TYPE_TRAITS_COMMON_TYPE_H_
#define _MINI_STL_DETAIL_TYPE_TRAITS_COMMON_TYPE_H_

#include <detail/type_traits/add_reference.h>
#include <detail/type_traits/decay.h>
#include <detail/type_traits/void_t.h>

namespace std {

// <utility> includes this header, so declval is declared locally (with
// add_rvalue_reference, which handles void like std::declval).
template <class _Tp>
typename add_rvalue_reference<_Tp>::type __common_type_declval() noexcept;

template <class... _Tp>
struct common_type;

template <class... _Tp>
using common_type_t = typename common_type<_Tp...>::type;

template <class _Tp, class _Up, class = void>
struct __common_type2_imp {};

template <class _Tp, class _Up>
struct __common_type2_imp<_Tp, _Up,
                          __void_t<decltype(false ? __common_type_declval<_Tp>() : __common_type_declval<_Up>())> > {
    typedef __decay_t<decltype(false ? __common_type_declval<_Tp>()
                                   : __common_type_declval<_Up>())>
        type;
};

template <class _Tp, class _Up>
struct __common_type2 : __common_type2_imp<__decay_t<_Tp>, __decay_t<_Up> > {};

template <class _Tp, class _Up>
struct common_type<_Tp, _Up> : __common_type2<_Tp, _Up> {};

template <class _Tp>
struct common_type<_Tp> : common_type<_Tp, _Tp> {};

template <class _Tp, class _Up, class... _Vp>
struct common_type<_Tp, _Up, _Vp...> : common_type<typename common_type<_Tp, _Up>::type, _Vp...> {};

template <>
struct common_type<> {};

} // namespace std

#endif // _MINI_STL_DETAIL_TYPE_TRAITS_COMMON_TYPE_H_
