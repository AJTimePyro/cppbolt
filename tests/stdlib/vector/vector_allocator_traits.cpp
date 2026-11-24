#include <cstdio>
#include <type_traits>
#include <vector>

static int pool[256];

struct Stateful {
  typedef int value_type;
  typedef std::false_type propagate_on_container_move_assignment;
  typedef std::false_type propagate_on_container_copy_assignment;
  typedef std::false_type propagate_on_container_swap;
  typedef std::false_type is_always_equal;
  int tag;
  Stateful(int t = 0) : tag(t) {}
  template <class U> struct rebind { typedef Stateful other; };
  int* allocate(size_t n) { (void)n; return pool; }
  void deallocate(int*, size_t) {}
  size_t max_size() const { return 256; }
  Stateful select_on_container_copy_construction() const { return Stateful(tag + 100); }
  bool operator==(const Stateful& o) const { return tag == o.tag; }
  bool operator!=(const Stateful& o) const { return tag != o.tag; }
};

struct Minimal {
  typedef int value_type;
  template <class U> struct rebind { typedef Minimal other; };
  int tag;
  Minimal(int t = 0) : tag(t) {}
  int* allocate(size_t n) { (void)n; return pool; }
  void deallocate(int*, size_t) {}
  size_t max_size() const { return 256; }
  bool operator==(const Minimal& o) const { return tag == o.tag; }
  bool operator!=(const Minimal& o) const { return tag != o.tag; }
};

struct alignas(64) Over { int x; Over(int v) : x(v) {} ~Over() {} };

int main() {
  Stateful a(7);
  std::vector<int, Stateful> v(a);
  v.push_back(1);
  std::vector<int, Stateful> w(v);
  std::printf("soccc=%d\n", w.get_allocator().tag);
  Minimal b(1);
  std::vector<int, Minimal> m(b);
  m.push_back(5);
  std::printf("minimal=%d %d\n", (int)m.size(), m[0]);

  std::vector<Over> o;
  o.push_back(Over(3));
  std::printf("aligned=%d x=%d\n",
              (int)(((unsigned long)o.data() % 64) == 0), o[0].x);
  return 0;
}
