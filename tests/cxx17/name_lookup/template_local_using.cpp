#include <cstdio>
#include <utility>

struct C {
  int v;
};

template <class X>
void pair_swap(X& a, X& b) {
  using std::swap;
  swap(a, b);
}

int main() {
  C a = {1};
  C b = {2};
  pair_swap(a, b);
  std::printf("template_local_using=%d\n", a.v == 2 && b.v == 1 ? 1 : 0);
  return 0;
}
