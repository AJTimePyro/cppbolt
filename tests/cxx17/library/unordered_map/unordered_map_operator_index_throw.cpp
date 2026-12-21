// operator[] on a miss builds the node's pair before it can insert it. When
// the mapped constructor throws, the key must survive untouched and the
// failed node's storage must be released exactly once; a repeated round would
// hang on a corrupted free list.
#include <cstdio>
#include <unordered_map>

struct K {
  int v;
};

struct Hash {
  unsigned operator()(const K& k) const { return (unsigned)k.v; }
};

struct Eq {
  bool operator()(const K& a, const K& b) const { return a.v == b.v; }
};

struct V {
  static int made;
  static int live;
  static int throw_at;
  int x;
  V() : x(0) {
    if (++made == throw_at) throw 7;
    ++live;
  }
  V(const V& o) : x(o.x) {
    if (++made == throw_at) throw 7;
    ++live;
  }
  ~V() { --live; }
};

int V::made = 0;
int V::live = 0;
int V::throw_at = 0;

int main() {
  std::unordered_map<K, V, Hash, Eq> m;
  m[K{1}].x = 11;
  for (int round = 0; round < 4; ++round) {
    const int before = (int)m.size();
    V::throw_at = V::made + 1;
    int caught = 0;
    try {
      m[K{2}];
    } catch (int) {
      caught = 1;
    }
    V::throw_at = 0;
    const int ok = caught && (int)m.size() == before && m.count(K{1}) == 1 &&
                   m[K{1}].x == 11 && V::live == before;
    std::printf("round=%d caught=%d size=%d ok=%d live=%d\n", round, caught,
                (int)m.size(), ok, V::live);
  }
  return 0;
}
