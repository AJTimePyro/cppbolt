#include <cstdio>
#include <memory_resource>
#include <unordered_map>

using Map = std::pmr::unordered_map<int, int>;

int main() {
  std::pmr::monotonic_buffer_resource resource;
  Map m(&resource);
  m[1] = 10;
  m[2] = 20;

  Map::node_type nh = m.extract(1);
  std::printf("extracted=%d\n", (int)nh.empty());
  Map::node_type nh2;
  nh2 = static_cast<Map::node_type&&>(nh);
  std::printf("moved=%d %d equal_alloc=%d\n",
              (int)nh.empty(),
              (int)nh2.empty(),
              nh2.get_allocator() == m.get_allocator() ? 1 : 0);

  Map::node_type nh3 = m.extract(2);
  nh2.swap(nh3);
  std::printf("swap=%d %d equal_alloc=%d\n",
              (int)nh2.empty(),
              (int)nh3.empty(),
              nh3.get_allocator() == m.get_allocator() ? 1 : 0);

  auto ir = m.insert(static_cast<Map::node_type&&>(nh3));
  std::printf("inserted=%d size=%d at=%d\n",
              (int)ir.inserted,
              (int)m.size(),
              m.at(1));
}
