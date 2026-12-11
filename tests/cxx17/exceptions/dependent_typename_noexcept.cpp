#include <cstdio>
#include <type_traits>

template <class C>
struct Base {
  using base_type = C;
};

template <class C>
struct D : Base<C> {
  void f() noexcept(std::is_nothrow_move_assignable<typename Base<C>::base_type>::value) {}
};

static_assert(noexcept(D<int>().f()), "dependent typename resolved");

int main() {
  std::printf("dependent_typename_noexcept=%d\n", (int)noexcept(D<int>().f()));
  return 0;
}
