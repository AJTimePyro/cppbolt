#include <cstdio>
#include <type_traits>

struct B {
  B() = delete;
  B(int) {}
};

struct D : B {};

struct Usable : B {
  Usable() : B(1) {}
};

int main() {
  std::printf("D dc=%d\n", (int)std::is_default_constructible<D>::value);
  std::printf("D cc=%d\n", (int)std::is_copy_constructible<D>::value);
  Usable u;
  (void)u;
}
