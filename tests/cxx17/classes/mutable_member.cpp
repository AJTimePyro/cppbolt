#include <cstdio>

struct S {
  mutable int x;
  int y;
};

int main() {
  S s;
  s.x = 1;
  s.y = 2;
  const S* p = &s;
  p->x = 10;
  const S& r = s;
  std::printf("x=%d y=%d size=%d\n", r.x, r.y, (int)sizeof(S));
}
