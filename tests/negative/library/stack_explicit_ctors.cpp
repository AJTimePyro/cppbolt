#include <deque>
#include <memory>
#include <stack>

int main() {
  std::deque<int> dq;
  std::stack<int> s = dq;
  return 0;
}
