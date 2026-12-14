#include <memory>
#include <unordered_map>
#include <utility>
#include <vector>

int main() {
  std::vector<std::pair<const int, long> > v;
  std::unordered_map m(v.begin(), v.end(), 0, 42);
  return 0;
}
