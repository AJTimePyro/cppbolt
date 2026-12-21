#include <cstdio>
#include <deque>
#include <stack>

struct StackSub : std::stack<int> {
  int peek_top() { return this->c.back(); }
  int peek_top_unqualified() { return c.back(); }
};

int main() {
  int failures = 0;
  StackSub s1;
  StackSub s2;
  s1.push(1);
  s1.push(2);
  s2.push(1);
  s2.push(2);
  if (s1.peek_top() != 2 || s1.peek_top_unqualified() != 2) ++failures;
  if (!(s1 == s2)) ++failures;
  s2.push(3);
  if (!(s1 < s2)) ++failures;
  std::printf("stack_subclass=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
