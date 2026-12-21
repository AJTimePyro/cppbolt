#include <cstdio>
#include <detail/utility/optional.h>

static int copies = 0;
static int moves = 0;

struct Counted {
  int v;
  Counted(int x) : v(x) {}
  Counted(const Counted& o) : v(o.v) { ++copies; }
  Counted(Counted&& o) : v(o.v) { ++moves; }
};

int main() {
  std::__optional<Counted> src(Counted(7));
  std::__optional<Counted> dst;

  dst = static_cast<std::__optional<Counted>&&>(src);
  std::printf("move-assign dst=%d src=%d copies=%d moves=%d\n",
              dst ? dst->v : -1,
              (int)(bool)src,
              copies,
              moves);

  std::__optional<Counted> other(Counted(9));
  dst.swap(other);
  std::printf("swap dst=%d other=%d\n", dst ? dst->v : -1, other ? other->v : -1);

  dst = std::nullopt;
  std::printf("reset dst=%d not=%d other=%d\n",
              (int)(bool)dst,
              !dst,
              other ? other->v : -1);
}
