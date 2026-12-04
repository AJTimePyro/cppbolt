#include <vector>
#include <cstdio>
int allocations = 0;
int live = 0;
int count = -1;
template<class T> struct A : std::allocator<T> {
  template<class U> struct rebind { using other = A<U>; };
  int label;
  explicit A(int n = 0) : label(n) {}
  T* allocate(size_t n) { auto p = std::allocator<T>::allocate(n); ++allocations; return p; }
  void deallocate(T* p, size_t n) { std::allocator<T>::deallocate(p, n); --allocations; }
  bool operator==(const A& o) const { return label == o.label; }
  bool operator!=(const A& o) const { return !(*this == o); }
};
struct X {
  X(){ ++live; }
  X(const X&) { if (count-- == 0) throw 3; ++live; }
  X(X&&) { if (count-- == 0) throw 3; ++live; }
  ~X() { --live; }
};
int main() {
  X src[3];
  count = 1;
  try { std::vector<X,A<X>> dst(src, src + 3, A<X>(1)); } catch (int) {}
  printf("range allocations %d; live %d\n", allocations, live);
  count = -1;
  {
    std::vector<X,A<X>> src(3, A<X>(1));
    count = 1;
    try { std::vector<X,A<X>> dst(std::move(src), A<X>(2)); } catch (int) {}
  }
  printf("move allocations %d; live %d\n", allocations, live);
}
