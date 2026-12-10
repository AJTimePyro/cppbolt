#include <cstdio>
#include <deque>
#include <memory>
#include <stack>
#include <type_traits>
#include <utility>
#include <vector>

struct VoidEmplace {
  std::vector<int> data;
  typedef int value_type;
  typedef int& reference;
  typedef const int& const_reference;
  typedef std::size_t size_type;
  void emplace_back(int v) { data.push_back(v); }
  void push_back(int v) { data.push_back(v); }
  void pop_back() { data.pop_back(); }
  int& back() { return data.back(); }
  const int& back() const { return data.back(); }
  bool empty() const { return data.empty(); }
  size_type size() const { return data.size(); }
};

struct NoMove {
  int v;
  NoMove(int a, int b) : v(a + b) {}
  NoMove(const NoMove&) = delete;
  NoMove(NoMove&&) = delete;
};

struct Comparable {
  int v;
  friend bool operator==(const Comparable& a, const Comparable& b) { return a.v == b.v; }
  friend bool operator<(const Comparable& a, const Comparable& b) { return a.v < b.v; }
};

struct NotComparable {
  int v;
};

typedef std::stack<int> Stack;

int main() {
  int failures = 0;
  static_assert(std::is_same<Stack::container_type, std::deque<int> >::value, "");
  static_assert(std::is_same<Stack::value_type, int>::value, "");
  static_assert(std::is_same<Stack::reference, int&>::value, "");
  static_assert(std::is_same<Stack::const_reference, const int&>::value, "");
  static_assert(std::is_same<Stack::size_type, std::size_t>::value, "");

  Stack empty_stack;
  if (!empty_stack.empty() || empty_stack.size() != 0) ++failures;
  Stack s0 = {};
  s0.push(1);
  s0.push(2);
  if (s0.top() != 2 || s0.size() != 2) ++failures;
  const Stack& cs = s0;
  if (cs.top() != 2) ++failures;
  s0.top() = 5;
  if (s0.top() != 5) ++failures;
  s0.pop();
  if (s0.top() != 1 || s0.size() != 1) ++failures;

  Stack s1(s0);
  Stack s2(std::move(s1));
  if (s2.top() != 1) ++failures;
  Stack s3;
  s3 = s2;
  if (!(s3 == s2)) ++failures;
  Stack s4;
  s4 = std::move(s3);
  if (!(s4 == s2)) ++failures;

  std::deque<int> dq = {1, 2, 3};
  Stack sc(dq);
  Stack sm(std::deque<int>(4, 9));
  if (sc.top() != 3 || sm.top() != 9) ++failures;

  Stack se;
  int& emplaced = se.emplace(7);
  if (&emplaced != &se.top()) ++failures;
  std::stack<std::unique_ptr<int> > up;
  up.push(std::unique_ptr<int>(new int(3)));
  if (*up.top() != 3) ++failures;

  std::stack<bool, std::vector<bool> > sb;
  sb.push(true);
  sb.top() = false;
  if (sb.top()) ++failures;

  std::printf("stack_basic=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
