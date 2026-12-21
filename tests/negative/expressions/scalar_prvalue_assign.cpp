#include <vector>

int make_i() { return 0; }

int main() {
  make_i() = 1;
  const std::vector<bool> cvb = {true};
  cvb.back() = false;
  return 0;
}
