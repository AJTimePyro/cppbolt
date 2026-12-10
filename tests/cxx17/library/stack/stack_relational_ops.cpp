#include <cstdio>
#include <stack>

int main() {
  std::stack<int> a;
  std::stack<int> b;
  a.push(1);
  a.push(2);
  b.push(1);
  b.push(2);
  b.push(3);
  int failures = 0;
  if (a > b) ++failures;
  if (!(a <= b)) ++failures;
  if (a >= b) ++failures;
  std::printf("stack_relational_ops=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
