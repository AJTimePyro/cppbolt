#include <cstdio>

struct B {
  int x;
  B(int v) : x(v) {}
};

struct D : B {
  int y = 2;
  using B::B;
};

int main() {
  D d(7);
  std::printf("%d %d\n", d.x, d.y);
}
