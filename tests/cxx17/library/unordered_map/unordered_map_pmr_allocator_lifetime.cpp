#include <cstdio>
#include <memory_resource>
#include <unordered_map>

int main() {
  {
    std::pmr::monotonic_buffer_resource resource;
    std::pmr::unordered_map<int, int> m(&resource);
    m[1] = 10;
    m[2] = 20;
    std::printf("size=%d at=%d\n", static_cast<int>(m.size()), m.at(2));
  }
  std::printf("end\n");
}
