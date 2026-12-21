#include <cstdio>
#include <deque>
#include <memory_resource>
#include <stack>

typedef std::stack<int, std::pmr::deque<int> > Inner;

int main() {
  int failures = 0;
  Inner inner;
  inner.push(7);
  std::stack<Inner, std::deque<Inner> > outer;
  outer.push(inner);
  if (outer.top().top() != 7) ++failures;
  outer.pop();
  if (!outer.empty()) ++failures;
  std::printf("stack_pmr_nested=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
