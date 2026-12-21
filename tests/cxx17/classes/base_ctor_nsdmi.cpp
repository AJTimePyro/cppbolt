#include <cstdio>

struct B {
  int b;
  B(int v) : b(v) {}
};

struct D : B {
  int x = 5;
  D() : B(1) {}
};

int main() {
  D d;
  std::printf("b=%d x=%d\n", d.b, d.x);
}
