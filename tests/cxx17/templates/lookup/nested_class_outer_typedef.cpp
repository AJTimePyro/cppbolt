// A nested class's members are looked up in its own scope and in the
// enclosing class scopes, so an outer class-scope typedef resolves inside it
// ([basic.scope.class]/1, [class.nest]/1).
#include <cstdio>

template <class T> struct A {
  template <class U> struct N { U u; N(U v) : u(v) {} };
  typedef N<T> NT;
  struct I {
    NT make(int v) { return NT{v}; }
    N<T> direct(T v) { return N<T>{v}; }
  };
};

int main() {
  A<int>::I i;
  auto n = i.make(6);
  std::printf("u=%d\n", n.u);
  auto d = i.direct(7);
  std::printf("direct=%d\n", d.u);
  return 0;
}
