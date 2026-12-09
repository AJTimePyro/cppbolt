//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5)
// `libcxx/include/__type_traits/is_allocator.h`.

#ifndef _MINI_STL_DETAIL_TYPE_TRAITS_IS_ALLOCATOR_H_
#define _MINI_STL_DETAIL_TYPE_TRAITS_IS_ALLOCATOR_H_

#include <cstddef>
#include <detail/type_traits/void_t.h>
#include <utility>

namespace std {

template <class _Alloc, class = void, class = void>
inline const bool __is_allocator_v = false;

template <class _Alloc>
inline const bool __is_allocator_v<_Alloc,
                                   __void_t<typename _Alloc::value_type>,
                                   __void_t<decltype(std::declval<_Alloc&>().allocate(size_t()))> > = true;

} // namespace std

#endif // _MINI_STL_DETAIL_TYPE_TRAITS_IS_ALLOCATOR_H_
