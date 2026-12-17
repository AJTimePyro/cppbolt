#include <cstdio>

struct N {
  int id;
  N(int i) : id(i) { std::printf("N ctor id=%d\n", id); }
  N(const N& o) : id(o.id) { std::printf("N copy id=%d\n", id); }
  ~N() { std::printf("N dtor #%d\n", id); }
};

struct R {
  int k;
  bool b;
  N n;
  R(int kk, bool bb, N nn) : k(kk), b(bb), n(nn) { std::printf("R ctor\n"); }
  ~R() { std::printf("R dtor\n"); }
};

R make(int k) { return R{k, true, N(42)}; }

int main() {
  {
    R r = make(1);
    std::printf("k=%d b=%d n=%d\n", r.k, r.b ? 1 : 0, r.n.id);
  }
  std::printf("end\n");
}
