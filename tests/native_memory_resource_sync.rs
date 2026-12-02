use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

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

fn run_native(compiler: &str, extra_flags: &[&str]) -> Result<String, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let stdlib = root.join("stdlib");
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let src_path = std::env::temp_dir().join(format!("mr_sync_{id}_{c}.cpp"));
    let bin_path = std::env::temp_dir().join(format!("mr_sync_{id}_{c}.bin"));
    fs::write(&src_path, CONCURRENCY_SRC).map_err(|e| e.to_string())?;

    let mut cmd = Command::new(compiler);
    cmd.arg("-std=c++17")
        .arg("-nostdinc++")
        .arg("-fexceptions")
        .arg("-pthread")
        .arg("-fvisibility=hidden")
        .arg("-I")
        .arg(&stdlib);
    for flag in extra_flags {
        cmd.arg(flag);
    }
    cmd.arg(&src_path).arg("-o").arg(&bin_path);
    let compile = cmd.output().map_err(|e| format!("{compiler}: {e}"))?;
    let _ = fs::remove_file(&src_path);
    if !compile.status.success() {
        let _ = fs::remove_file(&bin_path);
        return Err(format!(
            "{compiler} compile failed: {}",
            String::from_utf8_lossy(&compile.stderr)
        ));
    }

    let run = Command::new(&bin_path)
        .output()
        .map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&bin_path);
    if !run.status.success() {
        return Err(format!(
            "{compiler} run failed ({}): {}",
            run.status,
            String::from_utf8_lossy(&run.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&run.stdout).into_owned())
}

#[test]
fn native_embedded_header_concurrency_gxx_tsan() -> Result<(), String> {
    let out = run_native("g++", &["-fsanitize=thread"])?;
    assert_eq!(out, "sync=1\n");
    Ok(())
}

#[test]
fn native_embedded_header_concurrency_clang_asan() -> Result<(), String> {
    let out = run_native("clang++", &["-fsanitize=address,undefined"])?;
    assert_eq!(out, "sync=1\n");
    Ok(())
}
