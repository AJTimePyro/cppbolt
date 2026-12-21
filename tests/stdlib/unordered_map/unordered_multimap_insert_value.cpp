// Insertion of a class-key pair into a multimap goes through the key-first
// node constructor, which passes the key as a const lvalue. It must copy the
// key and keep every equivalent element.
#include <cstdio>
#include <unordered_map>
#include <utility>

struct K {
  int v;
};

struct Hash {
  unsigned operator()(const K& k) const { return (unsigned)k.v; }
};

struct Eq {
  bool operator()(const K& a, const K& b) const { return a.v == b.v; }
};

typedef std::unordered_multimap<K, int, Hash, Eq> MM;

static void report(MM& mm, int key) {
  int vals[8];
  int n = 0;
  std::pair<MM::iterator, MM::iterator> range = mm.equal_range(K{key});
  for (MM::iterator it = range.first; it != range.second; ++it) vals[n++] = it->second;
  for (int i = 1; i < n; ++i) {
    int v = vals[i], j = i - 1;
    while (j >= 0 && vals[j] > v) {
      vals[j + 1] = vals[j];
      --j;
    }
    vals[j + 1] = v;
  }
  std::printf("key=%d count=%d vals=", key, (int)mm.count(K{key}));
  for (int i = 0; i < n; ++i) std::printf("%d%s", vals[i], i + 1 == n ? "" : ",");
  std::printf("\n");
}

int main() {
  MM mm;
  mm.insert(std::make_pair(K{2}, 20));
  mm.insert(std::make_pair(K{2}, 21));
  mm.insert(std::make_pair(K{1}, 10));
  mm.insert(std::make_pair(K{3}, 30));
  const std::pair<const K, int> v(K{2}, 22);
  mm.insert(v);
  mm.insert(std::pair<const K, int>(K{2}, 23));
  std::printf("size=%d\n", (int)mm.size());
  report(mm, 1);
  report(mm, 2);
  report(mm, 3);
  report(mm, 9);
  return 0;
}
