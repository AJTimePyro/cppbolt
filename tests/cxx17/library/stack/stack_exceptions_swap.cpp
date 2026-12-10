#include <cstddef>
#include <cstdio>
#include <memory>
#include <stack>
#include <type_traits>
#include <utility>
#include <vector>

struct AllocState {
  bool throw_on_allocate;
};

template <class T>
struct ThrowingAlloc {
  typedef T value_type;
  AllocState* state;
  explicit ThrowingAlloc(AllocState* s = nullptr) : state(s) {}
  template <class U>
  ThrowingAlloc(const ThrowingAlloc<U>& o) : state(o.state) {}
  T* allocate(std::size_t n) {
    if (state != nullptr && state->throw_on_allocate) throw 9;
    return std::allocator<T>().allocate(n);
  }
  void deallocate(T* p, std::size_t n) { std::allocator<T>().deallocate(p, n); }
  template <class U>
  bool operator==(const ThrowingAlloc<U>& o) const {
    return state == o.state;
  }
  template <class U>
  bool operator!=(const ThrowingAlloc<U>& o) const {
    return state != o.state;
  }
};

template <class T>
struct ThrowingVector : std::vector<T> {
  ThrowingVector() { throw 42; }
};

typedef std::stack<int, std::vector<int> > IntStack;

int main() {
  int failures = 0;

  static_assert(std::is_nothrow_move_constructible<IntStack>::value, "");
  static_assert(std::is_nothrow_move_assignable<IntStack>::value, "");
  static_assert(noexcept(std::declval<IntStack&>().swap(std::declval<IntStack&>())), "");
  static_assert(std::is_swappable<IntStack>::value, "");
  static_assert(std::is_nothrow_swappable<IntStack>::value, "");
  static_assert(noexcept(std::swap(std::declval<IntStack&>(), std::declval<IntStack&>())), "");

  IntStack sa;
  IntStack sb;
  sa.push(1);
  sb.push(2);
  sa.swap(sb);
  if (sa.top() != 2 || sb.top() != 1) ++failures;
  swap(sa, sb);
  if (sa.top() != 1) ++failures;
  std::swap(sa, sb);
  if (sa.top() != 2) ++failures;

  static_assert(!std::is_nothrow_default_constructible<
                    std::stack<int, ThrowingVector<int> > >::value,
                "");
  int escaped = 0;
  try {
    std::stack<int, ThrowingVector<int> > throwing;
  } catch (int x) {
    escaped = x;
  }
  if (escaped != 42) ++failures;

  AllocState state = {false};
  ThrowingAlloc<int> alloc(&state);
  std::stack<int, std::vector<int, ThrowingAlloc<int> > > ts(alloc);
  state.throw_on_allocate = true;
  int caught = 0;
  try {
    ts.push(1);
  } catch (int x) {
    caught = x;
  }
  if (caught != 9) ++failures;

  std::printf("stack_exceptions_swap=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
