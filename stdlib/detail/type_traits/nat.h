//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

#ifndef _LIBCPP_DETAIL_TYPE_TRAITS_NAT_H
#define _LIBCPP_DETAIL_TYPE_TRAITS_NAT_H

#include <compat/compiler/compiler.h>

_LIBCPP_BEGIN_NAMESPACE_STD

struct __nat {
  __nat() = delete;
  __nat(const __nat&) = delete;
  __nat& operator=(const __nat&) = delete;
  ~__nat() = delete;
};

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_TYPE_TRAITS_NAT_H
