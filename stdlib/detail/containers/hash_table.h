// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the cppbolt project.
//
// A node-based chained hash table behind unordered_map and unordered_multimap.
// It follows the interface shape of libc++'s __hash_table, but the storage and
// algorithms are written for the subset of C++ that cppbolt compiles: no
// unions, no goto and no [[no_unique_address]]. See docs/stdlib/unordered_map.md
// for the deviations from the upstream implementation.
//
//===----------------------------------------------------------------------===//

#ifndef _MINI_STL_DETAIL_CONTAINERS_HASH_TABLE_H_
#define _MINI_STL_DETAIL_CONTAINERS_HASH_TABLE_H_

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <initializer_list>
#include <utility>
#include <memory>
#include <functional>
#include <limits>
#include <algorithm>
#include <new>
#include <stdexcept>
#include <type_traits>
#include <detail/memory/allocator_traits.h>
#include <detail/memory/addressof.h>
#include <detail/memory/pointer_traits.h>
#include <detail/memory/construct_at.h>
#include <detail/memory/to_address.h>
#include <detail/functional/hash.h>
#include <detail/functional/next_prime.h>
#include <detail/math/rounding_functions.h>
#include <detail/bit/countl.h>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Value>
struct __hash_node {
  typedef _Value value_type;

  __hash_node* __next_;
  __hash_node* __prev_;
  __hash_node* __bucket_next_;
  size_t __hash_;
  alignas(_Value) char __buffer_[sizeof(_Value)];

  _Value& __get_value() { return *std::launder(reinterpret_cast<_Value*>(&__buffer_[0])); }
  const _Value& __get_value() const {
    return *std::launder(reinterpret_cast<const _Value*>(&__buffer_[0]));
  }
};

template <class _Node, class _Value, bool _Const>
class __hash_iterator {
public:
  _Node* __node_;

  typedef forward_iterator_tag iterator_category;
  typedef _Value value_type;
  typedef ptrdiff_t difference_type;
  typedef __conditional_t<_Const, const _Value&, _Value&> reference;
  typedef __conditional_t<_Const, const _Value*, _Value*> pointer;

  __hash_iterator() noexcept : __node_(nullptr) {}
  explicit __hash_iterator(_Node* __node) noexcept : __node_(__node) {}
  __hash_iterator(const __hash_iterator<_Node, _Value, false>& __other) noexcept
      : __node_(__other.__node_) {}

  reference operator*() const { return __node_->__get_value(); }
  pointer operator->() const { return std::addressof(__node_->__get_value()); }

  __hash_iterator& operator++() {
    __node_ = __node_->__next_;
    return *this;
  }
  __hash_iterator operator++(int) {
    __hash_iterator __t(*this);
    ++(*this);
    return __t;
  }

  friend bool operator==(const __hash_iterator& __x, const __hash_iterator& __y) {
    return __x.__node_ == __y.__node_;
  }
  friend bool operator!=(const __hash_iterator& __x, const __hash_iterator& __y) {
    return !(__x == __y);
  }

  template <class, class, bool> friend class __hash_iterator;
  template <class, class, class, class, class> friend class __hash_table;
};

template <class _Node, class _Value, bool _Const>
class __hash_local_iterator {
public:
  _Node* __node_;

  typedef forward_iterator_tag iterator_category;
  typedef _Value value_type;
  typedef ptrdiff_t difference_type;
  typedef __conditional_t<_Const, const _Value&, _Value&> reference;
  typedef __conditional_t<_Const, const _Value*, _Value*> pointer;

  __hash_local_iterator() noexcept : __node_(nullptr) {}
  explicit __hash_local_iterator(_Node* __node) noexcept : __node_(__node) {}
  __hash_local_iterator(const __hash_local_iterator<_Node, _Value, false>& __other) noexcept
      : __node_(__other.__node_) {}

  reference operator*() const { return __node_->__get_value(); }
  pointer operator->() const { return std::addressof(__node_->__get_value()); }

  __hash_local_iterator& operator++() {
    __node_ = __node_->__bucket_next_;
    return *this;
  }
  __hash_local_iterator operator++(int) {
    __hash_local_iterator __t(*this);
    ++(*this);
    return __t;
  }

  friend bool operator==(const __hash_local_iterator& __x, const __hash_local_iterator& __y) {
    return __x.__node_ == __y.__node_;
  }
  friend bool operator!=(const __hash_local_iterator& __x, const __hash_local_iterator& __y) {
    return !(__x == __y);
  }

  template <class, class, bool> friend class __hash_local_iterator;
  template <class, class, class, class, class> friend class __hash_table;
};

template <class _Key, class _Tp, class _Hash, class _Equal, class _Alloc>
class __hash_table {
public:
  typedef _Key key_type;
  typedef _Tp mapped_type;
  typedef pair<const _Key, _Tp> value_type;
  typedef _Hash hasher;
  typedef _Equal key_equal;
  typedef _Alloc allocator_type;

private:
  typedef allocator_traits<allocator_type> __alloc_traits;
  typedef __hash_node<value_type> __node;

public:
  typedef typename __alloc_traits::pointer pointer;
  typedef typename __alloc_traits::const_pointer const_pointer;
  typedef value_type& reference;
  typedef const value_type& const_reference;
  typedef typename __alloc_traits::size_type size_type;
  typedef typename __alloc_traits::difference_type difference_type;

private:
  typedef __rebind_alloc<__alloc_traits, __node> __node_allocator;
  typedef allocator_traits<__node_allocator> __node_traits;
  typedef typename __node_traits::pointer __node_pointer;
  typedef __rebind_alloc<__alloc_traits, __node*> __bucket_allocator;
  typedef allocator_traits<__bucket_allocator> __bucket_traits;
  typedef typename __bucket_traits::pointer __bucket_pointer;

public:
  typedef __hash_iterator<__node, value_type, false> iterator;
  typedef __hash_iterator<__node, value_type, true> const_iterator;
  typedef __hash_local_iterator<__node, value_type, false> local_iterator;
  typedef __hash_local_iterator<__node, value_type, true> const_local_iterator;

private:
  __node* __first_;
  __node** __buckets_;
  size_type __bucket_count_;
  size_type __size_;
  float __max_load_factor_;
  hasher __hash_;
  key_equal __eq_;
  allocator_type __alloc_;
  __node_allocator __node_alloc_;
  __bucket_allocator __bucket_alloc_;

public:
  __hash_table()
      : __first_(nullptr),
        __buckets_(nullptr),
        __bucket_count_(0),
        __size_(0),
        __max_load_factor_(1.0f),
        __hash_(),
        __eq_(),
        __alloc_(),
        __node_alloc_(),
        __bucket_alloc_() {}

  explicit __hash_table(const allocator_type& __a)
      : __first_(nullptr),
        __buckets_(nullptr),
        __bucket_count_(0),
        __size_(0),
        __max_load_factor_(1.0f),
        __hash_(),
        __eq_(),
        __alloc_(__a),
        __node_alloc_(__a),
        __bucket_alloc_(__a) {}

  __hash_table(size_type __n, const hasher& __hf = hasher(),
               const key_equal& __eql = key_equal(),
               const allocator_type& __a = allocator_type())
      : __first_(nullptr),
        __buckets_(nullptr),
        __bucket_count_(0),
        __size_(0),
        __max_load_factor_(1.0f),
        __hash_(__hf),
        __eq_(__eql),
        __alloc_(__a),
        __node_alloc_(__a),
        __bucket_alloc_(__a) {
    if (__n)
      __rehash(__n);
  }

  __hash_table(const __hash_table& __u)
      : __first_(nullptr),
        __buckets_(nullptr),
        __bucket_count_(0),
        __size_(0),
        __max_load_factor_(__u.__max_load_factor_),
        __hash_(__u.__hash_),
        __eq_(__u.__eq_),
        __alloc_(__alloc_traits::select_on_container_copy_construction(__u.__alloc_)),
        __node_alloc_(__alloc_),
        __bucket_alloc_(__alloc_) {
    __copy_construct(__u);
  }

  __hash_table(__hash_table&& __u) noexcept
      : __first_(__u.__first_),
        __buckets_(__u.__buckets_),
        __bucket_count_(__u.__bucket_count_),
        __size_(__u.__size_),
        __max_load_factor_(__u.__max_load_factor_),
        __hash_(static_cast<hasher&&>(__u.__hash_)),
        __eq_(static_cast<key_equal&&>(__u.__eq_)),
        __alloc_(static_cast<allocator_type&&>(__u.__alloc_)),
        __node_alloc_(static_cast<__node_allocator&&>(__u.__node_alloc_)),
        __bucket_alloc_(static_cast<__bucket_allocator&&>(__u.__bucket_alloc_)) {
    __u.__first_ = nullptr;
    __u.__buckets_ = nullptr;
    __u.__bucket_count_ = 0;
    __u.__size_ = 0;
  }

  ~__hash_table() { __destroy_all(); }

  __hash_table& operator=(const __hash_table& __u) {
    if (this != &__u) {
      __hash_table __tmp(__u);
      __swap(__tmp);
    }
    return *this;
  }

  __hash_table& operator=(__hash_table&& __u) noexcept {
    if (this != &__u) {
      __destroy_all();
      __first_ = __u.__first_;
      __buckets_ = __u.__buckets_;
      __bucket_count_ = __u.__bucket_count_;
      __size_ = __u.__size_;
      __max_load_factor_ = __u.__max_load_factor_;
      __hash_ = static_cast<hasher&&>(__u.__hash_);
      __eq_ = static_cast<key_equal&&>(__u.__eq_);
      __alloc_ = static_cast<allocator_type&&>(__u.__alloc_);
      __node_alloc_ = static_cast<__node_allocator&&>(__u.__node_alloc_);
      __bucket_alloc_ = static_cast<__bucket_allocator&&>(__u.__bucket_alloc_);
      __u.__first_ = nullptr;
      __u.__buckets_ = nullptr;
      __u.__bucket_count_ = 0;
      __u.__size_ = 0;
    }
    return *this;
  }

  allocator_type get_allocator() const noexcept { return __alloc_; }
  hasher hash_function() const { return __hash_; }
  key_equal key_eq() const { return __eq_; }

  iterator begin() noexcept { return iterator(__first_); }
  iterator end() noexcept { return iterator(); }
  const_iterator begin() const noexcept { return const_iterator(__first_); }
  const_iterator end() const noexcept { return const_iterator(); }
  const_iterator cbegin() const noexcept { return const_iterator(__first_); }
  const_iterator cend() const noexcept { return const_iterator(); }

  local_iterator begin(size_type __n) {
    return local_iterator(__n < __bucket_count_ ? __buckets_[__n] : nullptr);
  }
  local_iterator end(size_type) { return local_iterator(); }
  const_local_iterator begin(size_type __n) const {
    return const_local_iterator(__n < __bucket_count_ ? __buckets_[__n] : nullptr);
  }
  const_local_iterator end(size_type) const { return const_local_iterator(); }

  bool empty() const noexcept { return __size_ == 0; }
  size_type size() const noexcept { return __size_; }
  size_type max_size() const noexcept { return __node_traits::max_size(__node_alloc_); }

  void clear() noexcept {
    __destroy_all_nodes();
    for (size_type __i = 0; __i < __bucket_count_; ++__i)
      __buckets_[__i] = nullptr;
    __size_ = 0;
  }

  size_type bucket_count() const noexcept { return __bucket_count_; }
  size_type max_bucket_count() const noexcept { return max_size(); }
  size_type bucket_size(size_type __n) const {
    size_type __r = 0;
    for (__node* __p = __n < __bucket_count_ ? __buckets_[__n] : nullptr; __p;
         __p = __p->__bucket_next_)
      ++__r;
    return __r;
  }
  size_type bucket(const key_type& __k) const {
    return __bucket_count_ == 0 ? 0
                               : static_cast<size_type>(__hash_(__k)) % __bucket_count_;
  }
  float load_factor() const noexcept {
    return __bucket_count_ == 0 ? 0.f : float(__size_) / __bucket_count_;
  }
  float max_load_factor() const noexcept { return __max_load_factor_; }
  void max_load_factor(float __mlf) {
    if (__mlf > 0)
      __max_load_factor_ = __mlf;
  }

  void rehash(size_type __n) {
    size_type __target = __n;
    if (__target < __size_ / __max_load_factor_)
      __target = static_cast<size_type>(__math::ceil(float(__size_) / __max_load_factor_));
    if (__target == 0 && __size_ != 0)
      __target = 1;
    if (__target == 1)
      __target = 2;
    else if ((__target & (__target - 1)) != 0)
      __target = std::__next_prime(__target);
    if (__target != __bucket_count_)
      __do_rehash(__target);
  }

  void reserve(size_type __n) {
    rehash(static_cast<size_type>(__math::ceil(float(__n) / __max_load_factor_)));
  }

  pair<iterator, bool> insert(const value_type& __v) { return __emplace_unique(__v); }
  pair<iterator, bool> insert(value_type&& __v) { return __emplace_unique(static_cast<value_type&&>(__v)); }
  iterator insert(const_iterator, const value_type& __v) { return insert(__v).first; }
  iterator insert(const_iterator, value_type&& __v) { return insert(static_cast<value_type&&>(__v)).first; }

  template <class _InputIterator>
  void insert(_InputIterator __first, _InputIterator __last) {
    for (; __first != __last; ++__first)
      insert(*__first);
  }

  void insert(initializer_list<value_type> __il) { insert(__il.begin(), __il.end()); }

  template <class... _Args>
  pair<iterator, bool> emplace(_Args&&... __args) {
    return __emplace_unique(static_cast<_Args&&>(__args)...);
  }

  iterator erase(const_iterator __p) {
    __node* __n = __p.__node_;
    iterator __r(__n->__next_);
    __unlink(__n);
    __destroy_node(__n);
    --__size_;
    return __r;
  }

  size_type erase(const key_type& __k) {
    pair<__node*, __node*> __found = __find_pair(__k);
    if (__found.first == nullptr)
      return 0;
    __node* __next = __found.second;
    __unlink(__found.first);
    __destroy_node(__found.first);
    --__size_;
    (void)__next;
    return 1;
  }

  iterator erase(const_iterator __first, const_iterator __last) {
    __node* __last_node = __last.__node_;
    __node* __p = __first.__node_;
    while (__p != __last_node) {
      __node* __next = __p->__next_;
      __unlink(__p);
      __destroy_node(__p);
      --__size_;
      __p = __next;
    }
    return iterator(__last_node);
  }

  iterator find(const key_type& __k) { return iterator(__find_pair(__k).first); }
  const_iterator find(const key_type& __k) const { return const_iterator(__find_pair(__k).first); }
  size_type count(const key_type& __k) const { return __find_pair(__k).first ? 1 : 0; }

  pair<iterator, iterator> equal_range(const key_type& __k) {
    __node* __n = __find_pair(__k).first;
    return pair<iterator, iterator>(iterator(__n), iterator(__n ? __n->__next_ : nullptr));
  }
  pair<const_iterator, const_iterator> equal_range(const key_type& __k) const {
    __node* __n = __find_pair(__k).first;
    return pair<const_iterator, const_iterator>(const_iterator(__n),
                                                const_iterator(__n ? __n->__next_ : nullptr));
  }

  mapped_type& at(const key_type& __k) {
    __node* __n = __find_pair(__k).first;
    if (__n == nullptr)
      __throw_at_out_of_range();
    value_type& __v = __n->__get_value();
    return __v.second;
  }
  const mapped_type& at(const key_type& __k) const {
    __node* __n = __find_pair(__k).first;
    if (__n == nullptr)
      __throw_at_out_of_range();
    value_type& __v = __n->__get_value();
    return __v.second;
  }

  mapped_type& operator[](const key_type& __k) {
    pair<iterator, bool> __r = __emplace_unique(__k, mapped_type());
    return (*__r.first).second;
  }
  mapped_type& operator[](key_type&& __k) {
    pair<iterator, bool> __r = __emplace_unique(static_cast<key_type&&>(__k), mapped_type());
    return (*__r.first).second;
  }

  void swap(__hash_table& __u) noexcept {
    std::swap(__first_, __u.__first_);
    std::swap(__buckets_, __u.__buckets_);
    std::swap(__bucket_count_, __u.__bucket_count_);
    std::swap(__size_, __u.__size_);
    std::swap(__max_load_factor_, __u.__max_load_factor_);
    std::swap(__hash_, __u.__hash_);
    std::swap(__eq_, __u.__eq_);
    std::swap(__alloc_, __u.__alloc_);
    std::swap(__node_alloc_, __u.__node_alloc_);
    std::swap(__bucket_alloc_, __u.__bucket_alloc_);
  }

  bool __equal(const __hash_table& __u) const {
    if (__size_ != __u.__size_)
      return false;
    for (const_iterator __i = begin(); __i != end(); ++__i) {
      const_iterator __j = __u.find(__i->first);
      if (__j == __u.end() || !(__i->second == __j->second))
        return false;
    }
    return true;
  }

private:
  size_type __bucket_of(size_t __hash) const {
    return __bucket_count_ == 0 ? 0 : static_cast<size_type>(__hash % __bucket_count_);
  }

  __node* __allocate_node() {
    __node_pointer __p = __node_traits::allocate(__node_alloc_, 1);
    return std::__cppbolt_to_address(__p);
  }

  void __deallocate_node(__node* __n) {
    __node_traits::deallocate(__node_alloc_, pointer_traits<__node_pointer>::pointer_to(*__n), 1);
  }

  template <class... _Args>
  __node* __create_node(size_t __hash, _Args&&... __args) {
    __node* __n = __allocate_node();
    __n->__next_ = nullptr;
    __n->__prev_ = nullptr;
    __n->__bucket_next_ = nullptr;
    __n->__hash_ = __hash;
    __node_traits::construct(__node_alloc_, std::addressof(__n->__get_value()),
                             static_cast<_Args&&>(__args)...);
    return __n;
  }

  void __destroy_node(__node* __n) {
    __node_traits::destroy(__node_alloc_, std::addressof(__n->__get_value()));
    __deallocate_node(__n);
  }

  void __destroy_all_nodes() noexcept {
    __node* __p = __first_;
    while (__p) {
      __node* __next = __p->__next_;
      __destroy_node(__p);
      __p = __next;
    }
    __first_ = nullptr;
  }

  void __destroy_all() noexcept {
    __destroy_all_nodes();
    __deallocate_buckets();
    __size_ = 0;
  }

  void __deallocate_buckets() noexcept {
    if (__buckets_) {
      __bucket_traits::deallocate(
          __bucket_alloc_, pointer_traits<__bucket_pointer>::pointer_to(*__buckets_),
          __bucket_count_);
      __buckets_ = nullptr;
    }
    __bucket_count_ = 0;
  }

  void __do_rehash(size_type __n) {
    __bucket_pointer __b = __bucket_traits::allocate(__bucket_alloc_, __n);
    __node** __buckets = std::__cppbolt_to_address(__b);
    for (size_type __i = 0; __i < __n; ++__i)
      __buckets[__i] = nullptr;
    for (__node* __p = __first_; __p; __p = __p->__next_) {
      size_type __bucket = static_cast<size_type>(__p->__hash_ % __n);
      __p->__bucket_next_ = __buckets[__bucket];
      __buckets[__bucket] = __p;
    }
    __deallocate_buckets();
    __buckets_ = __buckets;
    __bucket_count_ = __n;
  }

  void __copy_construct(const __hash_table& __u) {
    if (__u.__bucket_count_)
      __do_rehash(__u.__bucket_count_);
    for (const_iterator __i = __u.begin(); __i != __u.end(); ++__i) {
      __emplace_unique(*__i);
    }
  }

  void __link(__node* __n) {
    __n->__prev_ = nullptr;
    __n->__next_ = __first_;
    if (__first_)
      __first_->__prev_ = __n;
    __first_ = __n;
    size_type __bucket = __bucket_of(__n->__hash_);
    __n->__bucket_next_ = __buckets_[__bucket];
    __buckets_[__bucket] = __n;
  }

  void __unlink(__node* __n) {
    if (__n->__prev_)
      __n->__prev_->__next_ = __n->__next_;
    else
      __first_ = __n->__next_;
    if (__n->__next_)
      __n->__next_->__prev_ = __n->__prev_;
    size_type __bucket = __bucket_of(__n->__hash_);
    if (__buckets_[__bucket] == __n) {
      __buckets_[__bucket] = __n->__bucket_next_;
    } else {
      for (__node* __p = __buckets_[__bucket]; __p; __p = __p->__bucket_next_) {
        if (__p->__bucket_next_ == __n) {
          __p->__bucket_next_ = __n->__bucket_next_;
          break;
        }
      }
    }
  }

  static void __throw_at_out_of_range() {
#if _LIBCPP_HAS_EXCEPTIONS
    throw out_of_range("unordered_map::at");
#else
    __throw_out_of_range("unordered_map::at");
#endif
  }

  // Returns the matching node and the node after it, or (nullptr, nullptr).
  pair<__node*, __node*> __find_pair(const key_type& __k) const {
    if (__bucket_count_ == 0)
      return pair<__node*, __node*>(nullptr, nullptr);
    size_t __hash = __hash_(__k);
    size_type __bucket = __bucket_of(__hash);
    for (__node* __p = __buckets_[__bucket]; __p; __p = __p->__bucket_next_) {
      if (__p->__hash_ == __hash && __eq_(__p->__get_value().first, __k))
        return pair<__node*, __node*>(__p, __p->__next_);
    }
    return pair<__node*, __node*>(nullptr, nullptr);
  }

  template <class... _Args>
  pair<iterator, bool> __emplace_unique(_Args&&... __args) {
    __node* __tmp = __create_node(0, static_cast<_Args&&>(__args)...);
    size_t __hash = __hash_(__tmp->__get_value().first);
    __tmp->__hash_ = __hash;
    if (__bucket_count_ != 0) {
      size_type __bucket = __bucket_of(__hash);
      for (__node* __p = __buckets_[__bucket]; __p; __p = __p->__bucket_next_) {
        if (__p->__hash_ == __hash && __eq_(__p->__get_value().first, __tmp->__get_value().first)) {
          iterator __r(__p);
          __destroy_node(__tmp);
          return pair<iterator, bool>(__r, false);
        }
      }
    }
    if (__bucket_count_ == 0 || __size_ + 1 > __bucket_count_ * __max_load_factor_) {
      size_type __target = 2 * __bucket_count_ + (__bucket_count_ == 0);
      size_type __needed =
          static_cast<size_type>(__math::ceil(float(__size_ + 1) / __max_load_factor_));
      __do_rehash(__target < __needed ? __needed : __target);
    }
    __link(__tmp);
    ++__size_;
    return pair<iterator, bool>(iterator(__tmp), true);
  }

  void __swap(__hash_table& __u) noexcept { swap(__u); }
};

template <class _Key, class _Tp, class _Hash, class _Equal, class _Alloc>
inline void swap(__hash_table<_Key, _Tp, _Hash, _Equal, _Alloc>& __x,
                 __hash_table<_Key, _Tp, _Hash, _Equal, _Alloc>& __y) noexcept {
  __x.swap(__y);
}

template <class _Key, class _Tp, class _Hash, class _Equal, class _Alloc>
inline bool operator==(const __hash_table<_Key, _Tp, _Hash, _Equal, _Alloc>& __x,
                       const __hash_table<_Key, _Tp, _Hash, _Equal, _Alloc>& __y) {
  return __x.__equal(__y);
}

template <class _Key, class _Tp, class _Hash, class _Equal, class _Alloc>
inline bool operator!=(const __hash_table<_Key, _Tp, _Hash, _Equal, _Alloc>& __x,
                       const __hash_table<_Key, _Tp, _Hash, _Equal, _Alloc>& __y) {
  return !(__x == __y);
}

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_CONTAINERS_HASH_TABLE_H_
