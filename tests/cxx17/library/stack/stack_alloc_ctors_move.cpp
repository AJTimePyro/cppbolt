#include <cstdio>
#include <deque>
#include <memory>
#include <stack>
#include <utility>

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

struct MoveOnly {
  int v;
  MoveOnly(int x = 0) : v(x) {}
  MoveOnly(const MoveOnly&) = delete;
  MoveOnly& operator=(const MoveOnly&) = delete;
  MoveOnly(MoveOnly&& o) : v(o.v) {}
  MoveOnly& operator=(MoveOnly&& o) {
    v = o.v;
    return *this;
  }
};

typedef std::deque<MoveOnly, test_allocator<MoveOnly> > C;
typedef std::stack<MoveOnly, C> S;

int main() {
  int failures = 0;
  AllocState a0 = {0}, a1 = {0}, a2 = {0};

  test_allocator<MoveOnly> alloc0(&a0);
  C cont(alloc0);
  for (int i = 0; i < 5; ++i) cont.push_back(MoveOnly(i));
  test_allocator<MoveOnly> alloc1(&a1);
  S q(std::move(cont), alloc1);
  if (a1.allocs == 0) ++failures;
  if (q.size() != 5) ++failures;

  test_allocator<MoveOnly> alloc2(&a2);
  S q2(std::move(q), alloc2);
  if (a2.allocs == 0) ++failures;
  if (q2.size() != 5) ++failures;
  for (int i = 4; i >= 0; --i) {
    if (q2.top().v != i) ++failures;
    q2.pop();
  }

  std::printf("stack_alloc_ctors_move=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
