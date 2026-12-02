#include <cstdio>
#include <cstddef>
#include <memory_resource>
#include <new>

struct CountingUpstream : public std::pmr::memory_resource {
  struct Block {
    void* ptr;
    std::size_t bytes;
    std::size_t align;
    bool active;
  };

  Block blocks[64];
  int count;
  int alloc_calls;
  int dealloc_calls;
  int active_blocks;
  bool fail_next;

  CountingUpstream()
      : count(0), alloc_calls(0), dealloc_calls(0), active_blocks(0), fail_next(false) {
    for (int i = 0; i < 64; ++i) {
      blocks[i].ptr = nullptr;
      blocks[i].bytes = 0;
      blocks[i].align = 0;
      blocks[i].active = false;
    }
  }

  void* do_allocate(std::size_t bytes, std::size_t alignment) override {
    if (fail_next) {
      fail_next = false;
      throw std::bad_alloc();
    }
    ++alloc_calls;
    void* p = std::pmr::new_delete_resource()->allocate(bytes, alignment);
    if (count < 64) {
      blocks[count].ptr = p;
      blocks[count].bytes = bytes;
      blocks[count].align = alignment;
      blocks[count].active = true;
      ++count;
    }
    ++active_blocks;
    return p;
  }

  void do_deallocate(void* p, std::size_t bytes, std::size_t alignment) override {
    ++dealloc_calls;
    for (int i = 0; i < count; ++i) {
      if (blocks[i].active && blocks[i].ptr == p && blocks[i].bytes == bytes &&
          blocks[i].align == alignment) {
        blocks[i].active = false;
        --active_blocks;
        break;
      }
    }
    std::pmr::new_delete_resource()->deallocate(p, bytes, alignment);
  }

  bool do_is_equal(const std::pmr::memory_resource& other) const noexcept override {
    return this == &other;
  }
};

static bool is_aligned(void* p, std::size_t a) {
  return (reinterpret_cast<std::size_t>(p) & (a - 1)) == 0;
}

int main() {
  CountingUpstream up;
  CountingUpstream up2;
  std::pmr::memory_resource* prev_def = std::pmr::set_default_resource(&up);

  std::pmr::pool_options custom_opts;
  custom_opts.max_blocks_per_chunk = 16;
  custom_opts.largest_required_pool_block = 64;

  // All 4 constructors + upstream_resource() + options() + equality
  {
    std::pmr::unsynchronized_pool_resource p0;
    std::pmr::unsynchronized_pool_resource p1(&up);
    std::pmr::unsynchronized_pool_resource p2(custom_opts);
    std::pmr::unsynchronized_pool_resource p3(custom_opts, &up2);

    std::pmr::pool_options o0 = p0.options();
    std::pmr::pool_options o2 = p2.options();
    std::printf("%d %d %d %d %d %d\n",
                p0.upstream_resource() == &up,
                p1.upstream_resource() == &up,
                p2.upstream_resource() == &up,
                p3.upstream_resource() == &up2,
                o0.max_blocks_per_chunk > 0 && o0.largest_required_pool_block > 0,
                o2.max_blocks_per_chunk >= 16 && o2.largest_required_pool_block >= 64);

    std::printf("%d %d %d %d\n",
                p1 == p1,
                p1 != p2,
                p1.is_equal(p1),
                !p1.is_equal(p2));
  }
  std::pmr::set_default_resource(prev_def);

  // Size classes, freed-block reuse, chunk growth, oversized dealloc, zero-byte, release/reuse, dtor
  {
    std::pmr::unsynchronized_pool_resource pool(custom_opts, &up);
    void* z0 = pool.allocate(0, 1);
    void* a1 = pool.allocate(16, 8);
    void* a2 = pool.allocate(16, 8);
    void* b1 = pool.allocate(48, 8);
    int allocs_before_reuse = up.alloc_calls;
    pool.deallocate(a1, 16, 8);
    void* a3 = pool.allocate(16, 8);
    int reused = (a3 != nullptr) && (up.alloc_calls == allocs_before_reuse);

    // Exhaust initial chunk to force growth.
    void* pts[24];
    for (int i = 0; i < 24; ++i) {
      pts[i] = pool.allocate(32, 8);
    }
    int grew = (pts[23] != nullptr) && is_aligned(pts[23], 8) && (up.alloc_calls > allocs_before_reuse);

    // Oversized request (> largest_required_pool_block) & over-aligned request (> max_align_t).
    int deallocs_before_big = up.dealloc_calls;
    void* big = pool.allocate(256, 32);
    pool.deallocate(big, 256, 32);
    int big_freed = (up.dealloc_calls > deallocs_before_big) && is_aligned(big, 32);

    // Upstream failure leaves existing pool usable.
    up.fail_next = true;
    int caught = 0;
    try {
      (void)pool.allocate(512, 64);
    } catch (const std::bad_alloc&) {
      caught = 1;
    }

    // Release with outstanding allocations, repeated release, reuse after release.
    pool.release();
    int rel1 = (up.active_blocks == 0) && (up.dealloc_calls == up.alloc_calls);
    pool.release();
    int rel2 = (up.active_blocks == 0) && (up.dealloc_calls == up.alloc_calls);

    void* after_rel = pool.allocate(16, 8);
    int reuse_pool = (after_rel != nullptr) && (up.active_blocks >= 1);

    std::printf("%d %d %d %d %d %d %d %d\n",
                z0 != nullptr && a2 != nullptr && b1 != nullptr,
                reused,
                grew,
                big_freed,
                caught,
                rel1,
                rel2,
                reuse_pool);
  }
  std::printf("%d %d\n", up.active_blocks == 0, up.dealloc_calls == up.alloc_calls);

  // polymorphic_allocator + monotonic_buffer_resource as upstream
  alignas(64) unsigned char arena[4096];
  std::pmr::monotonic_buffer_resource mbr(arena, sizeof(arena), &up);
  int prev_up_allocs = up.alloc_calls;
  {
    std::pmr::unsynchronized_pool_resource pooled(custom_opts, &mbr);
    std::pmr::polymorphic_allocator<int> pa(&pooled);
    int* arr = pa.allocate(8);
    for (int i = 0; i < 8; ++i) {
      int* elem = arr + i;
      pa.construct(elem, i + 10);
    }
    int sum = 0;
    for (int i = 0; i < 8; ++i) {
      sum += arr[i];
      pa.destroy(arr + i);
    }
    pa.deallocate(arr, 8);
    std::printf("%d %d\n", sum, up.alloc_calls == prev_up_allocs);
  }
  return 0;
}
