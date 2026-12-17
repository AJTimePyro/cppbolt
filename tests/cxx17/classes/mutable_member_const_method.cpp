#include <cstdio>

struct S {
  alignas(8) mutable int a;
  int c;
  void set() const { a = 1; }
};

int main() {
  const S s{};
  s.set();
  const S* p = &s;
  p->a = 5;
  std::printf("a=%d c=%d size=%d align=%d\n", s.a, s.c, (int)sizeof(S), (int)alignof(S));
}
