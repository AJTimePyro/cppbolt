#include <cstdio>

struct B {
  int x;
  B(int v) : x(v) {}
  B() : x(0) {}
};

struct D : B {
  using B::B;
};

int main() {
  D d(5);
  D e;
  std::printf("%d %d\n", d.x, e.x);
}
