#include <cstdio>

struct Payload {
  int v;
  Payload(int x) : v(x) {}
  Payload(const Payload& o) : v(o.v) {}
  Payload(Payload&& o) : v(o.v) {}
};

template <class T>
struct Holder {
  T value;
  explicit operator bool() const { return true; }
};

int main() {
  Holder<Payload> h{Payload(3)};
  Holder<Payload>&& r = static_cast<Holder<Payload>&&>(h);
  Holder<Payload>* p = &r;
  std::printf("direct=%d value=%d\n", p == &h ? 1 : 0, r.value.v);

  Holder<Payload> other{Payload(4)};
  Holder<Payload>& l = other;
  Holder<Payload>&& r2 = static_cast<Holder<Payload>&&>(l);
  std::printf("lvalue=%d value=%d\n", &r2 == &other ? 1 : 0, r2.value.v);
}
