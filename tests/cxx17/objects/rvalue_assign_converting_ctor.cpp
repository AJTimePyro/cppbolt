#include <cstdio>
#include <utility>

struct S {
  int v;
  S(int x) : v(x) {}
  S(const S&) = default;
  S& operator=(const S&) = default;
  S& operator=(int) & {
    v = -1;
    return *this;
  }
};

S make_s(int x) { return S(x); }

int main() {
  int failures = 0;
  S s(0);
  s = 2;
  if (s.v != -1) ++failures;
  S moved(0);
  std::move(moved) = 9;
  if (moved.v != 9) ++failures;
  make_s(5) = 7;
  std::printf("rvalue_assign_converting_ctor=%d\n", failures == 0 ? 1 : 0);
  return failures;
}
