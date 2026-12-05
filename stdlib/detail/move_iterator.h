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
// - libcxx/include/__iterator/move_iterator.h

#ifndef _LIBCPP___ITERATOR_MOVE_ITERATOR_H
#define _LIBCPP___ITERATOR_MOVE_ITERATOR_H

#include <compat/compiler/compiler.h>
#include <detail/iterator.h>
#include <type_traits>
#include <utility>

#if !defined(_LIBCPP_HAS_NO_PRAGMA_SYSTEM_HEADER)
#  pragma GCC system_header
#endif

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Iter>
class move_iterator {
  _Iter __current_;

  typedef typename iterator_traits<_Iter>::reference __base_reference;

public:
  typedef _Iter iterator_type;
  typedef typename iterator_traits<_Iter>::iterator_category iterator_category;
  typedef typename iterator_traits<_Iter>::value_type value_type;
  typedef typename iterator_traits<_Iter>::difference_type difference_type;
  typedef _Iter pointer;
  typedef typename conditional<
      is_reference<__base_reference>::value,
      typename remove_reference<__base_reference>::type&&,
      __base_reference>::type reference;

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator() : __current_() {}

  _LIBCPP_HIDE_FROM_ABI constexpr explicit move_iterator(_Iter __i)
      : __current_(static_cast<_Iter&&>(__i)) {}

  template <class _Up,
            __enable_if_t<(!is_same<_Up, _Iter>::value && is_convertible<const _Up&, _Iter>::value), int> = 0>
  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator(const move_iterator<_Up>& __u)
      : __current_(__u.base()) {}

  template <class _Up,
            __enable_if_t<(!is_same<_Up, _Iter>::value && is_convertible<const _Up&, _Iter>::value), int> = 0>
  _LIBCPP_HIDE_FROM_ABI move_iterator& operator=(const move_iterator<_Up>& __u) {
    __current_ = __u.base();
    return *this;
  }

  _LIBCPP_HIDE_FROM_ABI constexpr _Iter base() const { return __current_; }

  _LIBCPP_HIDE_FROM_ABI constexpr reference operator*() const {
    return static_cast<reference>(*__current_);
  }

  _LIBCPP_HIDE_FROM_ABI constexpr pointer operator->() const { return __current_; }

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator& operator++() {
    ++__current_;
    return *this;
  }

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator operator++(int) {
    move_iterator __tmp(*this);
    ++__current_;
    return __tmp;
  }

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator& operator--() {
    --__current_;
    return *this;
  }

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator operator--(int) {
    move_iterator __tmp(*this);
    --__current_;
    return __tmp;
  }

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator operator+(difference_type __n) const {
    return move_iterator(__current_ + __n);
  }

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator& operator+=(difference_type __n) {
    __current_ += __n;
    return *this;
  }

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator operator-(difference_type __n) const {
    return move_iterator(__current_ - __n);
  }

  _LIBCPP_HIDE_FROM_ABI constexpr move_iterator& operator-=(difference_type __n) {
    __current_ -= __n;
    return *this;
  }

  _LIBCPP_HIDE_FROM_ABI constexpr reference operator[](difference_type __n) const {
    return static_cast<reference>(__current_[__n]);
  }
};

template <class _Iter1, class _Iter2>
inline _LIBCPP_HIDE_FROM_ABI constexpr bool
operator==(const move_iterator<_Iter1>& __x, const move_iterator<_Iter2>& __y) {
  return __x.base() == __y.base();
}

template <class _Iter1, class _Iter2>
inline _LIBCPP_HIDE_FROM_ABI constexpr bool
operator!=(const move_iterator<_Iter1>& __x, const move_iterator<_Iter2>& __y) {
  return !(__x == __y);
}

template <class _Iter1, class _Iter2>
inline _LIBCPP_HIDE_FROM_ABI constexpr bool
operator<(const move_iterator<_Iter1>& __x, const move_iterator<_Iter2>& __y) {
  return __x.base() < __y.base();
}

template <class _Iter1, class _Iter2>
inline _LIBCPP_HIDE_FROM_ABI constexpr bool
operator>(const move_iterator<_Iter1>& __x, const move_iterator<_Iter2>& __y) {
  return __y < __x;
}

template <class _Iter1, class _Iter2>
inline _LIBCPP_HIDE_FROM_ABI constexpr bool
operator<=(const move_iterator<_Iter1>& __x, const move_iterator<_Iter2>& __y) {
  return !(__y < __x);
}

template <class _Iter1, class _Iter2>
inline _LIBCPP_HIDE_FROM_ABI constexpr bool
operator>=(const move_iterator<_Iter1>& __x, const move_iterator<_Iter2>& __y) {
  return !(__x < __y);
}

template <class _Iter1, class _Iter2>
inline _LIBCPP_HIDE_FROM_ABI constexpr typename iterator_traits<_Iter1>::difference_type
operator-(const move_iterator<_Iter1>& __x, const move_iterator<_Iter2>& __y) {
  return __x.base() - __y.base();
}

template <class _Iter>
inline _LIBCPP_HIDE_FROM_ABI constexpr move_iterator<_Iter>
operator+(typename move_iterator<_Iter>::difference_type __n, const move_iterator<_Iter>& __x) {
  return move_iterator<_Iter>(__x.base() + __n);
}

template <class _Iter>
inline _LIBCPP_HIDE_FROM_ABI constexpr move_iterator<_Iter> make_move_iterator(_Iter __i) {
  return move_iterator<_Iter>(static_cast<_Iter&&>(__i));
}

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP___ITERATOR_MOVE_ITERATOR_H