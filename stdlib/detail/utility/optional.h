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
// `libcxx/include/optional`. Only the subset the node handles need is kept;
// the public <optional> is not provided. Assignment and swap destroy and
// reconstruct, so a non-assignable allocator (polymorphic_allocator) works.

#ifndef _LIBCPP_DETAIL_UTILITY_OPTIONAL_H
#define _LIBCPP_DETAIL_UTILITY_OPTIONAL_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <new>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

struct nullopt_t {
  explicit constexpr nullopt_t(int) _NOEXCEPT {}
};

inline constexpr nullopt_t nullopt = nullopt_t(0);

template <class _Tp>
class __optional {
  bool __engaged_;
  alignas(_Tp) char __buf_[sizeof(_Tp)];

  _Tp* __ptr() _NOEXCEPT {
    return launder(reinterpret_cast<_Tp*>(static_cast<void*>(__buf_)));
  }
  const _Tp* __ptr() const _NOEXCEPT {
    return launder(reinterpret_cast<const _Tp*>(static_cast<const void*>(__buf_)));
  }

  template <class... _Args>
  void __construct(_Args&&... __args) {
    ::new (static_cast<void*>(__buf_)) _Tp(static_cast<_Args&&>(__args)...);
    __engaged_ = true;
  }

 public:
  __optional() _NOEXCEPT : __engaged_(false) {}
  __optional(nullopt_t) _NOEXCEPT : __engaged_(false) {}

  __optional(const _Tp& __v) : __engaged_(false) { __construct(__v); }
  __optional(_Tp&& __v) : __engaged_(false) { __construct(static_cast<_Tp&&>(__v)); }

  __optional(const __optional& __o) : __engaged_(false) {
    if (__o.__engaged_)
      __construct(*__o);
  }

  __optional(__optional&& __o) : __engaged_(false) {
    if (__o.__engaged_) {
      __construct(static_cast<_Tp&&>(*__o));
      __o.reset();
    }
  }

  ~__optional() { reset(); }

  __optional& operator=(nullopt_t) _NOEXCEPT {
    reset();
    return *this;
  }

  // Destroy and reconstruct: the stored type must be constructible but not
  // necessarily assignable.
  __optional& operator=(const _Tp& __v) {
    _Tp __tmp(__v);
    reset();
    __construct(static_cast<_Tp&&>(__tmp));
    return *this;
  }
  __optional& operator=(_Tp&& __v) {
    _Tp __tmp(static_cast<_Tp&&>(__v));
    reset();
    __construct(static_cast<_Tp&&>(__tmp));
    return *this;
  }
  __optional& operator=(const __optional& __o) {
    if (__o.__engaged_)
      *this = *__o;
    else
      reset();
    return *this;
  }
  __optional& operator=(__optional&& __o) {
    if (this != &__o) {
      reset();
      if (__o.__engaged_) {
        __construct(static_cast<_Tp&&>(*__o));
        __o.reset();
      }
    }
    return *this;
  }

  void reset() _NOEXCEPT {
    if (__engaged_) {
      __ptr()->~_Tp();
      __engaged_ = false;
    }
  }

  void swap(__optional& __o) {
    if (__engaged_ && __o.__engaged_) {
      _Tp __tmp(static_cast<_Tp&&>(*__o));
      __o.reset();
      __o.__construct(static_cast<_Tp&&>(*__ptr()));
      reset();
      __construct(static_cast<_Tp&&>(__tmp));
    } else if (__engaged_) {
      __o.__construct(static_cast<_Tp&&>(*__ptr()));
      reset();
    } else if (__o.__engaged_) {
      __construct(static_cast<_Tp&&>(*__o));
      __o.reset();
    }
  }

  explicit operator bool() const _NOEXCEPT { return __engaged_; }
  bool has_value() const _NOEXCEPT { return __engaged_; }

  _Tp& operator*() { return *__ptr(); }
  const _Tp& operator*() const { return *__ptr(); }

  _Tp* operator->() { return __ptr(); }
  const _Tp* operator->() const { return __ptr(); }
};

template <class _Tp>
inline bool operator==(const __optional<_Tp>& __o, nullopt_t) _NOEXCEPT {
  return !__o.has_value();
}

template <class _Tp>
inline bool operator==(nullopt_t, const __optional<_Tp>& __o) _NOEXCEPT {
  return !__o.has_value();
}

template <class _Tp>
inline bool operator!=(const __optional<_Tp>& __o, nullopt_t) _NOEXCEPT {
  return __o.has_value();
}

template <class _Tp>
inline bool operator!=(nullopt_t, const __optional<_Tp>& __o) _NOEXCEPT {
  return __o.has_value();
}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_UTILITY_OPTIONAL_H
