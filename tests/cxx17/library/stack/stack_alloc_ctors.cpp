#include <cstdio>
#include <deque>
#include <memory>
#include <stack>

struct AllocState {
  int allocs;
};

template <class T>
struct test_allocator {
  typedef T value_type;
  AllocState* state;
  explicit test_allocator(AllocState* s = nullptr) : state(s) {}
  test_allocator(const test_allocator& o) : state(o.state) {}
  template <class U>
  test_allocator(const test_allocator<U>& o) : state(o.state) {}
  template <class U>
  struct rebind {
    typedef test_allocator<U> other;
  };
  T* allocate(std::size_t n) {
    ++state->allocs;
    return std::allocator<T>().allocate(n);
  }
  void deallocate(T* p, std::size_t n) { std::allocator<T>().deallocate(p, n); }
  template <class U>
  bool operator==(const test_allocator<U>& o) const {
    return state == o.state;
  }
  template <class U>
  bool operator!=(const test_allocator<U>& o) const {
    return state != o.state;
  }
};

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
