#include <cstdio>
#include <type_traits>
#include <utility>

struct MovableNoAssign {
  MovableNoAssign() {}
  MovableNoAssign(MovableNoAssign&&) {}
  MovableNoAssign& operator=(MovableNoAssign&&) = delete;
};

struct NonMovableCustomSwap {
  NonMovableCustomSwap() {}
  NonMovableCustomSwap(const NonMovableCustomSwap&) = delete;
  NonMovableCustomSwap& operator=(const NonMovableCustomSwap&) = delete;
  friend void swap(NonMovableCustomSwap&, NonMovableCustomSwap&) noexcept {}
};

namespace custom {
template <class T>
struct TemplateSwap {
  T v;
  TemplateSwap() : v() {}
  TemplateSwap(const TemplateSwap& o) : v(o.v) {}
  TemplateSwap& operator=(const TemplateSwap& o) {
    v = o.v;
    return *this;
  }
};

template <class T>
void swap(TemplateSwap<T>& a, TemplateSwap<T>& b) {
  TemplateSwap<T> tmp(a);
  a = b;
  b = tmp;
}
} // namespace custom


template <class C>
void swap_pair(C& a, C& b) {
  using std::swap;
  swap(a, b);
}

int main() {
  int failures = 0;

  if (std::is_swappable<MovableNoAssign>::value) ++failures;
  if (!std::is_swappable<NonMovableCustomSwap>::value) ++failures;
  if (!std::is_nothrow_swappable<NonMovableCustomSwap>::value) ++failures;
  if (!std::is_swappable<custom::TemplateSwap<int> >::value) ++failures;
  if (std::is_nothrow_swappable<custom::TemplateSwap<int> >::value) ++failures;
  if (!std::is_swappable<int[4]>::value) ++failures;
  // Function types cannot be spelled as template arguments yet, so only the
  // void half of the non-referenceable rejection is testable.
  if (std::is_swappable<void>::value) ++failures;

  int i = 1;
  int j = 2;
  swap_pair(i, j);
  if (i != 2 || j != 1) ++failures;
  NonMovableCustomSwap n1;
  NonMovableCustomSwap n2;
  swap_pair(n1, n2);
  int a4[4] = {1, 2, 3, 4};
  int b4[4] = {5, 6, 7, 8};
  swap_pair(a4, b4);
  if (a4[0] != 5 || b4[3] != 4) ++failures;

  std::printf("swappable_adl_sfinae=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
