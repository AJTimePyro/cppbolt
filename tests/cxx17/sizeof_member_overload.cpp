// Detection idiom using an enclosing class template's own member overload
// set in an unevaluated operand. A missing nested template selects the
// fallback; a present one selects the constrained overload.
#include <cstdio>

struct WithRebind { template <class U> struct rebind { typedef U other; }; };
struct WithoutRebind { typedef int value_type; };

template <class T> struct Detect {
  template <class U> static char probe(typename U::template rebind<int>*) { return 'y'; }
  template <class U> static long probe(...) { return 'n'; }
  static const bool value = sizeof(probe<T>(0)) == sizeof(char);
};

int main() {
  std::printf("detect=%d %d\n",
              (int)Detect<WithRebind>::value, (int)Detect<WithoutRebind>::value);
  return 0;
}
