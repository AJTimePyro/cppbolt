#include <cstdio>
#include <unordered_map>

int main() {
  std::unordered_map<int, int> m;
  m[1] = 10;
  m[2] = 20;
  auto nh = m.extract(1);
  std::unordered_map<int, int>::node_type nh2;
  nh2 = static_cast<std::unordered_map<int, int>::node_type&&>(nh);
  std::printf("empty=%d %d key=%d\n", (int)nh.empty(), (int)nh2.empty(), nh2.key());
  auto ir = m.insert(static_cast<std::unordered_map<int, int>::node_type&&>(nh2));
  std::printf("inserted=%d size=%d at=%d\n", (int)ir.inserted, (int)m.size(), m.at(1));
}
