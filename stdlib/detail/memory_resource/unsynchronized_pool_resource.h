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
// - libcxx/include/__memory_resource/unsynchronized_pool_resource.h
// - libcxx/src/memory_resource.cpp (23.12.5, mem.res.pool)
//
// cppbolt adaptations:
// - Header-only inline definitions (no separately linked libc++ object).
// - Uses size_t instead of uint32_t (no <cstdint> in embedded stdlib).
// - Bounds oversized ad-hoc requests against size_t overflow so near-SIZE_MAX
//   allocations throw std::bad_alloc instead of wrapping.

#ifndef _LIBCPP___MEMORY_RESOURCE_UNSYNCHRONIZED_POOL_RESOURCE_H
#define _LIBCPP___MEMORY_RESOURCE_UNSYNCHRONIZED_POOL_RESOURCE_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/memory/addressof.h>
#include <detail/memory_resource/pool_options.h>
#include <detail/new/exceptions.h>
#include <new>

#if !defined(_LIBCPP_HAS_NO_PRAGMA_SYSTEM_HEADER)
#  pragma GCC system_header
#endif

#if _LIBCPP_STD_VER >= 17

_LIBCPP_BEGIN_NAMESPACE_STD

namespace pmr {

// [mem.res.pool.overview]

class _LIBCPP_EXPORTED_FROM_ABI unsynchronized_pool_resource : public memory_resource {
  _LIBCPP_HIDE_FROM_ABI static size_t __roundup(size_t __count, size_t __alignment) {
    size_t __mask = __alignment - 1;
    return (__count + __mask) & ~__mask;
  }

  class __adhoc_pool {
    struct __chunk_footer {
      __chunk_footer* __next_;
      char* __start_;
      size_t __align_;
      _LIBCPP_HIDE_FROM_ABI size_t __allocation_size() const {
        return static_cast<size_t>(reinterpret_cast<const char*>(this) - __start_) + sizeof(*this);
      }
    };

    __chunk_footer* __first_;

  public:
    _LIBCPP_HIDE_FROM_ABI explicit __adhoc_pool() : __first_(nullptr) {}

    _LIBCPP_HIDE_FROM_ABI void __release_ptr(memory_resource* __upstream) {
      while (__first_ != nullptr) {
        __chunk_footer* __next = __first_->__next_;
        __upstream->deallocate(__first_->__start_, __first_->__allocation_size(), __first_->__align_);
        __first_ = __next;
      }
    }

    _LIBCPP_HIDE_FROM_ABI void* __do_allocate(memory_resource* __upstream, size_t __bytes, size_t __align) {
      const size_t __footer_size  = sizeof(__chunk_footer);
      const size_t __footer_align = alignof(__chunk_footer);

      if (__align < __footer_align)
        __align = __footer_align;

      const size_t __max_bytes = static_cast<size_t>(-1) - __footer_size - (__footer_align - 1);
      if (__bytes > __max_bytes)
        std::__throw_bad_alloc();

      size_t __aligned_capacity = unsynchronized_pool_resource::__roundup(__bytes, __footer_align) + __footer_size;

      void* __result = __upstream->allocate(__aligned_capacity, __align);

      __chunk_footer* __h = reinterpret_cast<__chunk_footer*>(
          static_cast<char*>(__result) + __aligned_capacity - __footer_size);
      __h->__next_        = __first_;
      __h->__start_       = static_cast<char*>(__result);
      __h->__align_       = __align;
      __first_            = __h;
      return __result;
    }

    _LIBCPP_HIDE_FROM_ABI void __do_deallocate(memory_resource* __upstream, void* __p, size_t, size_t) {
      if (__first_ == nullptr)
        return;
      if (__first_->__start_ == __p) {
        __chunk_footer* __next = __first_->__next_;
        __upstream->deallocate(__p, __first_->__allocation_size(), __first_->__align_);
        __first_ = __next;
      } else {
        for (__chunk_footer* __h = __first_; __h->__next_ != nullptr; __h = __h->__next_) {
          if (__h->__next_->__start_ == __p) {
            __chunk_footer* __next = __h->__next_->__next_;
            __upstream->deallocate(__p, __h->__next_->__allocation_size(), __h->__next_->__align_);
            __h->__next_ = __next;
            return;
          }
        }
      }
    }
  };

  class __fixed_pool {
    struct __chunk_footer {
      __chunk_footer* __next_;
      char* __start_;
      size_t __align_;
      _LIBCPP_HIDE_FROM_ABI size_t __allocation_size() const {
        return static_cast<size_t>(reinterpret_cast<const char*>(this) - __start_) + sizeof(*this);
      }
    };

    struct __vacancy_header {
      __vacancy_header* __next_vacancy_;
    };

    static constexpr size_t __default_alignment = alignof(max_align_t);

    __chunk_footer* __first_chunk_;
    __vacancy_header* __first_vacancy_;

  public:
    _LIBCPP_HIDE_FROM_ABI explicit __fixed_pool() : __first_chunk_(nullptr), __first_vacancy_(nullptr) {}

    _LIBCPP_HIDE_FROM_ABI void __release_ptr(memory_resource* __upstream) {
      __first_vacancy_ = nullptr;
      while (__first_chunk_ != nullptr) {
        __chunk_footer* __next = __first_chunk_->__next_;
        __upstream->deallocate(
            __first_chunk_->__start_, __first_chunk_->__allocation_size(), __first_chunk_->__align_);
        __first_chunk_ = __next;
      }
    }

    _LIBCPP_HIDE_FROM_ABI void* __try_allocate_from_vacancies() {
      if (__first_vacancy_ != nullptr) {
        void* __result   = __first_vacancy_;
        __first_vacancy_ = __first_vacancy_->__next_vacancy_;
        return __result;
      }
      return nullptr;
    }

    _LIBCPP_HIDE_FROM_ABI void* __allocate_in_new_chunk(
        memory_resource* __upstream, size_t __block_size, size_t __chunk_size) {
      const size_t __footer_size  = sizeof(__chunk_footer);
      const size_t __footer_align = alignof(__chunk_footer);

      size_t __aligned_capacity = unsynchronized_pool_resource::__roundup(__chunk_size, __footer_align) + __footer_size;

      void* __result = __upstream->allocate(__aligned_capacity, __default_alignment);

      __chunk_footer* __h = reinterpret_cast<__chunk_footer*>(
          static_cast<char*>(__result) + __aligned_capacity - __footer_size);
      __h->__next_        = __first_chunk_;
      __h->__start_       = static_cast<char*>(__result);
      __h->__align_       = __default_alignment;
      __first_chunk_      = __h;

      if (__chunk_size > __block_size) {
        __vacancy_header* __last_vh = __first_vacancy_;
        for (size_t __i = __block_size; __i != __chunk_size; __i += __block_size) {
          __vacancy_header* __vh = reinterpret_cast<__vacancy_header*>(static_cast<char*>(__result) + __i);
          __vh->__next_vacancy_  = __last_vh;
          __last_vh              = __vh;
        }
        __first_vacancy_ = __last_vh;
      }
      return __result;
    }

    _LIBCPP_HIDE_FROM_ABI void __evacuate(void* __p) {
      __vacancy_header* __vh = static_cast<__vacancy_header*>(__p);
      __vh->__next_vacancy_  = __first_vacancy_;
      __first_vacancy_       = __vh;
    }

    _LIBCPP_HIDE_FROM_ABI size_t __previous_chunk_size_in_bytes() const {
      return __first_chunk_ ? __first_chunk_->__allocation_size() : 0;
    }
  };

  static constexpr size_t __min_blocks_per_chunk = 16;
  static constexpr size_t __min_bytes_per_chunk  = 1024;
  static constexpr size_t __max_blocks_per_chunk = (static_cast<size_t>(1) << 20);
  static constexpr size_t __max_bytes_per_chunk  = (static_cast<size_t>(1) << 30);

  static constexpr int __log2_smallest_block_size      = 3;
  static constexpr size_t __smallest_block_size        = 8;
  static constexpr size_t __default_largest_block_size = (static_cast<size_t>(1) << 20);
  static constexpr size_t __max_largest_block_size     = (static_cast<size_t>(1) << 30);

  _LIBCPP_HIDE_FROM_ABI int __log2_pool_block_size(int __i) const {
    return __i + __log2_smallest_block_size;
  }

  _LIBCPP_HIDE_FROM_ABI size_t __pool_block_size(int __i) const {
    return static_cast<size_t>(1) << __log2_pool_block_size(__i);
  }

  _LIBCPP_HIDE_FROM_ABI int __pool_index(size_t __bytes, size_t __align) const {
    size_t __req = (__bytes > __align) ? __bytes : __align;
    if (__align > alignof(std::max_align_t) || __req > __pool_block_size(__num_fixed_pools_ - 1))
      return __num_fixed_pools_;

    if (__req == 0)
      __req = 1;
    int __i = 0;
    __req -= 1;
    __req >>= __log2_smallest_block_size;
    while (__req != 0) {
      __req >>= 1;
      __i += 1;
    }
    return __i;
  }

public:
  _LIBCPP_HIDE_FROM_ABI unsynchronized_pool_resource(const pool_options& __opts, memory_resource* __upstream)
      : __res_(__upstream), __fixed_pools_(nullptr) {
    size_t __largest_block_size;
    if (__opts.largest_required_pool_block == 0)
      __largest_block_size = __default_largest_block_size;
    else if (__opts.largest_required_pool_block < __smallest_block_size)
      __largest_block_size = __smallest_block_size;
    else if (__opts.largest_required_pool_block > __max_largest_block_size)
      __largest_block_size = __max_largest_block_size;
    else
      __largest_block_size = __opts.largest_required_pool_block;

    if (__opts.max_blocks_per_chunk == 0)
      __options_max_blocks_per_chunk_ = __max_blocks_per_chunk;
    else if (__opts.max_blocks_per_chunk < __min_blocks_per_chunk)
      __options_max_blocks_per_chunk_ = __min_blocks_per_chunk;
    else if (__opts.max_blocks_per_chunk > __max_blocks_per_chunk)
      __options_max_blocks_per_chunk_ = __max_blocks_per_chunk;
    else
      __options_max_blocks_per_chunk_ = __opts.max_blocks_per_chunk;

    __num_fixed_pools_ = 1;
    size_t __capacity  = __smallest_block_size;
    while (__capacity < __largest_block_size) {
      __capacity <<= 1;
      __num_fixed_pools_ += 1;
    }
  }

  _LIBCPP_HIDE_FROM_ABI unsynchronized_pool_resource()
      : unsynchronized_pool_resource(pool_options(), std::pmr::get_default_resource()) {}

  _LIBCPP_HIDE_FROM_ABI explicit unsynchronized_pool_resource(memory_resource* __upstream)
      : unsynchronized_pool_resource(pool_options(), __upstream) {}

  _LIBCPP_HIDE_FROM_ABI explicit unsynchronized_pool_resource(const pool_options& __opts)
      : unsynchronized_pool_resource(__opts, std::pmr::get_default_resource()) {}

  unsynchronized_pool_resource(const unsynchronized_pool_resource&) = delete;

  _LIBCPP_HIDE_FROM_ABI ~unsynchronized_pool_resource() override { release(); }

  unsynchronized_pool_resource& operator=(const unsynchronized_pool_resource&) = delete;

  _LIBCPP_HIDE_FROM_ABI void release() {
    __adhoc_pool_.__release_ptr(__res_);
    if (__fixed_pools_ != nullptr) {
      const int __n = __num_fixed_pools_;
      for (int __i = 0; __i < __n; ++__i)
        __fixed_pools_[__i].__release_ptr(__res_);
      __res_->deallocate(
          __fixed_pools_, static_cast<size_t>(__num_fixed_pools_) * sizeof(__fixed_pool), alignof(__fixed_pool));
      __fixed_pools_ = nullptr;
    }
  }

  _LIBCPP_HIDE_FROM_ABI memory_resource* upstream_resource() const { return __res_; }

  _LIBCPP_HIDE_FROM_ABI pool_options options() const {
    pool_options __p;
    __p.max_blocks_per_chunk        = __options_max_blocks_per_chunk_;
    __p.largest_required_pool_block = __pool_block_size(__num_fixed_pools_ - 1);
    return __p;
  }

protected:
  _LIBCPP_HIDE_FROM_ABI void* do_allocate(size_t __bytes, size_t __align) override {
    int __i = __pool_index(__bytes, __align);
    if (__i == __num_fixed_pools_)
      return __adhoc_pool_.__do_allocate(__res_, __bytes, __align);

    if (__fixed_pools_ == nullptr) {
      __fixed_pools_ = static_cast<__fixed_pool*>(__res_->allocate(
          static_cast<size_t>(__num_fixed_pools_) * sizeof(__fixed_pool), alignof(__fixed_pool)));
      __fixed_pool* __first = __fixed_pools_;
      __fixed_pool* __last  = __fixed_pools_ + __num_fixed_pools_;
      for (__fixed_pool* __pool = __first; __pool != __last; ++__pool)
        ::new (static_cast<void*>(__pool)) __fixed_pool();
    }

    void* __result = __fixed_pools_[__i].__try_allocate_from_vacancies();
    if (__result == nullptr) {
      size_t __prev_chunk_size_in_bytes  = __fixed_pools_[__i].__previous_chunk_size_in_bytes();
      size_t __prev_chunk_size_in_blocks = __prev_chunk_size_in_bytes >> __log2_pool_block_size(__i);

      size_t __chunk_size_in_blocks;
      if (__prev_chunk_size_in_blocks == 0) {
        size_t __min_by_bytes = __min_bytes_per_chunk >> __log2_pool_block_size(__i);
        __chunk_size_in_blocks =
            (__min_by_bytes > __min_blocks_per_chunk) ? __min_by_bytes : __min_blocks_per_chunk;
      } else {
        __chunk_size_in_blocks = __prev_chunk_size_in_blocks + (__prev_chunk_size_in_blocks / 4);
      }

      size_t __max_by_bytes = __max_bytes_per_chunk >> __log2_pool_block_size(__i);
      size_t __max_blocks   = (__max_blocks_per_chunk < __options_max_blocks_per_chunk_)
                                  ? __max_blocks_per_chunk
                                  : __options_max_blocks_per_chunk_;
      if (__max_by_bytes < __max_blocks)
        __max_blocks = __max_by_bytes;

      if (__chunk_size_in_blocks > __max_blocks)
        __chunk_size_in_blocks = __max_blocks;

      size_t __block_size         = __pool_block_size(__i);
      size_t __chunk_size_in_bytes = (__chunk_size_in_blocks << __log2_pool_block_size(__i));
      __result = __fixed_pools_[__i].__allocate_in_new_chunk(__res_, __block_size, __chunk_size_in_bytes);
    }
    return __result;
  }

  _LIBCPP_HIDE_FROM_ABI void do_deallocate(void* __p, size_t __bytes, size_t __align) override {
    int __i = __pool_index(__bytes, __align);
    if (__i == __num_fixed_pools_)
      __adhoc_pool_.__do_deallocate(__res_, __p, __bytes, __align);
    else if (__fixed_pools_ != nullptr)
      __fixed_pools_[__i].__evacuate(__p);
  }

  _LIBCPP_HIDE_FROM_ABI bool do_is_equal(const memory_resource& __other) const _NOEXCEPT override {
    return &__other == this;
  }

private:
  memory_resource* __res_;
  __adhoc_pool __adhoc_pool_;
  __fixed_pool* __fixed_pools_;
  int __num_fixed_pools_;
  size_t __options_max_blocks_per_chunk_;
};

} // namespace pmr

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_STD_VER >= 17

#endif // _LIBCPP___MEMORY_RESOURCE_UNSYNCHRONIZED_POOL_RESOURCE_H
