#include <cstdio>
#include <map>
#include <utility>

int main() {
  std::map<int, int> m;
  m.insert(std::make_pair(1, 2));
  m[3] = 4;
  std::printf("map_insert_typedef=%d\n", (int)m.size());
  return 0;
}
