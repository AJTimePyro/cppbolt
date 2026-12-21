#include <cstdio>

void h(int) noexcept;

void g(int x) noexcept(noexcept(h(x))) {}

int main() {
  std::printf("parameter_noexcept=%d\n", (int)noexcept(g(1)));
  return 0;
}
