struct TrackingResource : public std::pmr::memory_resource {
  struct Rec {
    void* ptr;
    std::size_t bytes;
    std::size_t align;
    bool live;
  };
  Rec recs[128];
  int n;
  int allocs;
  int deallocs;
  int live_blocks;
  std::size_t live_bytes;
  std::size_t last_align;
  bool fail_next;

  TrackingResource()
      : n(0), allocs(0), deallocs(0), live_blocks(0), live_bytes(0), last_align(0), fail_next(false) {
    for (int i = 0; i < 128; ++i) {
      recs[i].ptr = nullptr;
      recs[i].bytes = 0;
      recs[i].align = 0;
      recs[i].live = false;
    }
  }

  void* do_allocate(std::size_t bytes, std::size_t alignment) override {
    if (fail_next) {
      fail_next = false;
      throw std::bad_alloc();
    }
    void* p = std::pmr::new_delete_resource()->allocate(bytes, alignment);
    ++allocs;
    last_align = alignment;
    if (n < 128) {
      recs[n].ptr = p;
      recs[n].bytes = bytes;
      recs[n].align = alignment;
      recs[n].live = true;
      ++n;
    }
    ++live_blocks;
    live_bytes += bytes;
    return p;
  }

  void do_deallocate(void* p, std::size_t bytes, std::size_t alignment) override {
    ++deallocs;
    for (int i = 0; i < n; ++i) {
      if (recs[i].live && recs[i].ptr == p && recs[i].bytes == bytes &&
          recs[i].align == alignment) {
        recs[i].live = false;
        --live_blocks;
        live_bytes -= bytes;
        break;
      }
    }
    std::pmr::new_delete_resource()->deallocate(p, bytes, alignment);
  }

  bool do_is_equal(const std::pmr::memory_resource& other) const noexcept override {
    return this == &other;
  }
};
