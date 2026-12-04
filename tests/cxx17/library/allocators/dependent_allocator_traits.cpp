// Allocator-shaped independent test for the original compiler blockers:
// nested rebind templates, member alias templates and static member function
// templates called both with deduced and with explicit arguments.
#include <cstdio>

static char pool[1024];

template <class T> struct MyAlloc {
  typedef T value_type;
  int tag;
  MyAlloc(int t = 0) : tag(t) {}
  template <class U> struct rebind { typedef MyAlloc<U> other; };
  T* allocate(unsigned) { return (T*)pool; }
  void deallocate(T*, unsigned) {}
};

template <class A> struct MyTraits {
  template <class U> using rebind_alloc = typename A::template rebind<U>::other;
  template <class U, class V> static void construct(A&, U* p, V v) { *p = U(v); }
  template <class U> static void destroy(A&, U* p) { *p = U(0); }
};

template <class A, class U> void use(A& a, U* p) {
  typename MyTraits<A>::template rebind_alloc<U> rebound(5);
  std::printf("rebind_tag=%d\n", rebound.tag);
  MyTraits<A>::construct(a, p, 11);
  std::printf("construct=%d\n", (int)*p);
  MyTraits<A>::template construct<U>(a, p, 22);
  std::printf("construct_explicit=%d\n", (int)*p);
  MyTraits<A>::destroy(a, p);
  std::printf("destroy=%d\n", (int)*p);
}

int main() {
  MyAlloc<int> a(3);
  int* p = a.allocate(1);
  use(a, p);
  return 0;
}
