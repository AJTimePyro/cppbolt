#include <cstdio>
#include <memory>

struct R {
  std::unique_ptr<int> p;
  ~R() { std::printf("R dtor\n"); }
};

R make() { return R{std::make_unique<int>(5)}; }

int main() {
  {
    R r = make();
    std::printf("value=%d\n", *r.p);
  }
  std::printf("end\n");
}
