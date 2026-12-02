#include <cstdio>
#include <cstddef>
#include <memory_resource>
#include <new>
#include <type_traits>
#include <vector>

struct CountingResource : public std::pmr::memory_resource {
  int alloc_calls;
  int dealloc_calls;
  std::size_t live_bytes;

  CountingResource() : alloc_calls(0), dealloc_calls(0), live_bytes(0) {}

  void* do_allocate(std::size_t bytes, std::size_t alignment) override {
    ++alloc_calls;
    live_bytes += bytes;
    return std::pmr::new_delete_resource()->allocate(bytes, alignment);
  }

  void do_deallocate(void* p, std::size_t bytes, std::size_t alignment) override {
    ++dealloc_calls;
    live_bytes -= bytes;
    std::pmr::new_delete_resource()->deallocate(p, bytes, alignment);
  }

  bool do_is_equal(const std::pmr::memory_resource& other) const noexcept override {
    return this == &other;
  }
};

int main() {
  static_assert(std::is_same<std::pmr::vector<int>,
                             std::vector<int, std::pmr::polymorphic_allocator<int>>>::value,
                "");

  CountingResource r1;
  CountingResource r2;
  std::pmr::memory_resource* prev_def = std::pmr::set_default_resource(&r1);

  // Default capture, explicit resource, modifiers, capacity, copy/move/assign/swap
  {
    std::pmr::vector<int> a;
    a.push_back(1);
    a.emplace_back(2);
    a.insert(a.begin() + 1, 10);
    a.emplace(a.end(), 3);
    a.erase(a.begin());
    a.reserve(16);
    a.resize(5, 7);
    a.shrink_to_fit();

    std::pmr::vector<int> b(&r2);
    b.assign(3, 9);

    // Copy construction uses current default resource (SOCCC) vs explicit allocator.
    std::pmr::set_default_resource(&r2);
    std::pmr::vector<int> c_def(a);
    std::pmr::vector<int> c_exp(a, &r1);
    std::pmr::set_default_resource(&r1);

    // Move construction: equal transfers storage without allocating; unequal relocates.
    int* a_data = a.data();
    int r1_before_eq_move = r1.alloc_calls;
    std::pmr::vector<int> m_eq(std::move(a), &r1);
    int eq_moved_ptr = (m_eq.data() == a_data) && (r1.alloc_calls == r1_before_eq_move);

    int r2_before_uneq_move = r2.alloc_calls;
    std::pmr::vector<int> m_uneq(std::move(c_exp), &r2);
    int uneq_moved = (m_uneq.get_allocator().resource() == &r2) &&
                     (r2.alloc_calls > r2_before_uneq_move) &&
                     (m_uneq.size() == 5 && m_uneq[0] == 10);

    // Copy/move assignment retain destination allocator.
    c_def = m_eq;
    int copy_assign_kept = (c_def.get_allocator().resource() == &r2) && (c_def == m_eq);

    int* m_eq_data = m_eq.data();
    std::pmr::vector<int> dst_eq(&r1);
    dst_eq = std::move(m_eq);
    int move_assign_eq = (dst_eq.data() == m_eq_data) && (dst_eq.get_allocator().resource() == &r1);

    std::pmr::vector<int> dst_uneq(&r2);
    dst_uneq = std::move(dst_eq);
    int move_assign_uneq =
        (dst_uneq.get_allocator().resource() == &r2) && (dst_uneq.size() == 5 && dst_uneq[4] == 7);

    // Equal allocator swap.
    std::pmr::vector<int> s1({1, 2}, &r1);
    std::pmr::vector<int> s2({3, 4, 5}, &r1);
    s1.swap(s2);
    int swap_ok = (s1.size() == 3 && s2.size() == 2 && s1[0] == 3 && s2[1] == 2);

    std::printf("%d %d %d %d %d %d %d %d\n",
                a_data != nullptr && b.size() == 3,
                c_def.get_allocator().resource() == &r2,
                eq_moved_ptr,
                uneq_moved,
                copy_assign_kept,
                move_assign_eq,
                move_assign_uneq,
                swap_ok);
  }
  std::printf("%d %d\n", r1.live_bytes == 0, r2.live_bytes == 0);

  // std::pmr::vector<bool>
  {
    std::pmr::vector<bool> vb1(&r1);
    for (int i = 0; i < 40; ++i) vb1.push_back((i % 3) == 0);
    vb1[1] = true;
    vb1[0].flip();
    vb1.reserve(96);
    vb1.resize(50, true);
    vb1.shrink_to_fit();

    std::pmr::vector<bool> vb2(&r2);
    vb2 = vb1;
    std::pmr::vector<bool> vb3(std::move(vb1), &r2);
    int vb_ok = (vb2.get_allocator().resource() == &r2) &&
                (vb3.get_allocator().resource() == &r2) &&
                (vb2.size() == 50 && !vb2[0] && vb2[1] && vb2[49]) &&
                (vb2 == vb3);
    std::pmr::vector<bool> vb4({true, false}, &r2);
    vb4.swap(vb2);
    vb_ok = vb_ok && (vb4.size() == 50 && vb2.size() == 2 && vb2[0] && !vb2[1]);
    std::printf("%d\n", vb_ok);
  }

  // Nested allocator-aware containers across monotonic/pool resources
  alignas(64) unsigned char arena[65536];
  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 8;
  opts.largest_required_pool_block = 128;
  std::pmr::monotonic_buffer_resource mbr(arena, sizeof(arena), std::pmr::null_memory_resource());
  std::pmr::unsynchronized_pool_resource upr(opts, &mbr);
  {
    std::pmr::vector<std::pmr::vector<int>> nv(&upr);
    nv.emplace_back(3, 5);
    std::pmr::vector<int> other({8, 9}, &r1);
    nv.push_back(other);
    int nested_prop = (nv[0].get_allocator().resource() == &upr) &&
                      (nv[1].get_allocator().resource() == &upr) &&
                      (nv[0][2] == 5 && nv[1][1] == 9);
    std::printf("%d\n", nested_prop);
  }

  std::pmr::set_default_resource(prev_def);
  std::printf("%d %d\n", r1.live_bytes == 0, r2.live_bytes == 0);
  return 0;
}
