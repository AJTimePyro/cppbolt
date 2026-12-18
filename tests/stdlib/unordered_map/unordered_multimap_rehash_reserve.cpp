// unordered_multimap::rehash and reserve forward to the multi table forms.
// The bucket count is implementation-defined, so only size, per-key counts and
// an order-independent checksum are printed.
#include <cstdio>
#include <unordered_map>
#include <utility>

typedef std::unordered_multimap<int, int> MM;

static long checksum(MM& mm) {
  long sum = 0;
  for (MM::iterator it = mm.begin(); it != mm.end(); ++it) sum += it->first * 100 + it->second;
  return sum;
}

static void check(MM& mm, const char* op) {
  int ok = (int)mm.size() == 12;
  for (int k = 0; k < 4; ++k) ok = ok && mm.count(k) == 3;
  std::printf("%s size=%d counts=%d checksum=%ld\n", op, (int)mm.size(), ok, checksum(mm));
}

int main() {
  MM mm;
  for (int i = 0; i < 12; ++i) mm.insert(std::make_pair(i % 4, i));
  check(mm, "initial");
  mm.rehash(17);
  check(mm, "rehash");
  mm.reserve(64);
  check(mm, "reserve");
  return 0;
}
