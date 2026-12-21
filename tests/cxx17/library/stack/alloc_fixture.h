#pragma once

// Stateful allocator shared by the stack allocator-constructor tests.

#include <cstddef>
#include <memory>

struct AllocState {
  int allocs;
};

template <class T>
struct test_allocator {
  typedef T value_type;
  AllocState* state;
  explicit test_allocator(AllocState* s = nullptr) : state(s) {}
  test_allocator(const test_allocator& o) : state(o.state) {}
  template <class U>
  test_allocator(const test_allocator<U>& o) : state(o.state) {}
  template <class U>
  struct rebind {
    typedef test_allocator<U> other;
  };
  T* allocate(std::size_t n) {
    ++state->allocs;
    return std::allocator<T>().allocate(n);
  }
  void deallocate(T* p, std::size_t n) { std::allocator<T>().deallocate(p, n); }
  template <class U>
  bool operator==(const test_allocator<U>& o) const {
    return state == o.state;
  }
  template <class U>
  bool operator!=(const test_allocator<U>& o) const {
    return state != o.state;
  }
};
