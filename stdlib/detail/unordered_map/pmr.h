// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5):
// - libcxx/include/__unordered_map/pmr.h

#ifndef _LIBCPP___UNORDERED_MAP_PMR_H
#define _LIBCPP___UNORDERED_MAP_PMR_H

#include <compat/compiler/compiler.h>
#include <memory_resource>

#if !defined(_LIBCPP_HAS_NO_PRAGMA_SYSTEM_HEADER)
#  pragma GCC system_header
#endif

#if _LIBCPP_STD_VER >= 17

_LIBCPP_BEGIN_NAMESPACE_STD

namespace pmr {
template <class _Key, class _Tp, class _Hash = std::hash<_Key>, class _Pred = std::equal_to<_Key>>
using unordered_map =
    std::unordered_map<_Key, _Tp, _Hash, _Pred, polymorphic_allocator<pair<const _Key, _Tp>>>;

template <class _Key, class _Tp, class _Hash = std::hash<_Key>, class _Pred = std::equal_to<_Key>>
using unordered_multimap =
    std::unordered_multimap<_Key, _Tp, _Hash, _Pred, polymorphic_allocator<pair<const _Key, _Tp>>>;
} // namespace pmr

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_STD_VER >= 17

#endif // _LIBCPP___UNORDERED_MAP_PMR_H
