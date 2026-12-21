// A member initialized from a cast to a const reference is an lvalue: the
// key is copied, never treated as a prvalue whose address may be freed.
#include <cstdio>

struct K {
  int v;
};

struct P {
  K first;
  P(const K& k) : first(static_cast<const K&>(k)) {}
};

int main() {
  K k{9};
  P p(k);
  int mismatches = p.first.v != 9 ? 1 : 0;
  k.v = 0; // the member is a copy, not an alias of the key
  mismatches += p.first.v != 9 ? 1 : 0;
  std::printf("%d %d\n", p.first.v, mismatches);
  return 0;
}
