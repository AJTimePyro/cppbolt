use super::native::run_embedded;

const CONCURRENCY_SRC: &str = r#"#include <memory_resource>
#include <cstdio>
#include <pthread.h>

struct Custom : std::pmr::memory_resource {
  void* do_allocate(size_t b, size_t a) override { return ::operator new(b, (std::align_val_t)a); }
  void do_deallocate(void* p, size_t b, size_t a) override { ::operator delete(p, b, (std::align_val_t)a); }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this == &o; }
};

static Custom custom_res;

static void* worker(void*) {
  auto* nd = std::pmr::new_delete_resource();
  auto* nl = std::pmr::null_memory_resource();
  for (int i = 0; i < 1000; ++i) {
    std::pmr::set_default_resource(&custom_res);
    auto* cur = std::pmr::get_default_resource();
    if (cur != &custom_res && cur != nd) return nullptr;
    std::pmr::set_default_resource(nullptr);
    cur = std::pmr::get_default_resource();
    if (cur != &custom_res && cur != nd) return nullptr;
    void* p = nd->allocate(16, 16);
    nd->deallocate(p, 16, 16);
    if (nd == nl) return nullptr;
  }
  return (void*)1;
}

int main() {
  pthread_t t[4];
  for (int i = 0; i < 4; ++i) pthread_create(&t[i], nullptr, worker, nullptr);
  int ok = 1;
  for (int i = 0; i < 4; ++i) {
    void* res = nullptr;
    pthread_join(t[i], &res);
    if (res != (void*)1) ok = 0;
  }
  std::pmr::set_default_resource(nullptr);
  ok = ok && (std::pmr::get_default_resource() == std::pmr::new_delete_resource());
  std::printf("sync=%d\n", ok);
  return ok ? 0 : 1;
}
"#;

#[test]
fn native_embedded_header_concurrency_gxx_tsan() -> Result<(), String> {
    let out = run_embedded(
        CONCURRENCY_SRC,
        "g++",
        &["-fexceptions", "-fsanitize=thread"],
    )?;
    assert_eq!(out, "sync=1\n");
    Ok(())
}

#[test]
fn native_embedded_header_concurrency_clang_asan() -> Result<(), String> {
    let out = run_embedded(
        CONCURRENCY_SRC,
        "clang++",
        &["-fexceptions", "-fsanitize=address,undefined"],
    )?;
    assert_eq!(out, "sync=1\n");
    Ok(())
}
