// Distinct specializations must keep distinct bodies even when their
// instantiated parameter signatures are identical. Exercise both orders,
// static and non-static members, deduced and explicit arguments.
#include <cstdio>

struct Static {
  template <class T> static void f(T*) { std::printf("sptr\n"); }
  template <class T> static void f(T) { std::printf("sval\n"); }
};

struct Object {
  template <class T> void f(T*) { std::printf("optr\n"); }
  template <class T> void f(T) { std::printf("oval\n"); }
};

struct Qualified {
  template <class T> int f(T) { return 1; }
  template <class T> int f(T) const { return 2; }
  template <class T> int g(T) & { return 3; }
  template <class T> int g(T) && { return 4; }
};

template <class T> struct Holder {
  template <class U> static int id(U) { return 1; }
  template <class U> static int id(U*) { return 2; }
};

int main() {
  int x = 0;
  Static::f(&x);
  Static::f<int*>(&x);
  Static::f(x);
  Static::f<int>(x);
  Static::f<int*>(&x);
  Static::f(&x);

  Object o;
  o.f(&x);
  o.f<int*>(&x);
  o.f(x);
  o.f<int>(x);
  o.f<int*>(&x);
  o.f(&x);

  Qualified q;
  const Qualified cq;
  std::printf("qualified=%d %d %d %d\n", q.f(1), cq.f(1), q.g(1), Qualified().g(1));
  std::printf("const_explicit=%d %d\n", q.f<int>(1), cq.f<int>(1));
  std::printf("ref_explicit=%d %d\n", q.g<int>(1), Qualified().g<int>(1));
  std::printf("holder=%d %d\n", Holder<double>::id(&x), Holder<double>::id<int*>(&x));
  return 0;
}
