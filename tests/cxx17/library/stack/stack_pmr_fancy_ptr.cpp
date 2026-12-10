#include <cstdio>
#include <deque>
#include <memory>
#include <memory_resource>
#include <stack>
#include <vector>

#include "../vector/fancy_allocator.h"

typedef std::stack<int, std::pmr::deque<int> > Inner;

int main() {
  int failures = 0;

  FancyAlloc<int> fa(1);
  std::stack<int, std::vector<int, FancyAlloc<int> > > sv(fa);
  sv.push(1);
  sv.push(2);
  if (sv.top() != 2 || sv.size() != 2) ++failures;

  std::pmr::deque<int> pd;
  pd.push_back(4);
  std::stack<int, std::pmr::deque<int> > spd(pd);
  spd.push(5);
  if (spd.top() != 5) ++failures;

  std::pmr::vector<int> pv;
  std::stack<int, std::pmr::vector<int> > spv(pv);
  spv.push(6);
  if (spv.top() != 6) ++failures;

  Inner inner;
  inner.push(7);
  std::stack<Inner, std::pmr::deque<Inner> > outer;
  outer.push(inner);
  if (outer.top().top() != 7) ++failures;
  outer.pop();
  if (!outer.empty()) ++failures;

  std::printf("stack_pmr_fancy_ptr=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
