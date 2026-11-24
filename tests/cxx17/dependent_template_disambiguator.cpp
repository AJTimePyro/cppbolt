// The `template` and `typename` disambiguators in dependent qualified names,
// in type, expression and nested-alias positions.
#include <cstdio>

struct Holder {
  template <class T> struct Box { T value; };
  template <class T> using Alias = Box<T>;
  template <class T> static T make(T x) { return x + 1; }
};

template <class X> void use_type() {
  typename X::template Box<int> box;
  box.value = 9;
  std::printf("box=%d\n", box.value);
  typename X::template Alias<double> alias;
  alias.value = 2.5;
  std::printf("alias=%g\n", alias.value);
}

template <class X> void use_expr() {
  int v = X::template make<int>(3);
  std::printf("make=%d\n", v);
}

int main() {
  use_type<Holder>();
  use_expr<Holder>();
  return 0;
}
