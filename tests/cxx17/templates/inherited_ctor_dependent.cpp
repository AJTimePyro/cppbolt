#include <cstdio>

template <class T>
struct B {
  T x;
  B(T v) : x(v) {}
  B() : x(0) {}
};

template <class T>
struct D : B<T> {
  using B<T>::B;
};

int main() {
  D<int> d(5);
  D<int> e;
  std::printf("%d %d\n", d.x, e.x);
}
