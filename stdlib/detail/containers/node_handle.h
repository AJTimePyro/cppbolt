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
// `libcxx/include/__node_handle`. Uses the CRTP specifics split for map and
// set node handles; `__optional` preserves support for non-assignable allocators.

#ifndef _MINI_STL_DETAIL_CONTAINERS_NODE_HANDLE_H_
#define _MINI_STL_DETAIL_CONTAINERS_NODE_HANDLE_H_

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <detail/memory/addressof.h>
#include <detail/memory/allocator_traits.h>
#include <detail/memory/pointer_traits.h>
#include <detail/utility/optional.h>
#include <type_traits>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _NodeType, class _Alloc, template <class, class> class _MapOrSetSpecifics>
class __basic_node_handle : public _MapOrSetSpecifics<_NodeType, __basic_node_handle<_NodeType, _Alloc, _MapOrSetSpecifics>> {
  template <class _Tp, class _Hash, class _Equal, class _Allocator>
  friend class __hash_table_impl;
  template <class _Key, class _Tp, class _Hash, class _Equal, class _Allocator>
  friend class __hash_table;
  template <class _Key, class _Hash, class _Pred, class _Allocator>
  friend class unordered_set;
  template <class _Key, class _Hash, class _Pred, class _Allocator>
  friend class unordered_multiset;
  template <class, class>
  friend struct __set_node_handle_specifics;
  template <class, class>
  friend struct __map_node_handle_specifics;

  typedef allocator_traits<_Alloc> __alloc_traits;
  typedef __rebind_pointer_t<typename __alloc_traits::void_pointer, _NodeType> __node_pointer_type;

public:
  typedef _Alloc allocator_type;

private:
  __node_pointer_type __ptr_;
  __optional<allocator_type> __alloc_;

  void __release_ptr() {
    __ptr_ = nullptr;
    __alloc_ = nullopt;
  }

  void __destroy_node_pointer() {
    if (__ptr_ != nullptr) {
      typedef typename __alloc_traits::template rebind_alloc<_NodeType> __node_alloc_type;
      typedef allocator_traits<__node_alloc_type> __node_traits;
      __node_alloc_type __alloc(*__alloc_);
      __node_traits::destroy(__alloc, std::addressof(__ptr_->__get_value()));
      __node_traits::deallocate(__alloc, __ptr_, 1);
      __ptr_ = nullptr;
    }
  }

  __basic_node_handle(__node_pointer_type __ptr, allocator_type const& __alloc)
      : __ptr_(__ptr), __alloc_(__alloc) {}

public:
  __basic_node_handle() : __ptr_(nullptr), __alloc_() {}

  __basic_node_handle(const __basic_node_handle&) = delete;
  __basic_node_handle& operator=(const __basic_node_handle&) = delete;

  __basic_node_handle(__basic_node_handle&& __other) _NOEXCEPT
      : __ptr_(__other.__ptr_),
        __alloc_(static_cast<__optional<allocator_type>&&>(__other.__alloc_)) {
    __other.__ptr_ = nullptr;
    __other.__alloc_ = nullopt;
  }

  __basic_node_handle& operator=(__basic_node_handle&& __other) {
    __destroy_node_pointer();
    __ptr_ = __other.__ptr_;
    if (__alloc_traits::propagate_on_container_move_assignment::value || !__alloc_)
      __alloc_ = static_cast<__optional<allocator_type>&&>(__other.__alloc_);
    __other.__ptr_ = nullptr;
    __other.__alloc_ = nullopt;
    return *this;
  }

  allocator_type get_allocator() const { return *__alloc_; }

  explicit operator bool() const { return __ptr_ != nullptr; }

  bool empty() const { return __ptr_ == nullptr; }

  void swap(__basic_node_handle& __other) _NOEXCEPT_(
      __alloc_traits::propagate_on_container_swap::value || __alloc_traits::is_always_equal::value) {
    __node_pointer_type __ptr = __ptr_;
    __ptr_ = __other.__ptr_;
    __other.__ptr_ = __ptr;
    if (__alloc_traits::propagate_on_container_swap::value || !__alloc_ || !__other.__alloc_)
      __alloc_.swap(__other.__alloc_);
  }

  friend void swap(__basic_node_handle& __a, __basic_node_handle& __b) _NOEXCEPT_(noexcept(__a.swap(__b))) {
    __a.swap(__b);
  }

  ~__basic_node_handle() { __destroy_node_pointer(); }
};

template <class _NodeType, class _Derived>
struct __set_node_handle_specifics {
  typedef typename _NodeType::__node_value_type value_type;

  _LIBCPP_HIDE_FROM_ABI value_type& value() const {
    return static_cast<const _Derived*>(this)->__ptr_->__get_value();
  }
};

template <class _NodeType, class _Derived>
struct __map_node_handle_specifics {
  typedef typename _NodeType::__node_value_type __value_type;
  typedef typename remove_const<typename __value_type::first_type>::type key_type;
  typedef typename __value_type::second_type mapped_type;

  _LIBCPP_HIDE_FROM_ABI key_type& key() const {
    __value_type& __v = static_cast<const _Derived*>(this)->__ptr_->__get_value();
    return const_cast<key_type&>(__v.first);
  }

  _LIBCPP_HIDE_FROM_ABI mapped_type& mapped() const {
    __value_type& __v = static_cast<const _Derived*>(this)->__ptr_->__get_value();
    return __v.second;
  }
};

template <class _NodeType, class _Alloc>
using __set_node_handle = __basic_node_handle<_NodeType, _Alloc, __set_node_handle_specifics>;

template <class _NodeType, class _Alloc>
using __map_node_handle = __basic_node_handle<_NodeType, _Alloc, __map_node_handle_specifics>;

template <class _Iterator, class _NodeType>
struct __insert_return_type {
  _Iterator position;
  bool inserted;
  _NodeType node;
};

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_CONTAINERS_NODE_HANDLE_H_
