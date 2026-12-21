#include <cstdio>
#include <deque>
#include <memory>
#include <stack>
#include <type_traits>
#include <utility>
#include <vector>

struct NonAllocContainer {
  typedef int value_type;
  typedef int& reference;
  typedef const int& const_reference;
  typedef std::size_t size_type;
  int storage[4];
  int count;
  NonAllocContainer() : count(0) {}
  bool empty() const { return count == 0; }
  size_type size() const { return static_cast<size_type>(count); }
  reference back() { return storage[count - 1]; }
  const_reference back() const { return storage[count - 1]; }
  void push_back(int v) { storage[count++] = v; }
  void pop_back() { --count; }
  void emplace_back(int v) { push_back(v); }
};

int main() {
  int failures = 0;
  std::allocator<int> alloc;
  std::deque<int> dq = {1, 2, 3};

  std::stack<int> s1(alloc);
  std::stack<int> s2(dq, alloc);
  std::stack<int> s3(std::deque<int>(2, 5), alloc);
  std::stack<int> s4(s2, alloc);
  std::stack<int> s5(std::move(s4), alloc);
  if (s1.size() != 0 || s2.size() != 3 || s3.top() != 5 || s5.top() != 3) ++failures;

  std::stack<int, std::vector<int> > v1(alloc);
  std::stack<int, std::vector<int> > v2(std::vector<int>(2, 5), alloc);
  std::stack<int, std::vector<int> > v3(v2, alloc);
  std::stack<int, std::vector<int> > v4(std::move(v3), alloc);
  if (v1.size() != 0 || v2.top() != 5 || v4.top() != 5) ++failures;

  static_assert(std::uses_allocator<std::stack<int>, std::allocator<int> >::value, "");
  static_assert(!std::is_constructible<std::stack<int, NonAllocContainer>,
                                      std::allocator<int> >::value,
                "");
  static_assert(std::is_constructible<std::stack<int>, std::deque<int> >::value, "");
  static_assert(!std::is_convertible<std::deque<int>, std::stack<int> >::value, "");
  static_assert(!std::is_convertible<std::allocator<int>, std::stack<int> >::value, "");

  std::stack s(dq);
  std::stack sd(dq, alloc);
  std::stack sc(s);
  std::stack sca(s, alloc);
  std::stack sm(std::move(sc), alloc);
  std::stack sl{dq};
  auto* sp = new std::stack(dq);
  if (!std::is_same<decltype(s), std::stack<int, std::deque<int> > >::value) ++failures;
  if (!std::is_same<decltype(sd), std::stack<int, std::deque<int> > >::value) ++failures;
  if (!std::is_same<decltype(sc), std::stack<int, std::deque<int> > >::value) ++failures;
  if (!std::is_same<decltype(sca), std::stack<int, std::deque<int> > >::value) ++failures;
  if (!std::is_same<decltype(sm), std::stack<int, std::deque<int> > >::value) ++failures;
  if (!std::is_same<decltype(sl), std::stack<int, std::deque<int> > >::value) ++failures;
  if (!std::is_same<decltype(sp), std::stack<int, std::deque<int> >*>::value) ++failures;
  delete sp;

  std::printf("stack_allocator_ctad=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
