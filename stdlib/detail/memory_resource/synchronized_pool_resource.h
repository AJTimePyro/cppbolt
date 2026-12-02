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
// - libcxx/include/__memory_resource/synchronized_pool_resource.h
// - libcxx/src/memory_resource.cpp (do_is_equal)
//
// cppbolt adaptations:
// - Header-only inline definitions (no separately linked libc++ object).
// - On WASM (_MINI_STL_PLATFORM_WASM), single-threaded execution omits mutex
//   locking (matching upstream !_LIBCPP_HAS_THREADS).
// - On native embedded-header builds, an atomic spinlock with an RAII lock
//   guard serializes release(), do_allocate(), and do_deallocate() cleanly
//   across both -fexceptions and -fno-exceptions without requiring <mutex>.

#ifndef _LIBCPP___MEMORY_RESOURCE_SYNCHRONIZED_POOL_RESOURCE_H
#define _LIBCPP___MEMORY_RESOURCE_SYNCHRONIZED_POOL_RESOURCE_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/memory/addressof.h>
#include <detail/memory_resource/pool_options.h>
#include <detail/memory_resource/unsynchronized_pool_resource.h>

#if !defined(_LIBCPP_HAS_NO_PRAGMA_SYSTEM_HEADER)
#  pragma GCC system_header
#endif

#if _LIBCPP_STD_VER >= 17

_LIBCPP_BEGIN_NAMESPACE_STD

namespace pmr {

// [mem.res.pool.overview]

class _LIBCPP_EXPORTED_FROM_ABI synchronized_pool_resource : public memory_resource {
#if !defined(_MINI_STL_PLATFORM_WASM)
  struct __pool_lock_guard {
    int* __lock_;

    _LIBCPP_HIDE_FROM_ABI explicit __pool_lock_guard(int* __lock) noexcept : __lock_(__lock) {
      while (__atomic_exchange_n(__lock_, 1, __ATOMIC_ACQUIRE) != 0) {}
    }

    _LIBCPP_HIDE_FROM_ABI ~__pool_lock_guard() {
      __atomic_store_n(__lock_, 0, __ATOMIC_RELEASE);
    }

    __pool_lock_guard(const __pool_lock_guard&)            = delete;
    __pool_lock_guard& operator=(const __pool_lock_guard&) = delete;
  };
#endif

public:
  _LIBCPP_HIDE_FROM_ABI synchronized_pool_resource(const pool_options& __opts, memory_resource* __upstream)
      : __unsync_(__opts, __upstream)
#if !defined(_MINI_STL_PLATFORM_WASM)
        ,
        __lock_(0)
#endif
  {
  }

  _LIBCPP_HIDE_FROM_ABI synchronized_pool_resource()
      : synchronized_pool_resource(pool_options(), std::pmr::get_default_resource()) {}

  _LIBCPP_HIDE_FROM_ABI explicit synchronized_pool_resource(memory_resource* __upstream)
      : synchronized_pool_resource(pool_options(), __upstream) {}

  _LIBCPP_HIDE_FROM_ABI explicit synchronized_pool_resource(const pool_options& __opts)
      : synchronized_pool_resource(__opts, std::pmr::get_default_resource()) {}

  synchronized_pool_resource(const synchronized_pool_resource&) = delete;

  _LIBCPP_HIDE_FROM_ABI ~synchronized_pool_resource() override {}

  synchronized_pool_resource& operator=(const synchronized_pool_resource&) = delete;

  _LIBCPP_HIDE_FROM_ABI void release() {
#if !defined(_MINI_STL_PLATFORM_WASM)
    __pool_lock_guard __lk(&__lock_);
#endif
    __unsync_.release();
  }

  _LIBCPP_HIDE_FROM_ABI memory_resource* upstream_resource() const {
    return __unsync_.upstream_resource();
  }

  _LIBCPP_HIDE_FROM_ABI pool_options options() const { return __unsync_.options(); }

protected:
  _LIBCPP_HIDE_FROM_ABI void* do_allocate(size_t __bytes, size_t __align) override {
#if !defined(_MINI_STL_PLATFORM_WASM)
    __pool_lock_guard __lk(&__lock_);
#endif
    return __unsync_.allocate(__bytes, __align);
  }

  _LIBCPP_HIDE_FROM_ABI void do_deallocate(void* __p, size_t __bytes, size_t __align) override {
#if !defined(_MINI_STL_PLATFORM_WASM)
    __pool_lock_guard __lk(&__lock_);
#endif
    __unsync_.deallocate(__p, __bytes, __align);
  }

  _LIBCPP_HIDE_FROM_ABI bool do_is_equal(const memory_resource& __other) const noexcept override {
    return this == std::addressof(__other);
  }

private:
  unsynchronized_pool_resource __unsync_;
#if !defined(_MINI_STL_PLATFORM_WASM)
  int __lock_;
#endif
};

} // namespace pmr

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_STD_VER >= 17

#endif // _LIBCPP___MEMORY_RESOURCE_SYNCHRONIZED_POOL_RESOURCE_H
