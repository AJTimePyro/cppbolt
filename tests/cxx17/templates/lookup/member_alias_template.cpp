// Member alias templates: plain classes, class templates, nested targets and
// the `template` disambiguator at the point of use.
#include <cstdio>

struct Plain {
  template <class U> using Alias = U;
};

template <class T> struct Holder {
  template <class U> struct Box { U value; };
  template <class U> using Nested = Box<U>;
};

template <class X> void use_holder() {
  typename Holder<X>::template Nested<int> box;
  box.value = 17;
  std::printf("holder=%d\n", box.value);
}

int main() {
  Plain::Alias<int> a = 5;
  std::printf("plain=%d\n", a);
  use_holder<double>();
  return 0;
}
