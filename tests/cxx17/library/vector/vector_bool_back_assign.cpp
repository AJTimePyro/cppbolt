#include <cstdio>
#include <vector>

struct Proxy {
  int value;
  explicit Proxy(int v) : value(v) {}
  Proxy& operator=(int v) {
    value = v;
    return *this;
  }
};

Proxy make_proxy(int v) { return Proxy(v); }

int main() {
  std::vector<bool> vb(3, false);
  vb.back() = true;
  vb.front() = true;
  make_proxy(0) = 7;
  std::printf("vector_bool_back_assign=%d\n", vb.back() && vb.front() ? 1 : 0);
  return 0;
}
