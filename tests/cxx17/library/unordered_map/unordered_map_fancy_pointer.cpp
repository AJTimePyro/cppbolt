// Exercises an unordered_map whose allocator uses fancy pointers: nodes,
// bucket arrays and iterators all hold FancyPtr, so the table's
// class-to-class pointer casts go through the return-buffer ownership
// handoff.
#include <cstdio>
#include <new>
#include <unordered_map>
#include <utility>
#include "fancy_pointer_allocator.h"

using V = std::pair<const int, int>;
using Map = std::unordered_map<int, int, std::hash<int>, std::equal_to<int>, FancyAlloc<V> >;

// Same-size-class churn: a corrupted free list loops here instead of later.
static void churn() {
  for (int i = 0; i < 32; ++i) {
    void* p = ::operator new(16);
    ::operator delete(p);
  }
}

// Prints only the observable state: size, one looked-up value, and the keys
// in sorted order (hash iteration order is unspecified).
static void report(const char* op, Map& m, int key) {
  int keys[64];
  int n = 0;
  for (Map::iterator it = m.begin(); it != m.end(); ++it) keys[n++] = it->first;
  for (int i = 1; i < n; ++i) {
    int k = keys[i], j = i - 1;
    while (j >= 0 && keys[j] > k) { keys[j + 1] = keys[j]; --j; }
    keys[j + 1] = k;
  }
  std::printf("%s size=%d at%d=%d keys=", op, (int)m.size(), key, m.at(key));
  for (int i = 0; i < n; ++i) std::printf("%d%s", keys[i], i + 1 == n ? "" : ",");
  std::printf("\n");
}

int main() {
  Map m;
  m[1] = 10; churn(); report("index", m, 1);
  m.insert(V(2, 20)); churn(); report("insert", m, 2);
  m.try_emplace(3, 30); churn(); report("try_emplace", m, 3);
  m.emplace(4, 40); churn(); report("emplace", m, 4);
  m.insert(V(2, 99)); churn(); report("duplicate", m, 2);
  m.erase(3); churn(); report("erase", m, 1);
  m.rehash(128); churn(); report("rehash", m, 4);
  return 0;
}
