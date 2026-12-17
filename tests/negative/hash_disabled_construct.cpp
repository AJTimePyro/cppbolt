#include <functional>

struct S {};

int main() {
  std::hash<S> h;
  (void)h;
  return 0;
}
