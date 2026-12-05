#include <cstddef>
#include <cstdio>
#include <memory>
#include <memory_resource>
#include <new>
#include <tuple>
#include <type_traits>
#include <utility>

struct CountingRes : std::pmr::memory_resource {
  int allocs = 0, deallocs = 0;
  size_t last_bytes = 0, last_align = 0;
  int id = 0;
  CountingRes(int i) : id(i) {}
  void* do_allocate(size_t b, size_t a) override {
    ++allocs;
    last_bytes = b;
    last_align = a;
    return ::operator new(b, (std::align_val_t)a);
  }
  void do_deallocate(void* p, size_t b, size_t a) override {
    ++deallocs;
    last_bytes = b;
    last_align = a;
    ::operator delete(p, b, (std::align_val_t)a);
  }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
    return this == &o;
  }
};

struct alignas(32) Aligned32 {
  int x;
  Aligned32(int v) : x(v) {}
};

struct NoAlloc {
  int v;
  NoAlloc(int x) : v(x) {}
};

struct ArgTag {
  using allocator_type = std::pmr::polymorphic_allocator<int>;
  int v;
  std::pmr::memory_resource* res;
  ArgTag(std::allocator_arg_t, const allocator_type& a, int x)
      : v(x), res(a.resource()) {}
};

struct ArgTrail {
  using allocator_type = std::pmr::polymorphic_allocator<int>;
  int v;
  std::pmr::memory_resource* res;
  ArgTrail(int x, const allocator_type& a)
      : v(x), res(a.resource()) {}
};

int main() {
  CountingRes r1(1), r2(2);

  // Default ctor uses get_default_resource(), resource(), converting ctor
  std::pmr::polymorphic_allocator<int> a_def;
  std::printf("%d\n", (int)(a_def.resource() == std::pmr::get_default_resource()));

  std::pmr::polymorphic_allocator<int> a1(&r1);
  std::pmr::polymorphic_allocator<double> a1_d(a1);
  std::pmr::polymorphic_allocator<int> a2(&r2);
  std::printf("%d %d %d %d\n",
      (int)(a1.resource() == &r1),
      (int)(a1_d.resource() == &r1),
      (int)(a1 == a1_d),
      (int)(a1 != a2));

  // select_on_container_copy_construction uses current default resource
  std::pmr::set_default_resource(&r2);
  auto a_sel = a1.select_on_container_copy_construction();
  std::printf("%d\n", (int)(a_sel.resource() == &r2));
  std::pmr::set_default_resource(nullptr);

  // allocate/deallocate byte count and alignment forwarding
  std::pmr::polymorphic_allocator<Aligned32> a_al(&r1);
  Aligned32* p = a_al.allocate(3);
  std::printf("%d %zu %zu\n", r1.allocs, r1.last_bytes, r1.last_align);
  a_al.construct(p, 77);
  std::printf("%d\n", p->x);
  a_al.destroy(p);
  a_al.deallocate(p, 3);
  std::printf("%d %zu %zu\n", r1.deallocs, r1.last_bytes, r1.last_align);

  // allocator_traits propagation properties
  using Traits = std::allocator_traits<std::pmr::polymorphic_allocator<int>>;
  std::printf("%d %d %d\n",
      (int)Traits::propagate_on_container_copy_assignment::value,
      (int)Traits::propagate_on_container_move_assignment::value,
      (int)Traits::propagate_on_container_swap::value);

  // Three uses_allocator construction cases
  std::pmr::polymorphic_allocator<NoAlloc> a_na(&r1);
  NoAlloc* na = a_na.allocate(1);
  a_na.construct(na, 11);
  std::printf("%d\n", na->v);
  a_na.destroy(na);
  a_na.deallocate(na, 1);

  std::pmr::polymorphic_allocator<ArgTag> a_t(&r1);
  ArgTag* pt = a_t.allocate(1);
  a_t.construct(pt, 22);
  std::printf("%d %d\n", pt->v, (int)(pt->res == &r1));
  a_t.destroy(pt);
  a_t.deallocate(pt, 1);

  std::pmr::polymorphic_allocator<ArgTrail> a_tr(&r1);
  ArgTrail* ptr = a_tr.allocate(1);
  a_tr.construct(ptr, 33);
  std::printf("%d %d\n", ptr->v, (int)(ptr->res == &r1));
  a_tr.destroy(ptr);
  a_tr.deallocate(ptr, 1);

  // Pair construction and allocator propagation
  using Pair = std::pair<ArgTag, ArgTrail>;
  std::pmr::polymorphic_allocator<Pair> a_pr(&r1);
  Pair* pr = a_pr.allocate(1);
  a_pr.construct(pr, std::piecewise_construct, std::forward_as_tuple(44), std::forward_as_tuple(55));
  std::printf("%d %d %d %d\n",
      pr->first.v, (int)(pr->first.res == &r1),
      pr->second.v, (int)(pr->second.res == &r1));
  a_pr.destroy(pr);
  a_pr.deallocate(pr, 1);

  return 0;
}
