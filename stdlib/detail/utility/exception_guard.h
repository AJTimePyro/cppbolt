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
// `libcxx/include/__utility/exception_guard.h`. The C++20 constexpr markers
// and assertion helpers are omitted.

#ifndef _LIBCPP_DETAIL_UTILITY_EXCEPTION_GUARD_H
#define _LIBCPP_DETAIL_UTILITY_EXCEPTION_GUARD_H

#include <compat/compiler/compiler.h>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

// Runs the stored rollback when destroyed unless __complete() was called, so a
// throwing operation leaves no partially built state behind.
template <class _Rollback>
struct __exception_guard_exceptions {
  __exception_guard_exceptions() = delete;

  explicit __exception_guard_exceptions(_Rollback __rollback)
      : __rollback_(static_cast<_Rollback&&>(__rollback)), __completed_(false) {}

  __exception_guard_exceptions(__exception_guard_exceptions&& __other)
      : __rollback_(static_cast<_Rollback&&>(__other.__rollback_)), __completed_(__other.__completed_) {
    __other.__completed_ = true;
  }

  __exception_guard_exceptions(__exception_guard_exceptions const&) = delete;
  __exception_guard_exceptions& operator=(__exception_guard_exceptions const&) = delete;
  __exception_guard_exceptions& operator=(__exception_guard_exceptions&&) = delete;

  void __complete() noexcept { __completed_ = true; }

  ~__exception_guard_exceptions() {
    if (!__completed_)
      __rollback_();
  }

private:
  _Rollback __rollback_;
  bool __completed_;
};

template <class _Rollback>
struct __exception_guard_noexceptions {
  __exception_guard_noexceptions() = delete;
  explicit __exception_guard_noexceptions(_Rollback) {}

  __exception_guard_noexceptions(__exception_guard_noexceptions&& __other)
      : __completed_(__other.__completed_) {
    __other.__completed_ = true;
  }

  __exception_guard_noexceptions(__exception_guard_noexceptions const&) = delete;
  __exception_guard_noexceptions& operator=(__exception_guard_noexceptions const&) = delete;
  __exception_guard_noexceptions& operator=(__exception_guard_noexceptions&&) = delete;

  void __complete() noexcept { __completed_ = true; }

  ~__exception_guard_noexceptions() {}

private:
  bool __completed_ = false;
};

#if !_LIBCPP_HAS_EXCEPTIONS
template <class _Rollback>
using __exception_guard = __exception_guard_noexceptions<_Rollback>;
#else
template <class _Rollback>
using __exception_guard = __exception_guard_exceptions<_Rollback>;
#endif

template <class _Rollback>
inline __exception_guard<_Rollback> __make_exception_guard(_Rollback __rollback) {
  return __exception_guard<_Rollback>(static_cast<_Rollback&&>(__rollback));
}

// Unconditional scope guard from `__utility/scope_guard.h`: runs the stored
// callable on every exit path, used where upstream ran cleanup after a block.
template <class _Func>
class __scope_guard {
  _Func __func_;

public:
  explicit __scope_guard(_Func __func) : __func_(std::move(__func)) {}
  ~__scope_guard() { __func_(); }

  __scope_guard(const __scope_guard&)            = delete;
  __scope_guard& operator=(const __scope_guard&) = delete;
  __scope_guard& operator=(__scope_guard&&)      = delete;
  __scope_guard(__scope_guard&&)                 = delete;
};

template <class _Func>
__scope_guard<_Func> __make_scope_guard(_Func __func) {
  return __scope_guard<_Func>(std::move(__func));
}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_UTILITY_EXCEPTION_GUARD_H
