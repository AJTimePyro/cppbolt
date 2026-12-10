#include <cstdio>
#include <stack>

typedef std::stack<int> Inner;

int main() {
  int failures = 0;
  Inner inner;
  inner.push(7);
  std::stack<Inner> outer;
  outer.push(inner);
  if (outer.top().top() != 7) ++failures;
  outer.pop();
  if (!outer.empty()) ++failures;
  std::printf("stack_nested=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
