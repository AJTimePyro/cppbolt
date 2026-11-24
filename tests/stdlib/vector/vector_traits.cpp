#include <cstdio>
#include <type_traits>
#include <utility>
#include <vector>

struct ThrowMove {
  int id;
  ThrowMove(int v) : id(v) {}
  ThrowMove(const ThrowMove& o) : id(o.id) {}
  ThrowMove(ThrowMove&& o) : id(o.id) { o.id = -1; }
};
struct NoexMove {
  int id;
  NoexMove(int v) : id(v) {}
  NoexMove(const NoexMove&) = delete;
  NoexMove(NoexMove&& o) noexcept : id(o.id) { o.id = -1; }
};
struct Plain { int x; Plain(int v) : x(v) {} };
struct NoexDefault { NoexDefault() noexcept {} };

template <class X>
bool default_noexcept() { return noexcept(X()); }

int main() {
  std::printf("copy_tm=%d nothrow_tm=%d copy_nm=%d nothrow_nm=%d\n",
              (int)std::is_copy_constructible<ThrowMove>::value,
              (int)std::is_nothrow_move_constructible<ThrowMove>::value,
              (int)std::is_copy_constructible<NoexMove>::value,
              (int)std::is_nothrow_move_constructible<NoexMove>::value);
  std::printf("plain=%d %d %d %d ref=%d vec=%d\n",
              (int)std::is_copy_constructible<Plain>::value,
              (int)std::is_move_constructible<Plain>::value,
              (int)std::is_nothrow_move_constructible<Plain>::value,
              (int)std::is_nothrow_copy_constructible<Plain>::value,
              (int)std::is_copy_constructible<NoexMove&>::value,
              (int)std::is_nothrow_move_constructible<std::vector<int> >::value);
  ThrowMove a(7);
  const ThrowMove& r = std::move_if_noexcept(a);
  std::printf("copy_chosen=%d noexcept=%d %d\n", (int)(r.id == 7),
              (int)noexcept(NoexMove(1)), (int)default_noexcept<NoexDefault>());
  return 0;
}
