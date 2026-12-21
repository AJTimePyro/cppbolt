#include <cstdio>
#include <memory_resource>
#include <stack>
#include <vector>

int main() {
  int failures = 0;
  std::pmr::vector<int> pv;
  std::stack<int, std::pmr::vector<int> > spv(pv);
  spv.push(6);
  if (spv.top() != 6) ++failures;
  std::printf("stack_pmr_vector=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
