#include <deque>
#include <stack>

int main() {
  std::stack<int, std::deque<double> > s;
  s.push(1);
  return 0;
}
