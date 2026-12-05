#include <memory_resource>
#include <cstdio>
#include <new>
#include <type_traits>

struct Counting : std::pmr::memory_resource {
  int allocs = 0, deallocs = 0, eqs = 0;
  size_t last_bytes = 0, last_align = 0;
  void* last_p = nullptr;
  void* do_allocate(size_t b, size_t a) override {
    ++allocs; last_bytes = b; last_align = a;
    return ::operator new(b, (std::align_val_t)a);
  }
  void do_deallocate(void* p, size_t b, size_t a) override {
    ++deallocs; last_p = p; last_bytes = b; last_align = a;
    ::operator delete(p, b, (std::align_val_t)a);
  }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
    (void)o; return this == &o;
  }
};

struct AlwaysEqual : std::pmr::memory_resource {
  void* do_allocate(size_t b, size_t a) override { return ::operator new(b, (std::align_val_t)a); }
  void do_deallocate(void* p, size_t b, size_t a) override { ::operator delete(p, b, (std::align_val_t)a); }
  bool do_is_equal(const std::pmr::memory_resource&) const noexcept override { return true; }
};

int main() {
  // basic allocate/deallocate dispatch
  Counting c;
  std::pmr::memory_resource& m = c;
  void* p = m.allocate(32, 16);
  std::printf("%d %zu %zu\n", c.allocs, c.last_bytes, c.last_align);
  m.deallocate(p, 32, 16);
  std::printf("%d\n", c.deallocs);

  // default alignment
  void* p2 = m.allocate(64);
  std::printf("%d %zu %d\n", c.allocs, c.last_bytes, (int)c.last_align == (int)alignof(std::max_align_t));
  m.deallocate(p2, 64);
  std::printf("%d\n", c.deallocs);

  // equality
  Counting c2;
  std::printf("%d %d %d\n", (m == m), (m == c2), (m != c2));
  std::printf("%d\n", c.eqs);

  AlwaysEqual a1, a2;
  std::pmr::memory_resource& ar1 = a1;
  std::pmr::memory_resource& ar2 = a2;
  std::printf("%d %d\n", (ar1 == ar2), (ar2 == ar1));

  // new_delete_resource
  auto* nd = std::pmr::new_delete_resource();
  auto* nd2 = std::pmr::new_delete_resource();
  std::printf("%d %d\n", nd != 0, nd == nd2);
  void* p3 = nd->allocate(24, 8);
  std::printf("%d\n", p3 != 0);
  nd->deallocate(p3, 24, 8);
  std::printf("%d\n", (*nd == *nd2));

  // null_memory_resource
  auto* nl = std::pmr::null_memory_resource();
  auto* nl2 = std::pmr::null_memory_resource();
  std::printf("%d %d\n", nl != 0, nl == nl2);
  int caught = 0;
  try { nl->allocate(1, 1); } catch (const std::bad_alloc&) { caught = 1; }
  std::printf("%d\n", caught);

  // default resource
  auto* orig = std::pmr::get_default_resource();
  std::printf("%d\n", orig == nd);
  auto* old = std::pmr::set_default_resource(&c);
  std::printf("%d %d\n", old == nd, std::pmr::get_default_resource() == &c);
  std::pmr::set_default_resource(nullptr);
  std::printf("%d\n", std::pmr::get_default_resource() == nd);
  std::pmr::set_default_resource(orig);

  return 0;
}
