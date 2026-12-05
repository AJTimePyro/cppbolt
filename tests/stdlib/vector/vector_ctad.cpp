#include <cstdio>
#include <vector>

template <class T>
struct Box {
  T value;
  Box(T v) : value(v) {}
};
template <class T>
Box(T) -> Box<T>;

int main() {
  std::vector a = {1, 2, 3};
  std::vector b{4, 5};
  std::vector c(3, 7);
  std::printf("copy=%d direct=%d count=%d first=%d\n", (int)a.size(), (int)b.size(),
              (int)c.size(), c[0]);
  int values[3] = {1, 2, 3};
  std::vector d(values, values + 3);
  std::printf("range=%d last=%d\n", (int)d.size(), d[2]);
  Box box(9);
  std::printf("guide=%d\n", (int)box.value);
  return 0;
}
