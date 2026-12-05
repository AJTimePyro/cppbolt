//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

#ifndef _LIBCPP_DETAIL_NEW_ALIGN_VAL_T_H
#define _LIBCPP_DETAIL_NEW_ALIGN_VAL_T_H

#include <compat/compiler/compiler.h>
#include <cstddef>

_LIBCPP_BEGIN_NAMESPACE_STD

// The embedded <cstddef> has no max_align_t; malloc guarantees eight bytes
// on the wasm32 target.
struct __cppbolt_max_align_t { long long x; double y; };

enum class align_val_t : size_t {};

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_NEW_ALIGN_VAL_T_H
