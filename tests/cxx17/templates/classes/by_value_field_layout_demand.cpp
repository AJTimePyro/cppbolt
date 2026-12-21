#include <cstdio>

template <class T>
struct Small {
  T data[11];
};

template <class T>
struct Wrap {
  T field;
};

int main() {
  std::printf("%u\n", static_cast<unsigned>(sizeof(Wrap<Small<char>>)));
  return sizeof(Wrap<Small<char>>) != 11;
}
