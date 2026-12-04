#include <cstdio>

template <class T, class A>
struct Box {
  T val;
  static int kind() { return 0; }
};

template <class A>
struct Box<bool, A> {
  using self_type = Box;
  int tag;
  Box(int t) : tag(t) {}
  Box(const Box& other) : tag(other.tag + 10) {}
  Box& operator=(const Box& other) {
    tag = other.tag + 20;
    return *this;
  }
  Box* self_ptr() { return this; }
  Box<int, A> other_box() const {
    Box<int, A> b;
    b.val = tag;
    return b;
  }
  static int kind() { return 1; }
};

int main() {
  Box<bool, int> a(5);
  Box<bool, int> b(a);
  Box<bool, int>::self_type* p = b.self_ptr();
  Box<bool, int> c(1);
  c = *p;
  Box<int, int> oi = c.other_box();
  std::printf("%d %d %d %d %d\n",
              Box<bool, int>::kind(),
              b.tag,
              c.tag,
              oi.val,
              Box<int, int>::kind());
  return 0;
}
