// A dependent alias used as a template argument must be normalized before
// member lookup and partial-specialization matching ([temp.alias]/2,
// [temp.dep.type]/9, [temp.class.spec.match]).
#include <cstdio>
#include <memory>

// Alias argument to a class template whose member is looked up
// (pointer_traits<__alloc_traits::void_pointer>::rebind).
template <class A>
struct via_allocator_traits {
  using void_pointer = typename std::allocator_traits<A>::void_pointer;
  using rebound = typename std::pointer_traits<void_pointer>::template rebind<int>;
  static int run() {
    int target = 1;
    rebound value = &target;
    return *value;
  }
};

// Alias argument passed through another class template's parameter.
template <class T, class V>
struct node {
  using rebound = typename std::pointer_traits<V>::template rebind<int>;
  static int run() {
    int target = 2;
    rebound value = &target;
    return *value;
  }
};

template <class A>
struct via_helper {
  using traits = std::allocator_traits<A>;
  using void_pointer = typename traits::void_pointer;
  static int run() { return node<int, void_pointer>::run(); }
};

// Multi-level alias chain held in class-scope typedefs.
template <class A>
struct via_class_scope_aliases {
  using traits = std::allocator_traits<A>;
  using rebind_alloc = typename traits::template rebind_alloc<int>;
  using rebound_traits = std::allocator_traits<rebind_alloc>;
  using pointer = typename rebound_traits::pointer;
  using element = typename std::pointer_traits<pointer>::element_type;
  static int run() {
    element value = 3;
    return value;
  }
};

// Naming the intermediate specialization first keeps working.
template <class P>
struct alias_first {
  using traits = std::pointer_traits<P>;
  using element = typename traits::element_type;
  static int run() {
    element value = 4;
    return value;
  }
};

template <class A>
struct via_alias_first {
  using pointer = typename std::allocator_traits<A>::pointer;
  static int run() { return alias_first<pointer>::run(); }
};

int main() {
  std::printf("%d %d %d %d\n",
              via_allocator_traits<std::allocator<int>>::run(),
              via_helper<std::allocator<int>>::run(),
              via_class_scope_aliases<std::allocator<int>>::run(),
              via_alias_first<std::allocator<int>>::run());
  return 0;
}
