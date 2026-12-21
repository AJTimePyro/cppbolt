#include <cstdio>

template <class T>
struct Box {
  mutable T value;
  Box(T v) : value(v) {}
  void bump() const { value += 1; }
};

int main() {
  const Box<int> b(5);
  b.bump();
  std::printf("value=%d\n", b.value);
}
