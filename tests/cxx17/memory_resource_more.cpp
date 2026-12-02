#include <memory_resource>
#include <cstdio>
#include <new>

struct PrivateOverride : std::pmr::memory_resource {
  int dealloc_count = 0;
private:
  void* do_allocate(size_t b, size_t a) override { return ::operator new(b, (std::align_val_t)a); }
  void do_deallocate(void* p, size_t b, size_t a) override {
    ++dealloc_count;
    ::operator delete(p, b, (std::align_val_t)a);
  }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this == &o; }
};

struct Throwing : std::pmr::memory_resource {
  void* do_allocate(size_t, size_t) override { throw std::bad_alloc(); }
  void do_deallocate(void*, size_t, size_t) override {}
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this == &o; }
};

static int dtor_count = 0;
struct DtorResource : std::pmr::memory_resource {
  ~DtorResource() override { ++dtor_count; }
  void* do_allocate(size_t b, size_t a) override { return ::operator new(b, (std::align_val_t)a); }
  void do_deallocate(void* p, size_t b, size_t a) override { ::operator delete(p, b, (std::align_val_t)a); }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this == &o; }
};

int main() {
  // private override dispatch
  PrivateOverride pr;
  std::pmr::memory_resource* pm = &pr;
  void* p = pm->allocate(16, 8);
  pm->deallocate(p, 16, 8);
  std::printf("%d\n", pr.dealloc_count);

  // exception propagation
  Throwing tr;
  std::pmr::memory_resource& tm = tr;
  int caught = 0;
  try { tm.allocate(8, 8); } catch (const std::bad_alloc&) { caught = 1; }
  std::printf("%d\n", caught);

  // destruction through base pointer
  dtor_count = 0;
  std::pmr::memory_resource* dr = new DtorResource();
  delete dr;
  std::printf("%d\n", dtor_count);

  // null deallocate is no-op by contract? null_memory_resource do_deallocate is no-op.
  std::pmr::null_memory_resource()->deallocate(nullptr, 0, 1);
  std::printf("1\n");

  // set_default nullptr restores new_delete
  auto* nd = std::pmr::new_delete_resource();
  std::pmr::set_default_resource(nd);
  std::pmr::set_default_resource(nullptr);
  std::printf("%d\n", std::pmr::get_default_resource() == nd);

  return 0;
}
