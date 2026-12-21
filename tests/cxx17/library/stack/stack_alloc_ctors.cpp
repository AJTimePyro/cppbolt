#include <cstdio>
#include <deque>
#include <memory>
#include <stack>

#include "alloc_fixture.h"

typedef std::deque<int, test_allocator<int> > C;
typedef std::stack<int, C> S;

int main() {
  int failures = 0;
  AllocState a1 = {0}, a2 = {0}, a3 = {0}, a4 = {0}, a5 = {0};

  test_allocator<int> alloc1(&a1);
  S q(alloc1);
  q.push(1);
  if (a1.allocs == 0) ++failures;

  test_allocator<int> alloc2(&a2);
  C cont(alloc2);
  for (int i = 0; i < 5; ++i) cont.push_back(i);
  test_allocator<int> alloc3(&a3);
  S q2(cont, alloc3);
  if (a3.allocs == 0) ++failures;
  if (q2.size() != 5) ++failures;
  for (int i = 4; i >= 0; --i) {
    if (q2.top() != i) ++failures;
    q2.pop();
  }

  test_allocator<int> alloc4(&a4);
  S q3(cont, alloc4);
  test_allocator<int> alloc5(&a5);
  S q4(q3, alloc5);
  if (a5.allocs == 0) ++failures;
  if (q4.size() != 5) ++failures;

  std::printf("stack_alloc_ctors=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
