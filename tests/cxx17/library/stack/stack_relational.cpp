#include <cstdio>
#include <stack>

int equal_checks() {
  std::stack<int> a;
  std::stack<int> b;
  a.push(1);
  a.push(2);
  b.push(1);
  b.push(2);
  int failures = 0;
  if (!(a == b)) ++failures;
  if (a != b) ++failures;
  if (a < b) ++failures;
  if (a > b) ++failures;
  if (!(a <= b)) ++failures;
  if (!(a >= b)) ++failures;
  return failures;
}

int main() {
  int failures = equal_checks();
  std::printf("stack_relational=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
