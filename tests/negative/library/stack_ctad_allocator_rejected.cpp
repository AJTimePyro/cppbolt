#include <memory>
#include <stack>

int main() {
  std::allocator<int> alloc;
  std::stack s(alloc);
  return 0;
}
