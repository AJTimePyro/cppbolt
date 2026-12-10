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

int main() {
  int failures = 0;
  std::stack<int, VoidEmplace> sv;
  static_assert(std::is_same<decltype(sv.emplace(1)), void>::value, "");
  sv.emplace(1);
  if (sv.top() != 1) ++failures;
  std::stack<NoMove> sn;
  sn.emplace(2, 3);
  if (sn.top().v != 5) ++failures;

  std::stack<Comparable> ca;
  std::stack<Comparable> cb;
  ca.push(Comparable{1});
  cb.push(Comparable{2});
  if (!(ca < cb) || !(cb > ca)) ++failures;

  std::stack<NotComparable> nc;
  nc.push(NotComparable{4});
  if (nc.top().v != 4) ++failures;

  std::printf("stack_elements=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
