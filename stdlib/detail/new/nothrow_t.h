//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

#ifndef _LIBCPP_DETAIL_NEW_NOTHROW_T_H
#define _LIBCPP_DETAIL_NEW_NOTHROW_T_H

#include <compat/compiler/compiler.h>

_LIBCPP_BEGIN_NAMESPACE_STD

struct nothrow_t {
  explicit nothrow_t() {}
};
static const nothrow_t nothrow = nothrow_t();

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_NEW_NOTHROW_T_H
