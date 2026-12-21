#include <cstdio>

struct N {
  int id;
  N(int i) : id(i) {}
  N(const N& o) : id(o.id) { std::printf("N copy\n"); }
};

template <class I, class NN>
struct R2 {
  I position;
  bool inserted;
  NN node;
};

template <class NN>
R2<int, NN> make(NN n) {
  return R2<int, NN>{1, true, n};
}

int main() {
  R2<int, N> r = make(N(7));
  std::printf("%d %d %d\n", r.position, r.inserted ? 1 : 0, r.node.id);
}
