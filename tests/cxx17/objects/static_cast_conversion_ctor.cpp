#include <cstdio>

struct Src { int v; };

struct Dst {
  int v;
  explicit Dst(int x) : v(x) {}
  Dst(const Src& s) : v(s.v + 1) { std::printf("Dst from Src\n"); }
};

int main() {
  Src s;
  s.v = 1;
  Dst d = static_cast<Dst>(s);
  std::printf("v=%d\n", d.v);
  return 0;
}
