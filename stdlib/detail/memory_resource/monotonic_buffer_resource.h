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
// - libcxx/include/__memory_resource/monotonic_buffer_resource.h
// - libcxx/src/memory_resource.cpp (23.12.6, mem.res.monotonic.buffer)
//
// cppbolt adaptations:
// - Header-only inline definitions (no separately linked libc++ object).
// - Uses size_t in place of uintptr_t for address masking on WASM32/ILP32
//   and native LP64.
// - Explicit overflow guards before rounding/growing chunk capacities so
//   near-SIZE_MAX requests throw std::bad_alloc instead of wrapping.

#ifndef _LIBCPP___MEMORY_RESOURCE_MONOTONIC_BUFFER_RESOURCE_H
#define _LIBCPP___MEMORY_RESOURCE_MONOTONIC_BUFFER_RESOURCE_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/memory/addressof.h>
#include <detail/new/exceptions.h>

#if !defined(_LIBCPP_HAS_NO_PRAGMA_SYSTEM_HEADER)
#  pragma GCC system_header
#endif

#if _LIBCPP_STD_VER >= 17

_LIBCPP_BEGIN_NAMESPACE_STD

namespace pmr {

// [mem.res.monotonic.buffer]

class _LIBCPP_EXPORTED_FROM_ABI monotonic_buffer_resource : public memory_resource {
  static constexpr size_t __default_buffer_capacity = 1024;
  static constexpr size_t __default_growth_factor   = 2;

  struct __chunk_footer {
    __chunk_footer* __next_;
    char* __start_;
    char* __cur_;
    size_t __align_;
    _LIBCPP_HIDE_FROM_ABI size_t __allocation_size() const {
      return static_cast<size_t>(reinterpret_cast<const char*>(this) - __start_) + sizeof(*this);
    }
  };

  struct __initial_descriptor {
    char* __start_;
    char* __cur_;
    char* __end_;
    size_t __size_;
  };

  _LIBCPP_HIDE_FROM_ABI static size_t __roundup(size_t __count, size_t __alignment) {
    size_t __mask = __alignment - 1;
    return (__count + __mask) & ~__mask;
  }

  _LIBCPP_HIDE_FROM_ABI static void* __align_down(size_t __align, size_t __size, void*& __ptr, size_t& __space) {
    if (__size > __space)
      return nullptr;

    char* __p1      = static_cast<char*>(__ptr);
    char* __new_ptr = reinterpret_cast<char*>(reinterpret_cast<size_t>(__p1 - __size) & ~(__align - 1));

    if (__new_ptr < (__p1 - __space))
      return nullptr;

    __ptr = __new_ptr;
    __space -= static_cast<size_t>(__p1 - __new_ptr);

    return __ptr;
  }

  _LIBCPP_HIDE_FROM_ABI static void* __try_allocate_from_chunk(
      char* __start, char*& __cur, size_t __bytes, size_t __align) {
    void* __new_ptr       = static_cast<void*>(__cur);
    size_t __new_capacity = static_cast<size_t>(__cur - __start);
    void* __aligned_ptr   = __align_down(__align, __bytes, __new_ptr, __new_capacity);
    if (__aligned_ptr != nullptr)
      __cur = static_cast<char*>(__new_ptr);
    return __aligned_ptr;
  }

  _LIBCPP_HIDE_FROM_ABI size_t __previous_allocation_size() {
    if (__chunks_ != nullptr)
      return __chunks_->__allocation_size();

    size_t __newsize = (__initial_.__start_ != nullptr)
                           ? static_cast<size_t>(__initial_.__end_ - __initial_.__start_)
                           : __initial_.__size_;

    const size_t __footer_size  = sizeof(__chunk_footer);
    const size_t __footer_align = alignof(__chunk_footer);
    const size_t __max_bytes    = static_cast<size_t>(-1) - __footer_size - (__footer_align - 1);
    if (__newsize > __max_bytes)
      std::__throw_bad_alloc();

    return __roundup(__newsize, __footer_align) + __footer_size;
  }

public:
  _LIBCPP_HIDE_FROM_ABI monotonic_buffer_resource()
      : monotonic_buffer_resource(nullptr, __default_buffer_capacity, std::pmr::get_default_resource()) {}

  _LIBCPP_HIDE_FROM_ABI explicit monotonic_buffer_resource(size_t __initial_size)
      : monotonic_buffer_resource(nullptr, __initial_size, std::pmr::get_default_resource()) {}

  _LIBCPP_HIDE_FROM_ABI monotonic_buffer_resource(void* __buffer, size_t __buffer_size)
      : monotonic_buffer_resource(__buffer, __buffer_size, std::pmr::get_default_resource()) {}

  _LIBCPP_HIDE_FROM_ABI explicit monotonic_buffer_resource(memory_resource* __upstream)
      : monotonic_buffer_resource(nullptr, __default_buffer_capacity, __upstream) {}

  _LIBCPP_HIDE_FROM_ABI monotonic_buffer_resource(size_t __initial_size, memory_resource* __upstream)
      : monotonic_buffer_resource(nullptr, __initial_size, __upstream) {}

  _LIBCPP_HIDE_FROM_ABI monotonic_buffer_resource(void* __buffer, size_t __buffer_size, memory_resource* __upstream)
      : __res_(__upstream) {
    __initial_.__start_ = static_cast<char*>(__buffer);
    if (__buffer != nullptr) {
      __initial_.__cur_  = static_cast<char*>(__buffer) + __buffer_size;
      __initial_.__end_  = static_cast<char*>(__buffer) + __buffer_size;
      __initial_.__size_ = __buffer_size;
    } else {
      __initial_.__cur_  = nullptr;
      __initial_.__end_  = nullptr;
      __initial_.__size_ = __buffer_size;
    }
    __chunks_ = nullptr;
  }

  monotonic_buffer_resource(const monotonic_buffer_resource&) = delete;

  _LIBCPP_HIDE_FROM_ABI ~monotonic_buffer_resource() override { release(); }

  monotonic_buffer_resource& operator=(const monotonic_buffer_resource&) = delete;

  _LIBCPP_HIDE_FROM_ABI void release() {
    if (__initial_.__start_ != nullptr)
      __initial_.__cur_ = __initial_.__end_;
    while (__chunks_ != nullptr) {
      __chunk_footer* __next = __chunks_->__next_;
      __res_->deallocate(__chunks_->__start_, __chunks_->__allocation_size(), __chunks_->__align_);
      __chunks_ = __next;
    }
  }

  _LIBCPP_HIDE_FROM_ABI memory_resource* upstream_resource() const { return __res_; }

protected:
  _LIBCPP_HIDE_FROM_ABI void* do_allocate(size_t __bytes, size_t __alignment) override {
    if (__initial_.__cur_ != nullptr) {
      void* __result = __try_allocate_from_chunk(__initial_.__start_, __initial_.__cur_, __bytes, __alignment);
      if (__result != nullptr)
        return __result;
    }
    if (__chunks_ != nullptr) {
      void* __result = __try_allocate_from_chunk(__chunks_->__start_, __chunks_->__cur_, __bytes, __alignment);
      if (__result != nullptr)
        return __result;
    }

    const size_t __footer_size  = sizeof(__chunk_footer);
    const size_t __footer_align = alignof(__chunk_footer);

    if (__alignment < __footer_align)
      __alignment = __footer_align;

    const size_t __max_bytes = static_cast<size_t>(-1) - __footer_size - (__footer_align - 1);
    if (__bytes > __max_bytes)
      std::__throw_bad_alloc();

    size_t __aligned_capacity  = __roundup(__bytes, __footer_align) + __footer_size;
    size_t __previous_capacity = __previous_allocation_size();

    if (__aligned_capacity <= __previous_capacity) {
      size_t __prev_payload = __previous_capacity - __footer_size;
      size_t __newsize      = (__prev_payload > __max_bytes / __default_growth_factor)
                                  ? __max_bytes
                                  : (__default_growth_factor * __prev_payload);
      __aligned_capacity    = __roundup(__newsize, __footer_align) + __footer_size;
    }

    char* __start            = static_cast<char*>(__res_->allocate(__aligned_capacity, __alignment));
    char* __end              = __start + __aligned_capacity - __footer_size;
    __chunk_footer* __footer = reinterpret_cast<__chunk_footer*>(__end);
    __footer->__next_        = __chunks_;
    __footer->__start_       = __start;
    __footer->__cur_         = __end;
    __footer->__align_       = __alignment;
    __chunks_                = __footer;

    return __try_allocate_from_chunk(__chunks_->__start_, __chunks_->__cur_, __bytes, __alignment);
  }

  _LIBCPP_HIDE_FROM_ABI void do_deallocate(void*, size_t, size_t) override {}

  _LIBCPP_HIDE_FROM_ABI bool do_is_equal(const memory_resource& __other) const _NOEXCEPT override {
    return this == std::addressof(__other);
  }

private:
  __initial_descriptor __initial_;
  __chunk_footer* __chunks_;
  memory_resource* __res_;
};

} // namespace pmr

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_STD_VER >= 17

#endif // _LIBCPP___MEMORY_RESOURCE_MONOTONIC_BUFFER_RESOURCE_H
