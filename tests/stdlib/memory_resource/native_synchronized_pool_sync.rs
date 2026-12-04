use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

const CONCURRENCY_SRC: &str = r#"#include <memory_resource>
#include <cstdio>
#include <cstddef>
#include <new>
#include <pthread.h>

static void fill_bytes(void* p, std::size_t sz, unsigned char tag) {
  unsigned char* b = static_cast<unsigned char*>(p);
  for (std::size_t i = 0; i < sz; ++i) b[i] = tag;
}

static bool check_bytes(const void* p, std::size_t sz, unsigned char tag) {
  const unsigned char* b = static_cast<const unsigned char*>(p);
  for (std::size_t i = 0; i < sz; ++i) {
    if (b[i] != tag) return false;
  }
  return true;
}

struct SyncUpstream : std::pmr::memory_resource {
  int allocs = 0;
  int deallocs = 0;
  int live_blocks = 0;
  std::size_t live_bytes = 0;
  bool fail_mode = false;
  int fail_counter = 0;

  void* do_allocate(std::size_t b, std::size_t a) override {
    int mode = __atomic_load_n(&fail_mode, __ATOMIC_ACQUIRE);
    if (mode) {
      int n = __atomic_add_fetch(&fail_counter, 1, __ATOMIC_ACQ_REL);
      if ((n % 5) == 0) {
        throw std::bad_alloc();
      }
    }
    void* p = ::operator new(b, static_cast<std::align_val_t>(a));
    __atomic_add_fetch(&allocs, 1, __ATOMIC_RELAXED);
    __atomic_add_fetch(&live_blocks, 1, __ATOMIC_RELAXED);
    __atomic_add_fetch(&live_bytes, b, __ATOMIC_RELAXED);
    return p;
  }

  void do_deallocate(void* p, std::size_t b, std::size_t a) override {
    __atomic_add_fetch(&deallocs, 1, __ATOMIC_RELAXED);
    __atomic_sub_fetch(&live_blocks, 1, __ATOMIC_RELAXED);
    __atomic_sub_fetch(&live_bytes, b, __ATOMIC_RELAXED);
    ::operator delete(p, b, static_cast<std::align_val_t>(a));
  }

  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
    return this == &o;
  }
};

struct WorkerArg {
  std::pmr::synchronized_pool_resource* pool;
  int tid;
  int failed;
};

struct HandoffSlot {
  void* ptr;
  std::size_t bytes;
  std::size_t align;
  unsigned char tag;
};

static const int NUM_THREADS = 4;
static const int SLOTS_PER_THREAD = 64;
static HandoffSlot g_handoff[NUM_THREADS][SLOTS_PER_THREAD];

static void* worker_alloc_dealloc(void* raw) {
  WorkerArg* arg = static_cast<WorkerArg*>(raw);
  std::pmr::synchronized_pool_resource* pool = arg->pool;
  int tid = arg->tid;

  const std::size_t sizes[4] = {16, 48, 96, 256};
  const std::size_t aligns[4] = {8, 8, 16, 32};

  void* held[16];
  std::size_t held_sz[16];
  std::size_t held_al[16];

  for (int round = 0; round < 20; ++round) {
    for (int i = 0; i < 16; ++i) {
      int idx = (round + i + tid) & 3;
      std::size_t sz = sizes[idx];
      std::size_t al = aligns[idx];
      void* p = pool->allocate(sz, al);
      if ((reinterpret_cast<std::size_t>(p) & (al - 1)) != 0) {
        arg->failed = 1;
        return nullptr;
      }
      unsigned char tag = static_cast<unsigned char>((tid * 37 + round * 13 + i) & 0xFF);
      fill_bytes(p, sz, tag);
      held[i] = p;
      held_sz[i] = sz;
      held_al[i] = al;
    }
    for (int i = 0; i < 16; ++i) {
      unsigned char tag = static_cast<unsigned char>((tid * 37 + round * 13 + i) & 0xFF);
      if (!check_bytes(held[i], held_sz[i], tag)) {
        arg->failed = 1;
        return nullptr;
      }
      pool->deallocate(held[i], held_sz[i], held_al[i]);
    }
  }
  return (void*)1;
}

static void* worker_produce(void* raw) {
  WorkerArg* arg = static_cast<WorkerArg*>(raw);
  for (int i = 0; i < SLOTS_PER_THREAD; ++i) {
    std::size_t sz = (i % 4 == 3) ? 192 : (16 + (i % 3) * 16);
    std::size_t al = (i % 4 == 3) ? 32 : 8;
    void* p = arg->pool->allocate(sz, al);
    unsigned char tag = static_cast<unsigned char>((arg->tid * 17 + i) & 0xFF);
    fill_bytes(p, sz, tag);
    g_handoff[arg->tid][i].ptr = p;
    g_handoff[arg->tid][i].bytes = sz;
    g_handoff[arg->tid][i].align = al;
    g_handoff[arg->tid][i].tag = tag;
  }
  return (void*)1;
}

static void* worker_consume(void* raw) {
  WorkerArg* arg = static_cast<WorkerArg*>(raw);
  int src = (arg->tid + 1) % NUM_THREADS;
  for (int i = 0; i < SLOTS_PER_THREAD; ++i) {
    HandoffSlot s = g_handoff[src][i];
    if (!check_bytes(s.ptr, s.bytes, s.tag)) {
      arg->failed = 1;
      return nullptr;
    }
    arg->pool->deallocate(s.ptr, s.bytes, s.align);
  }
  return (void*)1;
}

static void* worker_failures(void* raw) {
  WorkerArg* arg = static_cast<WorkerArg*>(raw);
  int caught = 0;
  for (int i = 0; i < 40; ++i) {
    try {
      void* p = arg->pool->allocate(256, 32);
      fill_bytes(p, 256, 0xA5);
      arg->pool->deallocate(p, 256, 32);
    } catch (const std::bad_alloc&) {
      ++caught;
    }
  }
  if (caught == 0) {
    arg->failed = 1;
    return nullptr;
  }
  return (void*)1;
}

int main() {
  SyncUpstream up;
  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 8;
  opts.largest_required_pool_block = 128;

  int ok = 1;
  {
    std::pmr::synchronized_pool_resource pool(opts, &up);
    pthread_t th[NUM_THREADS];
    WorkerArg args[NUM_THREADS];

    // Phase 1: Concurrent allocate/deallocate mixed pooled & oversized.
    for (int i = 0; i < NUM_THREADS; ++i) {
      args[i] = {&pool, i, 0};
      pthread_create(&th[i], nullptr, worker_alloc_dealloc, &args[i]);
    }
    for (int i = 0; i < NUM_THREADS; ++i) {
      void* ret = nullptr;
      pthread_join(th[i], &ret);
      if (ret != (void*)1 || args[i].failed) ok = 0;
    }

    // Phase 2: Allocate on producer threads, deallocate on consumer threads.
    for (int i = 0; i < NUM_THREADS; ++i) {
      args[i] = {&pool, i, 0};
      pthread_create(&th[i], nullptr, worker_produce, &args[i]);
    }
    for (int i = 0; i < NUM_THREADS; ++i) {
      void* ret = nullptr;
      pthread_join(th[i], &ret);
      if (ret != (void*)1 || args[i].failed) ok = 0;
    }
    for (int i = 0; i < NUM_THREADS; ++i) {
      args[i] = {&pool, i, 0};
      pthread_create(&th[i], nullptr, worker_consume, &args[i]);
    }
    for (int i = 0; i < NUM_THREADS; ++i) {
      void* ret = nullptr;
      pthread_join(th[i], &ret);
      if (ret != (void*)1 || args[i].failed) ok = 0;
    }

    // Phase 3: Concurrent allocation failure & lock recovery.
    __atomic_store_n(&up.fail_mode, true, __ATOMIC_RELEASE);
    for (int i = 0; i < NUM_THREADS; ++i) {
      args[i] = {&pool, i, 0};
      pthread_create(&th[i], nullptr, worker_failures, &args[i]);
    }
    for (int i = 0; i < NUM_THREADS; ++i) {
      void* ret = nullptr;
      pthread_join(th[i], &ret);
      if (ret != (void*)1 || args[i].failed) ok = 0;
    }
    __atomic_store_n(&up.fail_mode, false, __ATOMIC_RELEASE);

    // Phase 4: Release after workers finish and reuse across new workers.
    pool.release();
    if (up.live_blocks != 0 || up.live_bytes != 0) ok = 0;
    for (int i = 0; i < NUM_THREADS; ++i) {
      args[i] = {&pool, i, 0};
      pthread_create(&th[i], nullptr, worker_alloc_dealloc, &args[i]);
    }
    for (int i = 0; i < NUM_THREADS; ++i) {
      void* ret = nullptr;
      pthread_join(th[i], &ret);
      if (ret != (void*)1 || args[i].failed) ok = 0;
    }
  }

  ok = ok && (up.live_blocks == 0) && (up.live_bytes == 0) && (up.allocs == up.deallocs);
  std::printf("pool_sync=%d\n", ok);
  return ok ? 0 : 1;
}
"#;

const NOEX_CONCURRENCY_SRC: &str = r#"#include <memory_resource>
#include <cstdio>
#include <cstddef>
#include <pthread.h>

struct WorkerArg {
  std::pmr::synchronized_pool_resource* pool;
  int tid;
  int failed;
};

static void* worker_noex(void* raw) {
  WorkerArg* arg = static_cast<WorkerArg*>(raw);
  for (int i = 0; i < 64; ++i) {
    void* p = arg->pool->allocate(32, 8);
    unsigned char* b = static_cast<unsigned char*>(p);
    for (std::size_t k = 0; k < 32; ++k) b[k] = static_cast<unsigned char>(arg->tid + 1);
    arg->pool->deallocate(p, 32, 8);
  }
  return (void*)1;
}

int main() {
  std::pmr::synchronized_pool_resource pool;
  pthread_t th[4];
  WorkerArg args[4];
  int ok = 1;
  for (int i = 0; i < 4; ++i) {
    args[i] = {&pool, i, 0};
    pthread_create(&th[i], nullptr, worker_noex, &args[i]);
  }
  for (int i = 0; i < 4; ++i) {
    void* ret = nullptr;
    pthread_join(th[i], &ret);
    if (ret != (void*)1 || args[i].failed) ok = 0;
  }
  pool.release();
  void* p = pool.allocate(16, 8);
  pool.deallocate(p, 16, 8);
  std::printf("noex_sync=%d\n", ok);
  return ok ? 0 : 1;
}
"#;

fn run_native(src: &str, compiler: &str, extra_flags: &[&str]) -> Result<String, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let stdlib = root.join("stdlib");
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let src_path = std::env::temp_dir().join(format!("spr_sync_{id}_{c}.cpp"));
    let bin_path = std::env::temp_dir().join(format!("spr_sync_{id}_{c}.bin"));
    fs::write(&src_path, src).map_err(|e| e.to_string())?;

    let mut cmd = Command::new(compiler);
    cmd.arg("-std=c++17")
        .arg("-nostdinc++")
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
fn synchronized_pool_gxx_tsan() -> Result<(), String> {
    let out = run_native(
        CONCURRENCY_SRC,
        "g++",
        &["-fexceptions", "-fsanitize=thread"],
    )?;
    assert_eq!(out, "pool_sync=1\n");
    Ok(())
}

#[test]
fn synchronized_pool_gxx_asan_ubsan() -> Result<(), String> {
    let out = run_native(
        CONCURRENCY_SRC,
        "g++",
        &["-fexceptions", "-fsanitize=address,undefined"],
    )?;
    assert_eq!(out, "pool_sync=1\n");
    Ok(())
}

#[test]
fn synchronized_pool_clang_asan_ubsan() -> Result<(), String> {
    let out = run_native(
        CONCURRENCY_SRC,
        "clang++",
        &["-fexceptions", "-fsanitize=address,undefined"],
    )?;
    assert_eq!(out, "pool_sync=1\n");
    Ok(())
}

#[test]
fn synchronized_pool_no_exceptions_native() -> Result<(), String> {
    let out_g = run_native(
        NOEX_CONCURRENCY_SRC,
        "g++",
        &["-fno-exceptions", "-pthread"],
    )?;
    assert_eq!(out_g, "noex_sync=1\n");
    let out_c = run_native(
        NOEX_CONCURRENCY_SRC,
        "clang++",
        &["-fno-exceptions", "-pthread"],
    )?;
    assert_eq!(out_c, "noex_sync=1\n");
    Ok(())
}

#[test]
fn native_aligned_nothrow_traits_and_tuple_assignment() -> Result<(), String> {
    let source = r#"
#include <cstdio>
#include <new>
#include <tuple>
#include <type_traits>

struct alignas(64) Aligned { int value; };
struct Immobile {
    Immobile(Immobile&&) = delete;
    Immobile& operator=(Immobile&&) = delete;
};
struct ThrowingSwap {};
void swap(ThrowingSwap&, ThrowingSwap&) noexcept(false);

static_assert(std::is_nothrow_swappable_v<int>);
static_assert(std::is_swappable_with_v<int&, int&>);
static_assert(!std::is_swappable_v<Immobile>);
static_assert(!std::is_nothrow_swappable_with_v<ThrowingSwap&, ThrowingSwap&>);
static_assert(!std::is_swappable_v<void>);

int main() {
    Aligned* p = new (std::nothrow) Aligned{5};
    std::tuple<int> a(1);
    const std::tuple<int> b(9);
    a = b;
    std::printf("%d %d\n", p ? p->value : 0, std::get<0>(a));
    delete p;
}
"#;
    for compiler in ["g++", "clang++"] {
        assert_eq!(run_native(source, compiler, &["-fno-exceptions"])?, "5 9\n");
    }
    Ok(())
}
