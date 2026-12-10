#include <cstddef>
#include <cstdio>
#include <deque>
#include <memory>
#include <type_traits>
#include <utility>

struct AllocState {
  int id;
  bool throw_on_allocate;
};

template <class T>
struct UnequalAlloc {
  using value_type = T;
  using propagate_on_container_move_assignment = std::false_type;
  using is_always_equal = std::false_type;

  AllocState* state;
  explicit UnequalAlloc(AllocState* s = nullptr) : state(s) {}
  UnequalAlloc(const UnequalAlloc& other) : state(other.state) {}
  template <class U>
  UnequalAlloc(const UnequalAlloc<U>& other) : state(other.state) {}

  T* allocate(std::size_t n) {
    if (state != nullptr && state->throw_on_allocate) throw 7;
    return std::allocator<T>().allocate(n);
  }
  void deallocate(T* p, std::size_t n) { std::allocator<T>().deallocate(p, n); }

  template <class U>
  bool operator==(const UnequalAlloc<U>& other) const {
    return state == other.state;
  }
  template <class U>
  bool operator!=(const UnequalAlloc<U>& other) const {
    return state != other.state;
  }
};

int main() {
  int failures = 0;

  if (!std::is_nothrow_move_assignable<std::deque<int> >::value) ++failures;
  if (std::is_nothrow_move_assignable<std::deque<int, UnequalAlloc<int> > >::value) ++failures;

  AllocState a = {1, false};
  AllocState b = {2, false};
  UnequalAlloc<int> alloc_a(&a);
  UnequalAlloc<int> alloc_b(&b);
  std::deque<int, UnequalAlloc<int> > d1(alloc_a);
  std::deque<int, UnequalAlloc<int> > d2(alloc_b);
  d2.push_back(2);
  d2.push_back(3);
  a.throw_on_allocate = true;
  int caught = 0;
  try {
    d1 = std::move(d2);
  } catch (int x) {
    caught = x;
  }
  if (caught != 7) ++failures;

  std::printf("deque_move_assign_noexcept=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
