//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5)
// `libcxx/include/__new/exceptions.h`. The exception types are defined inline
// because cppbolt has no separately linked standard library.

#ifndef _LIBCPP_DETAIL_NEW_EXCEPTIONS_H
#define _LIBCPP_DETAIL_NEW_EXCEPTIONS_H

#include <compat/compiler/compiler.h>
#include <compat/runtime/runtime.h>
#include <exception>

_LIBCPP_BEGIN_NAMESPACE_STD

class bad_alloc : public exception {
public:
  _LIBCPP_HIDE_FROM_ABI bad_alloc() _NOEXCEPT {}
  _LIBCPP_HIDE_FROM_ABI bad_alloc(const bad_alloc&) _NOEXCEPT : exception() {}
  _LIBCPP_HIDE_FROM_ABI bad_alloc& operator=(const bad_alloc&) _NOEXCEPT { return *this; }
  _LIBCPP_HIDE_FROM_ABI virtual ~bad_alloc() _NOEXCEPT {}
  _LIBCPP_HIDE_FROM_ABI virtual const char* what() const _NOEXCEPT { return "std::bad_alloc"; }
};

class bad_array_new_length : public bad_alloc {
public:
  _LIBCPP_HIDE_FROM_ABI bad_array_new_length() _NOEXCEPT {}
  _LIBCPP_HIDE_FROM_ABI bad_array_new_length(const bad_array_new_length&) _NOEXCEPT : bad_alloc() {}
  _LIBCPP_HIDE_FROM_ABI bad_array_new_length& operator=(const bad_array_new_length&) _NOEXCEPT {
    return *this;
  }
  _LIBCPP_HIDE_FROM_ABI virtual ~bad_array_new_length() _NOEXCEPT {}
  _LIBCPP_HIDE_FROM_ABI virtual const char* what() const _NOEXCEPT { return "std::bad_array_new_length"; }
};

#if _LIBCPP_HAS_EXCEPTIONS
_LIBCPP_HIDE_FROM_ABI inline void __throw_bad_alloc() { throw bad_alloc(); }
_LIBCPP_HIDE_FROM_ABI inline void __throw_bad_array_new_length() { throw bad_array_new_length(); }
#else
_LIBCPP_HIDE_FROM_ABI inline void __throw_bad_alloc() { abort(); }
_LIBCPP_HIDE_FROM_ABI inline void __throw_bad_array_new_length() { abort(); }
#endif

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_NEW_EXCEPTIONS_H
