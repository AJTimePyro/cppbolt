#include <cstdio>
#include <utility>

template <class T, class U = int>
struct Base {
  T t;
  U u;
};

struct Child : Base<int> {
  int c;
};

struct GrandChild : Child {
  int g;
};

template <class T>
int from_const_ref(const Base<T>& b) {
  return b.t;
}

template <class T>
int from_ptr(Base<T>* b) {
  return b->t;
}

template <class T, class U>
int from_rvalue_ref(Base<T, U>&& b) {
  return b.t + b.u;
}

int main() {
  GrandChild g;
  g.t = 3;
  g.u = 6;
  g.c = 4;
  g.g = 5;
  int r = from_const_ref(g);
  r += from_ptr(&g);
  r += from_rvalue_ref(std::move(g));
  std::printf("derived_to_base_simple_template_id=%d\n", r);
  return r == 15 ? 0 : 1;
}
