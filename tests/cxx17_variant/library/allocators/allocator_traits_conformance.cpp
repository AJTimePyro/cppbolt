#include <memory>
#include <cstdio>
int constructed = 0, allocated = 0;
template<class T> struct A : std::allocator<T> {
  template<class U> struct rebind { using other = A<U>; };
  T* allocate(size_t n) { return std::allocator<T>::allocate(n); }
  T* allocate(size_t n, const void*) & { ++allocated; return allocate(n); }
  void construct(T* p, int n) & { ++constructed; ::new (p) T(n); }
};
int main() {
  A<int> a;
  auto p = std::allocator_traits<A<int>>::allocate(a, 1, nullptr);
  std::allocator_traits<A<int>>::construct(a, p, 3);
  printf("%d %d\n", allocated, constructed);
  std::allocator_traits<A<int>>::deallocate(a, p, 1);
}
