#include <cstdio>
#include <vector>

struct MoveOnly {
  int id;
  MoveOnly(int v) : id(v) {}
  MoveOnly(const MoveOnly&) = delete;
  MoveOnly(MoveOnly&& o) : id(o.id) { o.id = -1; }
  MoveOnly& operator=(const MoveOnly&) = delete;
  MoveOnly& operator=(MoveOnly&& o) { id = o.id; o.id = -1; return *this; }
};

static void dump(const char* tag, std::vector<int>& v) {
  std::printf("%s cap=%d:", tag, (int)v.capacity());
  for (size_t i = 0; i < v.size(); ++i) std::printf(" %d", v[i]);
  std::printf("\n");
}

int main() {
  std::vector<int> v;
  v.reserve(16);
  v.push_back(1);
  v.push_back(2);
  v.push_back(3);
  int* p = v.data();
  v.insert(v.begin(), 0);
  dump("front", v);
  v.insert(v.end(), 4);
  dump("end", v);
  v.insert(v.begin() + 2, 3, 9);
  dump("count", v);
  int more[2] = {7, 8};
  v.insert(v.begin() + 1, more, more + 2);
  dump("range", v);
  v.insert(v.begin() + 2, {5, 6});
  dump("il", v);
  std::printf("same_buffer=%d\n", (int)(p == v.data()));
  std::vector<int> before(v);
  v.erase(v.begin() + 1, v.begin() + 3);
  std::printf("erase=%d first=%d original=%d\n", (int)v.size(), v[1], before[1]);

  std::vector<MoveOnly> m;
  m.reserve(8);
  m.push_back(MoveOnly(1));
  m.push_back(MoveOnly(2));
  m.insert(m.begin(), MoveOnly(3));
  std::printf("moveonly=");
  for (size_t i = 0; i < m.size(); ++i) std::printf("%s%d", i ? " " : "", m[i].id);
  std::printf("\n");
  return 0;
}
