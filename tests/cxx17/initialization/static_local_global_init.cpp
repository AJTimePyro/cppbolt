#include <cstddef>
#include <cstdio>
#include <new>

struct Box {
  int val;
  Box() : val(42) {}
};

Box* get_box() {
  static std::max_align_t buf[(sizeof(Box) + sizeof(std::max_align_t) - 1) / sizeof(std::max_align_t)];
  static Box* ptr = ::new ((void*)&buf) Box();
  return ptr;
}

struct Init {
  Init() {
    Box* b = get_box();
    std::printf("ctor=%d\n", b->val);
  }
};
Init init;

int main() {
  Box* b = get_box();
  std::printf("main=%d\n", b->val);
  std::printf("same=%d\n", (int)(get_box() == b));
  return 0;
}
