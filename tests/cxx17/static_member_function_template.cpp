// Static member function templates: deduction, explicit arguments, the
// `template` disambiguator, enclosing class template parameters, overload
// resolution, variadic arguments and explicit arguments on member access.
#include <cstdio>

struct Factory {
  template <class T> static T make(T x) { return x + 1; }
  template <class T> static void show(T x) { std::printf("show=%d\n", (int)x); }
  template <class T> static void show(T* x) { std::printf("ptr=%d\n", (int)*x); }
  template <class T, class... Rest> static int sum(T x, Rest... rest) {
    return (int)x + Factory::sum(rest...);
  }
  template <class T> static int sum(T x) { return (int)x; }
};

template <class T> struct Boxed {
  template <class U> static U convert(U x) { return x + 2; }
};

struct Member {
  template <class T> T add(T x) { return x + 3; }
};

template <class X> void generic() {
  Factory::template show<X>(7);
  X v = Boxed<X>::template convert<X>(8);
  std::printf("boxed=%d\n", (int)v);
}

int main() {
  std::printf("make=%d\n", (int)Factory::make(1));
  std::printf("make=%d\n", (int)Factory::make<double>(2));
  Factory::show(3);
  int n = 4;
  Factory::show(&n);
  generic<int>();
  std::printf("sum=%d\n", Factory::sum(1, 2, 3));
  Member m;
  std::printf("member=%d\n", m.add<int>(5));
  return 0;
}
