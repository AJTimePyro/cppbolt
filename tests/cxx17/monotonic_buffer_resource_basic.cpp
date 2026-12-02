#include <cstdio>
#include <cstddef>
#include <memory>
#include <memory_resource>
#include <new>
#include <utility>

struct RecordingUpstream : public std::pmr::memory_resource {
  struct Block {
    void* ptr;
    std::size_t bytes;
    std::size_t align;
    bool active;
  };

  Block blocks[16];
  int block_count;
  int alloc_calls;
  int dealloc_calls;
  int active_blocks;
  bool fail_next;
  void* forbidden_buf_begin;
  void* forbidden_buf_end;
  bool saw_forbidden_dealloc;

  RecordingUpstream()
      : block_count(0),
        alloc_calls(0),
        dealloc_calls(0),
        active_blocks(0),
        fail_next(false),
        forbidden_buf_begin(nullptr),
        forbidden_buf_end(nullptr),
        saw_forbidden_dealloc(false) {
    for (int i = 0; i < 16; ++i) {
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
    if (block_count < 16) {
      blocks[block_count].ptr = p;
      blocks[block_count].bytes = bytes;
      blocks[block_count].align = alignment;
      blocks[block_count].active = true;
      ++block_count;
    }
    ++active_blocks;
    return p;
  }

  void do_deallocate(void* p, std::size_t bytes, std::size_t alignment) override {
    ++dealloc_calls;
    if (forbidden_buf_begin != nullptr && p >= forbidden_buf_begin && p < forbidden_buf_end) {
      saw_forbidden_dealloc = true;
    }
    for (int i = 0; i < block_count; ++i) {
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

struct TrackedPairItem {
  int value;
  bool used_alloc;
  using allocator_type = std::pmr::polymorphic_allocator<TrackedPairItem>;

  TrackedPairItem(std::allocator_arg_t, allocator_type, int v)
      : value(v), used_alloc(true) {}
  explicit TrackedPairItem(int v) : value(v), used_alloc(false) {}
};

static bool is_aligned(void* p, std::size_t a) {
  return (reinterpret_cast<std::size_t>(p) & (a - 1)) == 0;
}

int main() {
  RecordingUpstream up;
  std::pmr::memory_resource* prev_default = std::pmr::set_default_resource(&up);

  // All 6 constructors + upstream_resource() identity
  alignas(64) unsigned char buf1[128];
  alignas(64) unsigned char buf2[128];
  {
    std::pmr::monotonic_buffer_resource r0;
    std::pmr::monotonic_buffer_resource r1(64);
    std::pmr::monotonic_buffer_resource r2(buf1, sizeof(buf1));
    std::pmr::monotonic_buffer_resource r3(std::pmr::null_memory_resource());
    std::pmr::monotonic_buffer_resource r4(32, &up);
    std::pmr::monotonic_buffer_resource r5(buf2, sizeof(buf2), &up);

    std::printf("%d %d %d %d %d %d\n",
                r0.upstream_resource() == &up,
                r1.upstream_resource() == &up,
                r2.upstream_resource() == &up,
                r3.upstream_resource() == std::pmr::null_memory_resource(),
                r4.upstream_resource() == &up,
                r5.upstream_resource() == &up);

    // Identity-based equality
    std::printf("%d %d %d %d\n",
                r4 == r4,
                r4 != r5,
                r4.is_equal(r4),
                !r4.is_equal(r5));
  }
  std::pmr::set_default_resource(prev_default);

  // Supplied buffer allocation, exhaustion, zero-byte, extended align, deallocate no-op, release/reuse
  up.forbidden_buf_begin = buf1;
  up.forbidden_buf_end = buf1 + sizeof(buf1);
  {
    std::pmr::monotonic_buffer_resource mbr(buf1, sizeof(buf1), &up);
    void* z0 = mbr.allocate(0, 1);
    void* a1 = mbr.allocate(16, 16);
    void* a2 = mbr.allocate(32, 32);
    int in_buf = (z0 >= buf1 && z0 <= buf1 + sizeof(buf1)) &&
                 (a1 >= buf1 && a1 < buf1 + sizeof(buf1)) &&
                 (a2 >= buf1 && a2 < buf1 + sizeof(buf1));
    int aligned_ok = is_aligned(a1, 16) && is_aligned(a2, 32) && z0 != nullptr && a1 != a2;
    int no_up_yet = (up.alloc_calls == 0);

    // Individual deallocate is a no-op
    mbr.deallocate(a1, 16, 16);
    int no_dealloc = (up.dealloc_calls == 0);

    // Exhaust buffer -> upstream chunks + extended alignment
    void* u1 = mbr.allocate(256, 64);
    void* u2 = mbr.allocate(300, 32);
    void* u3 = mbr.allocate(512, 16);
    int up_ok = (up.alloc_calls >= 1) && (up.active_blocks >= 1) &&
                is_aligned(u1, 64) && is_aligned(u2, 32) && is_aligned(u3, 16) &&
                (u1 != u2 && u2 != u3);

    // Upstream failure leaves existing state intact
    up.fail_next = true;
    int caught = 0;
    try {
      (void)mbr.allocate(4096, 64);
    } catch (const std::bad_alloc&) {
      caught = 1;
    }

    // Repeated release() returns all owned upstream chunks once and allows buffer reuse
    mbr.release();
    int after_rel1 = (up.active_blocks == 0) && (up.dealloc_calls == up.alloc_calls);
    mbr.release();
    int after_rel2 = (up.active_blocks == 0) && (up.dealloc_calls == up.alloc_calls);

    int prev_allocs = up.alloc_calls;
    void* r_again = mbr.allocate(32, 16);
    int reused_buf = (r_again >= buf1 && r_again < buf1 + sizeof(buf1)) &&
                     (up.alloc_calls == prev_allocs);

    // Force one more upstream chunk to verify destructor cleanup
    void* u4 = mbr.allocate(256, 64);
    int more_up = (u4 != nullptr) && (up.active_blocks >= 1);

    std::printf("%d %d %d %d %d %d %d %d %d %d\n",
                in_buf, aligned_ok, no_up_yet, no_dealloc,
                up_ok, caught, after_rel1, after_rel2, reused_buf, more_up);
  }
  std::printf("%d %d %d\n",
              up.active_blocks == 0,
              up.dealloc_calls == up.alloc_calls,
              !up.saw_forbidden_dealloc);

  // Integration with polymorphic_allocator and std::align
  alignas(16) unsigned char raw_space[64];
  void* ptr = raw_space + 1;
  std::size_t space = sizeof(raw_space) - 1;
  void* aligned_ptr = std::align(16, 16, ptr, space);
  int std_align_ok = (aligned_ptr == raw_space + 16) && (ptr == aligned_ptr) && (space == 48);

  alignas(32) unsigned char poly_buf[256];
  std::pmr::monotonic_buffer_resource poly_mbr(poly_buf, sizeof(poly_buf), &up);
  std::pmr::polymorphic_allocator<TrackedPairItem> pa(&poly_mbr);
  TrackedPairItem* p = pa.allocate(1);
  pa.construct(p, 88);
  std::printf("%d %d %d %d\n", std_align_ok, p->value, p->used_alloc, 99);
  pa.destroy(p);
  pa.deallocate(p, 1);
  return 0;
}
