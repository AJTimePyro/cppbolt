#include <cstdio>
#include <type_traits>

int main() {
  std::printf("%d\n", std::is_same<int, int>::value ? 1 : 0);
  return !std::is_same<int, int>::value;
}
