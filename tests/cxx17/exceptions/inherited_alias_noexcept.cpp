#include <cstdio>
#include <type_traits>

template <class C>
struct Base {
  using base_type = C;
};

template <class C>
struct D : Base<C> {
  using type = typename Base<C>::base_type;
  void f() noexcept(std::is_nothrow_move_assignable<type>::value) {}
};

static_assert(noexcept(D<int>().f()), "inherited alias resolved");

int main() {
  std::printf("inherited_alias_noexcept=%d\n", (int)noexcept(D<int>().f()));
  return 0;
}
