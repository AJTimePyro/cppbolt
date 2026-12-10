#include <utility>

struct MovableNoAssign {
  MovableNoAssign() {}
  MovableNoAssign(MovableNoAssign&&) {}
  MovableNoAssign& operator=(MovableNoAssign&&) = delete;
};

int main() {
  MovableNoAssign a;
  MovableNoAssign b;
  std::swap(a, b);
  return 0;
}
