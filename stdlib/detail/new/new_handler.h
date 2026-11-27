//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

#ifndef _LIBCPP_DETAIL_NEW_NEW_HANDLER_H
#define _LIBCPP_DETAIL_NEW_NEW_HANDLER_H

#include <compat/compiler/compiler.h>

_LIBCPP_BEGIN_NAMESPACE_STD

typedef void (*new_handler)();

_LIBCPP_HIDE_FROM_ABI inline new_handler& __new_handler_storage() _NOEXCEPT {
  static new_handler __handler = nullptr;
  return __handler;
}

_LIBCPP_HIDE_FROM_ABI inline new_handler get_new_handler() _NOEXCEPT {
  return __new_handler_storage();
}

_LIBCPP_HIDE_FROM_ABI inline new_handler set_new_handler(new_handler __h) _NOEXCEPT {
  new_handler __old = __new_handler_storage();
  __new_handler_storage() = __h;
  return __old;
}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_NEW_NEW_HANDLER_H
