#include <cstdio>
#include <stack>
#include <vector>

#include "../vector/fancy_allocator.h"

int main() {
  int failures = 0;
  FancyAlloc<int> fa(1);
  std::stack<int, std::vector<int, FancyAlloc<int> > > sv(fa);
  sv.push(1);
  sv.push(2);
  if (sv.top() != 2 || sv.size() != 2) ++failures;
  std::printf("stack_fancy_ptr=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
