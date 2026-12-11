#include <cstdio>

namespace outer {
struct Helper {
  static int value() { return 3; }
};

int twice(int x) { return 2 * x; }

struct Widget {
  int run() { return twice(Helper::value()); }
};

template <class T>
T triple(T x) {
  return 3 * x;
}

template <class T>
struct Box {
  T run(T x) { return triple(x); }
};
} // namespace outer

// User namespaces stay qualified in instantiated names, so this covers
// ordinary namespace lookup; the std-stripped path is covered by the stdlib
// corpus.

int main() {
  outer::Widget w;
  outer::Box<int> b;
  std::printf("namespace_member_lookup=%d\n", w.run() + b.run(2));
  return 0;
}
