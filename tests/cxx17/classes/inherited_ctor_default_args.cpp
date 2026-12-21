#include <cstdio>

struct B {
  int a;
  int b;
  B(int x, int y = 10) : a(x), b(y) {}
  B() : a(0), b(0) {}
};

struct D : B {
  using B::B;
};

int main() {
  D d(5);
  D e(1, 2);
  std::printf("%d %d %d %d\n", d.a, d.b, e.a, e.b);
}
