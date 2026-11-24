// A missing nested class template is a substitution failure, so the fallback
// overload is selected. A real nested template selects the constrained one.
#include <cstdio>

struct WithRebind {
  template <class U> struct rebind { typedef U other; };
};
struct WithoutRebind {
  typedef int value_type;
};

template <class U, class = typename U::template rebind<int>::other>
int select(U*) { return 1; }
int select(void*) { return 0; }

template <class T> struct Specialized {
  template <class U> static int value() { return 10; }
};
template <> struct Specialized<int> {
  template <class U> static int value() { return 20; }
};

int main() {
  std::printf("sfinae=%d %d\n", select((WithRebind*)0), select((WithoutRebind*)0));
  std::printf("specialized=%d %d\n",
              (int)Specialized<double>::template value<int>(),
              (int)Specialized<int>::template value<int>());
  return 0;
}
