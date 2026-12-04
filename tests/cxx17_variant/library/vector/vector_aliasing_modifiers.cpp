#include <vector>
#include <cstdio>
struct X {
  int n;
  X(int x) : n(x) {}
  X(const X& x) : n(x.n) {}
  X(X&& x) noexcept : n(x.n) { x.n = -1; }
  X& operator=(const X&) = default;
  X& operator=(X&&) = default;
};
int main() {
  std::vector<X> v;
  v.reserve(2);
  v.emplace_back(1);
  v.emplace_back(2);
  v.insert(v.begin() + 1, v[0]);
  printf("%d %d %d\n", v[0].n, v[1].n, v[2].n);
}
