#include <cstdio>
#include <stack>

struct Comparable {
  int v;
  friend bool operator==(const Comparable& a, const Comparable& b) { return a.v == b.v; }
  friend bool operator<(const Comparable& a, const Comparable& b) { return a.v < b.v; }
};

struct NotComparable {
  int v;
};

int main() {
  int failures = 0;
  std::stack<Comparable> ca;
  std::stack<Comparable> cb;
  ca.push(Comparable{1});
  cb.push(Comparable{2});
  if (!(ca < cb) || !(cb > ca)) ++failures;

  std::stack<NotComparable> nc;
  nc.push(NotComparable{4});
  if (nc.top().v != 4) ++failures;

  std::printf("stack_comparable=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
