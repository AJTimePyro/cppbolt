#include <cstdio>
#include <unordered_map>

using M = std::unordered_map<int, int>;
using NH = M::node_type;
using IR = M::insert_return_type;

IR f(M& b, NH&& nh) { return IR{b.end(), false, static_cast<NH&&>(nh)}; }

int main() {
  M m;
  m[1] = 10;
  auto nh = m.extract(1);
  auto ir = f(m, static_cast<NH&&>(nh));
  std::printf("inserted=%d\n", ir.inserted ? 1 : 0);
  if (!ir.inserted) {
    m.insert(static_cast<NH&&>(ir.node));
  }
  std::printf("size=%d at=%d\n", static_cast<int>(m.size()), m.at(1));
}
