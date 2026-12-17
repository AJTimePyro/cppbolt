#include <cstdio>
#include <cstdlib>
#include <unordered_map>

static int live = 0;

template <class T>
struct CountAlloc {
  using value_type = T;
  CountAlloc() { ++live; }
  CountAlloc(const CountAlloc&) { ++live; }
  template <class U>
  CountAlloc(const CountAlloc<U>&) { ++live; }
  ~CountAlloc() { --live; }
  T* allocate(std::size_t n) { return static_cast<T*>(std::malloc(n * sizeof(T))); }
  void deallocate(T* p, std::size_t) { std::free(p); }
  template <class U>
  bool operator==(const CountAlloc<U>&) const { return true; }
  template <class U>
  bool operator!=(const CountAlloc<U>&) const { return false; }
  template <class U>
  struct rebind { using other = CountAlloc<U>; };
};

using Map = std::unordered_map<int, int, std::hash<int>, std::equal_to<int>,
                               CountAlloc<std::pair<const int, int>>>;

int main() {
  {
    CountAlloc<std::pair<const int, int>> a;
    Map m(a);
    m[1] = 10;
    std::printf("size=%d at=%d\n", static_cast<int>(m.size()), m.at(1));
  }
  std::printf("end live=%d\n", live);
}
