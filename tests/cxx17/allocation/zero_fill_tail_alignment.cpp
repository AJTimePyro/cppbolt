#include <cstdio>
#include <vector>

struct Empty {};

int main() {
  std::vector<Empty> v(1);
  Empty* p = new Empty;
  std::printf("zero_fill_tail_alignment=%d\n", (int)v.size() + (p != nullptr));
  delete p;
  return 0;
}
