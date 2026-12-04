// Dependent nested class templates: the qualifier's base is a template
// parameter, with and without the `template` disambiguator.
#include <cstdio>

struct Outer {
  template <class T> struct Inner { T value; };
};

template <class X> void plain() {
  typename X::template Inner<int> a;
  a.value = 11;
  std::printf("plain=%d\n", a.value);
}

template <class X> void disambiguated() {
  typename X::template Inner<int> a;
  a.value = 22;
  std::printf("disambiguated=%d\n", a.value);
}

template <class X, class U> void nested_arg() {
  typename X::template Inner<U> a;
  a.value = 33;
  std::printf("nested_arg=%d\n", (int)a.value);
}

int main() {
  plain<Outer>();
  disambiguated<Outer>();
  nested_arg<Outer, double>();
  return 0;
}
