// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5) `libcxx/include/__split_buffer`.
// cppbolt always stores raw pointers, so the upstream pointer/size layout
// abstraction collapses into a single pointer-based layout; `_Layout` is kept
// as a tag for source compatibility with <deque>. ASan annotations and the
// C++20 relocation helpers are omitted.

#ifndef _LIBCPP_DETAIL_SPLIT_BUFFER_H
#define _LIBCPP_DETAIL_SPLIT_BUFFER_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/algorithms/modifying.h>
#include <detail/iterator.h>
#include <detail/memory/addressof.h>
#include <detail/memory/allocator_traits.h>
#include <detail/memory/swap_allocator.h>
#include <detail/memory/to_address.h>
#include <detail/move_iterator.h>
#include <detail/type_traits/integral_constant.h>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class, class, class>
struct __split_buffer_pointer_layout {};

// A contiguous buffer with spare capacity at both ends, used by <deque> for
// its block map and for staging ranges during insertion.
template <class _Tp, class _Allocator, template <class, class, class> class _Layout = __split_buffer_pointer_layout>
class __split_buffer {
public:
  typedef _Tp value_type;
  typedef _Allocator allocator_type;
  typedef allocator_traits<allocator_type> __alloc_traits;
  typedef typename __alloc_traits::pointer pointer;
  typedef typename __alloc_traits::const_pointer const_pointer;
  // cppbolt cannot do arithmetic on allocator_traits' dependent size_type
  // aliases, so the buffer uses the concrete underlying types.
  typedef size_t size_type;
  typedef ptrdiff_t difference_type;
  typedef value_type& reference;
  typedef const value_type& const_reference;
  typedef pointer iterator;
  typedef pointer const_iterator;

  pointer __front_cap_ = nullptr;
  pointer __begin_ = nullptr;
  pointer __end_ = nullptr;
  pointer __back_cap_ = nullptr;
  allocator_type __alloc_;


  __split_buffer(const __split_buffer&) = delete;
  __split_buffer& operator=(const __split_buffer&) = delete;

  __split_buffer() _NOEXCEPT
      : __front_cap_(nullptr), __begin_(nullptr), __end_(nullptr), __back_cap_(nullptr), __alloc_() {}

  explicit __split_buffer(allocator_type& __a)
      : __front_cap_(nullptr), __begin_(nullptr), __end_(nullptr), __back_cap_(nullptr), __alloc_(__a) {}

  explicit __split_buffer(const allocator_type& __a)
      : __front_cap_(nullptr), __begin_(nullptr), __end_(nullptr), __back_cap_(nullptr), __alloc_(__a) {}

  __split_buffer(size_type __cap, size_type __start, allocator_type& __a)
      : __front_cap_(nullptr), __begin_(nullptr), __end_(nullptr), __back_cap_(nullptr), __alloc_(__a) {
    if (__cap > 0)
      __front_cap_ = __alloc_traits::allocate(__alloc_, __cap);
    __begin_ = __front_cap_ + __start;
    __end_ = __begin_;
    __back_cap_ = __front_cap_ + __cap;
  }

  __split_buffer(__split_buffer&& __c) _NOEXCEPT
      : __front_cap_(__c.__front_cap_),
        __begin_(__c.__begin_),
        __end_(__c.__end_),
        __back_cap_(__c.__back_cap_),
        __alloc_(static_cast<allocator_type&&>(__c.__alloc_)) {
    __c.__reset();
  }

  __split_buffer(__split_buffer&& __c, const allocator_type& __a)
      : __front_cap_(nullptr), __begin_(nullptr), __end_(nullptr), __back_cap_(nullptr), __alloc_(__a) {
    if (__a == __c.__get_allocator()) {
      __front_cap_ = __c.__front_cap_;
      __begin_ = __c.__begin_;
      __end_ = __c.__end_;
      __back_cap_ = __c.__back_cap_;
      __c.__reset();
    } else {
      size_type __n = __c.size();
      if (__n > 0)
        __front_cap_ = __alloc_traits::allocate(__alloc_, __n);
      __begin_ = __front_cap_;
      __end_ = __front_cap_;
      __back_cap_ = __front_cap_ + __n;
      for (pointer __p = __c.begin(); __p != __c.end(); ++__p) {
        __alloc_traits::construct(__alloc_, __cppbolt_to_address(__end_), static_cast<value_type&&>(*__p));
        ++__end_;
      }
    }
  }

  __split_buffer& operator=(__split_buffer&& __c) {
    clear();
    shrink_to_fit();
    __copy_without_alloc(__c);
    __move_assign_alloc(__c, integral_constant<bool, __alloc_traits::propagate_on_container_move_assignment::value>());
    __c.__reset();
    return *this;
  }

  ~__split_buffer() {
    clear();
    if (__front_cap_)
      __alloc_traits::deallocate(__alloc_, __front_cap_, capacity());
  }

  pointer __front_cap() _NOEXCEPT { return __front_cap_; }
  pointer __front_cap() const _NOEXCEPT { return __front_cap_; }
  pointer begin() _NOEXCEPT { return __begin_; }
  pointer begin() const _NOEXCEPT { return __begin_; }
  pointer end() _NOEXCEPT { return __end_; }
  pointer end() const _NOEXCEPT { return __end_; }
  size_type size() const _NOEXCEPT { return static_cast<size_type>(__end_ - __begin_); }
  bool empty() const _NOEXCEPT { return __begin_ == __end_; }
  size_type capacity() const _NOEXCEPT { return static_cast<size_type>(__back_cap_ - __front_cap_); }
  allocator_type& __get_allocator() _NOEXCEPT { return __alloc_; }
  allocator_type const& __get_allocator() const _NOEXCEPT { return __alloc_; }
  pointer __raw_sentinel() const _NOEXCEPT { return __end_; }
  pointer __raw_capacity() const _NOEXCEPT { return __back_cap_; }

  void __set_data(pointer __new_first) _NOEXCEPT { __front_cap_ = __new_first; }

  void __set_valid_range(pointer __new_begin, pointer __new_end) _NOEXCEPT {
    __begin_ = __new_begin;
    __end_ = __new_end;
  }

  void __set_valid_range(pointer __new_begin, size_type __new_size) _NOEXCEPT {
    __begin_ = __new_begin;
    __end_ = __begin_ + __new_size;
  }

  void __set_sentinel(pointer __new_end) _NOEXCEPT { __end_ = __new_end; }
  void __set_sentinel(size_type __new_size) _NOEXCEPT { __end_ = __begin_ + __new_size; }
  void __set_capacity(size_type __new_capacity) _NOEXCEPT { __back_cap_ = __front_cap_ + __new_capacity; }
  void __set_capacity(pointer __new_capacity) _NOEXCEPT { __back_cap_ = __new_capacity; }
  size_type __front_spare() const _NOEXCEPT { return static_cast<size_type>(__begin_ - __front_cap_); }
  size_type __back_spare() const _NOEXCEPT { return static_cast<size_type>(__back_cap_ - __end_); }
  reference back() _NOEXCEPT { return *(__end_ - 1); }
  const_reference back() const _NOEXCEPT { return *(__end_ - 1); }

  void __swap_without_allocator(__split_buffer& __other) _NOEXCEPT {
    std::swap(__front_cap_, __other.__front_cap_);
    std::swap(__begin_, __other.__begin_);
    std::swap(__back_cap_, __other.__back_cap_);
    std::swap(__end_, __other.__end_);
  }

  void swap(__split_buffer& __other) _NOEXCEPT_(!__alloc_traits::propagate_on_container_swap::value || is_nothrow_swappable_v<allocator_type>) {
    __swap_without_allocator(__other);
    std::__swap_allocator(__alloc_, __other.__alloc_);
  }

  void __reset() _NOEXCEPT {
    __front_cap_ = nullptr;
    __begin_ = nullptr;
    __end_ = nullptr;
    __back_cap_ = nullptr;
  }

  void __copy_without_alloc(__split_buffer const& __other) _NOEXCEPT_(is_nothrow_copy_assignable<pointer>::value) {
    __front_cap_ = __other.__front_cap_;
    __begin_ = __other.__begin_;
    __end_ = __other.__end_;
    __back_cap_ = __other.__back_cap_;
  }

  void clear() _NOEXCEPT { __destruct_at_end(begin()); }
  reference front() { return *begin(); }
  const_reference front() const { return *begin(); }

  void shrink_to_fit() _NOEXCEPT {
    if (capacity() > size()) {
#if _LIBCPP_HAS_EXCEPTIONS
      try {
#endif
        allocator_type& __a = __get_allocator();
        __split_buffer<value_type, allocator_type, _Layout> __t(size(), 0, __a);
        if (__t.capacity() < capacity()) {
          __t.__construct_at_end(move_iterator<pointer>(begin()), move_iterator<pointer>(end()));
          __t.__set_sentinel(size());
          __swap_without_allocator(__t);
        }
#if _LIBCPP_HAS_EXCEPTIONS
      } catch (...) {
      }
#endif
    }
  }

  template <class... _Args>
  void emplace_front(_Args&&... __args) {
    if (__front_spare() == 0) {
      pointer __end = end();
      if (__back_spare() > 0) {
        difference_type __d = __back_spare();
        __d = (__d + 1) / 2;
        pointer __new_end = __end + __d;
        __set_valid_range(std::move_backward(begin(), __end, __new_end), __new_end);
      } else {
        size_type __c = 2 * capacity();
        if (__c < 1)
          __c = 1;
        allocator_type& __a = __get_allocator();
        __split_buffer<value_type, allocator_type, _Layout> __t(__c, (__c + 3) / 4, __a);
        __t.__construct_at_end(move_iterator<pointer>(begin()), move_iterator<pointer>(__end));
        __swap_without_allocator(__t);
      }
    }
    __alloc_traits::construct(__get_allocator(), __cppbolt_to_address(begin() - 1), static_cast<_Args&&>(__args)...);
    __set_valid_range(begin() - 1, size() + 1);
  }

  template <class... _Args>
  void emplace_back(_Args&&... __args) {
    pointer __end = end();
    if (__back_spare() == 0) {
      if (__front_spare() > 0) {
        difference_type __d = __front_spare();
        __d = (__d + 1) / 2;
        __end = std::move(begin(), __end, begin() - __d);
        __set_valid_range(begin() - __d, __end);
      } else {
        size_type __c = 2 * capacity();
        if (__c < 1)
          __c = 1;
        allocator_type& __a = __get_allocator();
        __split_buffer<value_type, allocator_type, _Layout> __t(__c, __c / 4, __a);
        __t.__construct_at_end(move_iterator<pointer>(begin()), move_iterator<pointer>(__end));
        __swap_without_allocator(__t);
        __end = end();
      }
    }
    __alloc_traits::construct(__get_allocator(), __cppbolt_to_address(__end), static_cast<_Args&&>(__args)...);
    __set_sentinel(++__end);
  }

  void pop_front() { __destruct_at_begin(begin() + 1); }
  void pop_back() { __destruct_at_end(end() - 1); }

  void push_back(const value_type& __x) { emplace_back(__x); }
  void push_back(value_type&& __x) { emplace_back(static_cast<value_type&&>(__x)); }
  void push_front(const value_type& __x) { emplace_front(__x); }
  void push_front(value_type&& __x) { emplace_front(static_cast<value_type&&>(__x)); }

  // The sentinel advances after each successful construction, so a throwing
  // constructor still leaves the buffer owning exactly the built elements.
  void __construct_at_end(size_type __n) {
    for (size_type __i = 0; __i < __n; ++__i) {
      __alloc_traits::construct(__get_allocator(), __cppbolt_to_address(end()));
      __set_sentinel(size() + 1);
    }
  }

  void __construct_at_end(size_type __n, const_reference __x) {
    for (size_type __i = 0; __i < __n; ++__i) {
      __alloc_traits::construct(__get_allocator(), __cppbolt_to_address(end()), __x);
      __set_sentinel(size() + 1);
    }
  }

  template <class _ForwardIterator>
  void __construct_at_end(_ForwardIterator __first, _ForwardIterator __last) {
    __construct_at_end_with_size(__first, std::distance(__first, __last));
  }

  template <class _Iterator, class _Sentinel>
  void __construct_at_end_with_sentinel(_Iterator __first, _Sentinel __last) {
    allocator_type& __a = __get_allocator();
    for (; __first != __last; ++__first) {
      if (__back_spare() == 0) {
        size_type __old_cap = capacity();
        size_type __new_cap = 2 * __old_cap;
        if (__new_cap < 8)
          __new_cap = 8;
        __split_buffer<value_type, allocator_type, _Layout> __buf(__new_cap, 0, __a);
        pointer __buf_end = __buf.end();
        pointer __end = end();
        for (pointer __p = begin(); __p != __end; ++__p) {
          __alloc_traits::construct(__buf.__get_allocator(), __cppbolt_to_address(__buf_end), static_cast<value_type&&>(*__p));
          __buf.__set_sentinel(++__buf_end);
        }
        swap(__buf);
      }
      __alloc_traits::construct(__a, __cppbolt_to_address(end()), *__first);
      __set_sentinel(size() + 1);
    }
  }

  template <class _Iterator>
  void __construct_at_end_with_size(_Iterator __first, size_type __n) {
    for (size_type __i = 0; __i < __n; ++__i, (void)++__first) {
      __alloc_traits::construct(__get_allocator(), __cppbolt_to_address(end()), *__first);
      __set_sentinel(size() + 1);
    }
  }

  void __destruct_at_begin(pointer __new_begin) {
    pointer __begin = begin();
    while (__begin != __new_begin)
      __alloc_traits::destroy(__get_allocator(), __cppbolt_to_address(__begin++));
    __set_valid_range(__begin, end());
  }

  void __destruct_at_end(pointer __new_last) _NOEXCEPT {
    pointer __end = end();
    while (__new_last != __end)
      __alloc_traits::destroy(__get_allocator(), __cppbolt_to_address(--__end));
    __set_sentinel(__end);
  }

  bool __invariants() const {
    if (__front_cap() == nullptr) {
      if (begin() != nullptr)
        return false;
      if (!empty())
        return false;
      if (capacity() != 0)
        return false;
      return true;
    }
    if (begin() < __front_cap())
      return false;
    if (capacity() < size())
      return false;
    if (end() < begin())
      return false;
    return true;
  }

  void __move_assign_alloc(__split_buffer& __c, true_type) _NOEXCEPT_(is_nothrow_move_assignable<allocator_type>::value) {
    __get_allocator() = static_cast<allocator_type&&>(__c.__get_allocator());
  }

  void __move_assign_alloc(__split_buffer&, false_type) _NOEXCEPT {}

};

template <class _Tp, class _Allocator, template <class, class, class> class _Layout>
inline void swap(__split_buffer<_Tp, _Allocator, _Layout>& __x, __split_buffer<_Tp, _Allocator, _Layout>& __y)
    _NOEXCEPT_(_NOEXCEPT_(__x.swap(__y))) {
  __x.swap(__y);
}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_SPLIT_BUFFER_H
