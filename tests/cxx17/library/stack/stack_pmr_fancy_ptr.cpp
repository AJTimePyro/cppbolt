#include <cstdio>
#include <deque>
#include <memory>
#include <memory_resource>
#include <stack>
#include <vector>

int main() {
  int failures = 0;

  std::pmr::deque<int> pd;
  pd.push_back(4);
  std::stack<int, std::pmr::deque<int> > spd(pd);
  spd.push(5);
  if (spd.top() != 5) ++failures;

  std::printf("stack_pmr_fancy_ptr=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
