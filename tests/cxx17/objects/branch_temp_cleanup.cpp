#include <cstdio>
#include <deque>

struct W {
  std::deque<int> d;
};

template <class T, class A>
bool eq(const std::deque<T, A>& x, const std::deque<T, A>& y) {
  bool e = x.size() == y.size();
  return e && x.begin() != x.end();
}

int main() {
  W a, b;
  a.d = {1, 2};
  b.d = {1, 2, 3};
  bool r = eq(a.d, b.d);
  std::printf("branch_temp_cleanup=%d\n", r ? 0 : 1);
  return 0;
}
