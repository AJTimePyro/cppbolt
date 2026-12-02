use cppbolt::{IncludeProvider, ResolvedInclude, compile_with_provider};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone)]
struct RepoIncludes {
    stdlib: PathBuf,
}

impl IncludeProvider for RepoIncludes {
    fn read_include(&self, name: &str) -> Option<String> {
        fs::read_to_string(name).ok()
    }
    fn resolve_include(
        &self,
        name: &str,
        including_file: Option<&str>,
        quoted: bool,
    ) -> Option<ResolvedInclude> {
        let mut candidates = Vec::new();
        if quoted
            && let Some(including) = including_file
            && let Some(parent) = Path::new(including).parent()
            && !parent.as_os_str().is_empty()
        {
            candidates.push(parent.join(name));
        }
        candidates.push(self.stdlib.join(name));
        candidates.push(PathBuf::from(name));
        for cand in candidates {
            if let Some(content) = self.read_include(cand.to_string_lossy().as_ref()) {
                return Some(ResolvedInclude {
                    name: cand.to_string_lossy().to_string(),
                    content,
                });
            }
        }
        None
    }
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn run(source: &str) -> Result<String, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    let wasm = compile_with_provider(source, "<input>", 256, &includes)
        .map_err(|e| format!("Compilation error: {e}"))?;
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let wasm_path = std::env::temp_dir().join(format!("spr_wasm_{id}_{c}.wasm"));
    fs::write(&wasm_path, wasm).map_err(|e| format!("Failed to write wasm: {e}"))?;
    let host_js = root.join("web/host.js");
    let script = format!(
        r#"
const fs = require("fs");
const {{ createWasmHost }} = require({:?});
const bytes = fs.readFileSync({:?});
const host = createWasmHost({{ stdin: "", onExit: code => {{
    process.stdout.write(host.getStdout());
    process.exit(code);
}} }});
WebAssembly.instantiate(bytes, host.imports).then(({{ instance }}) => {{
    const ret = instance.exports.main();
    process.stdout.write(host.getStdout());
    if (ret) process.exit(ret);
}}).catch(err => {{
    console.error("WASM_TRAP:", err.message);
    process.exit(134);
}});
"#,
        host_js, wasm_path
    );
    let output = Command::new("node")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|e| format!("Failed to run node: {e}"))?;
    let _ = fs::remove_file(&wasm_path);
    if !output.status.success() {
        return Err(format!(
            "Execution failed ({}):\nstdout: {}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn compile_err(source: &str) -> Result<String, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    match compile_with_provider(source, "<input>", 256, &includes) {
        Ok(_) => Err("expected compilation failure, succeeded".to_string()),
        Err(e) => Ok(e.to_string()),
    }
}

const TRACKING_UPSTREAM: &str = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>
#include <new>

struct TrackUpstream : public std::pmr::memory_resource {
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
  int live_count;
  std::size_t live_bytes;
  bool fail_next;

  TrackUpstream()
      : n(0), allocs(0), deallocs(0), live_count(0), live_bytes(0), fail_next(false) {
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
    ++allocs;
    void* p = std::pmr::new_delete_resource()->allocate(bytes, alignment);
    if (n < 128) {
      recs[n].ptr = p;
      recs[n].bytes = bytes;
      recs[n].align = alignment;
      recs[n].live = true;
      ++n;
    }
    ++live_count;
    live_bytes += bytes;
    return p;
  }

  void do_deallocate(void* p, std::size_t bytes, std::size_t alignment) override {
    ++deallocs;
    for (int i = 0; i < n; ++i) {
      if (recs[i].live && recs[i].ptr == p && recs[i].bytes == bytes &&
          recs[i].align == alignment) {
        recs[i].live = false;
        --live_count;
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
"#;

#[test]
fn constructors_options_and_upstream_identity() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_UPSTREAM}
int main() {{
  TrackUpstream up1;
  TrackUpstream up2;
  std::pmr::memory_resource* prev = std::pmr::set_default_resource(&up1);

  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 8;
  opts.largest_required_pool_block = 128;

  std::pmr::synchronized_pool_resource r0;
  std::pmr::synchronized_pool_resource r1(&up2);
  std::pmr::synchronized_pool_resource r2(opts);
  std::pmr::synchronized_pool_resource r3(opts, std::pmr::null_memory_resource());

  std::pmr::pool_options o0 = r0.options();
  std::pmr::pool_options o2 = r2.options();
  std::pmr::pool_options o3 = r3.options();

  int ok_ctors =
      (r0.upstream_resource() == &up1) &&
      (r1.upstream_resource() == &up2) &&
      (r2.upstream_resource() == &up1) &&
      (r3.upstream_resource() == std::pmr::null_memory_resource()) &&
      (up1.allocs == 0 && up2.allocs == 0);

  int ok_opts =
      (o0.max_blocks_per_chunk > 0 && o0.largest_required_pool_block > 0) &&
      (o2.max_blocks_per_chunk >= 8 && o2.largest_required_pool_block >= 128) &&
      (o3.max_blocks_per_chunk == o2.max_blocks_per_chunk) &&
      (o3.largest_required_pool_block == o2.largest_required_pool_block);

  int ok_eq = (r0 == r0) && (r0 != r1) && r0.is_equal(r0) && !r0.is_equal(r1);
  std::pmr::set_default_resource(prev);
  std::printf("%d %d %d\n", ok_ctors, ok_opts, ok_eq);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1 1 1\n");
    Ok(())
}

#[test]
fn size_classes_reuse_and_chunk_growth() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_UPSTREAM}
int main() {{
  TrackUpstream up;
  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 4;
  opts.largest_required_pool_block = 64;
  std::pmr::synchronized_pool_resource pool(opts, &up);

  void* a1 = pool.allocate(8, 8);
  void* a2 = pool.allocate(8, 8);
  int allocs_before = up.allocs;
  pool.deallocate(a1, 8, 8);
  void* a3 = pool.allocate(8, 8);
  int reused = (a3 == a1) && (up.allocs == allocs_before) && (a2 != a3);

  void* b[12];
  for (int i = 0; i < 12; ++i) {{
    b[i] = pool.allocate(32, 8);
  }}
  int grew = (up.allocs > allocs_before) && (b[11] != nullptr);
  for (int i = 0; i < 12; ++i) {{
    pool.deallocate(b[i], 32, 8);
  }}
  pool.deallocate(a2, 8, 8);
  pool.deallocate(a3, 8, 8);
  std::printf("%d %d\n", reused, grew);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1 1\n");
    Ok(())
}

#[test]
fn oversized_alignment_and_zero_byte() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_UPSTREAM}
int main() {{
  TrackUpstream up;
  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 8;
  opts.largest_required_pool_block = 64;
  std::pmr::synchronized_pool_resource pool(opts, &up);

  void* z = pool.allocate(0, 1);
  void* ov1 = pool.allocate(16, 64);
  void* ov2 = pool.allocate(256, 16);

  int aligned_ok =
      (z != nullptr) &&
      ((reinterpret_cast<std::size_t>(ov1) & 63) == 0) &&
      ((reinterpret_cast<std::size_t>(ov2) & 15) == 0);

  int d0 = up.deallocs;
  pool.deallocate(ov2, 256, 16);
  int d1 = up.deallocs;
  pool.deallocate(ov1, 16, 64);
  int d2 = up.deallocs;
  pool.deallocate(z, 0, 1);

  std::printf("%d %d %d\n", aligned_ok, d1 == d0 + 1, d2 == d1 + 1);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1 1 1\n");
    Ok(())
}

#[test]
fn release_reuse_and_destructor_accounting() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_UPSTREAM}
int main() {{
  TrackUpstream up;
  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 8;
  opts.largest_required_pool_block = 64;
  {{
    std::pmr::synchronized_pool_resource pool(opts, &up);
    (void)pool.allocate(16, 8);
    (void)pool.allocate(256, 32);
    pool.release();
    int r1 = (up.live_count == 0) && (up.live_bytes == 0) && (up.allocs == up.deallocs);
    pool.release();
    int r2 = (up.live_count == 0) && (up.allocs == up.deallocs);
    void* p = pool.allocate(24, 8);
    int reused_after = (p != nullptr) && (up.live_count >= 1);
    std::printf("%d %d %d\n", r1, r2, reused_after);
  }}
  std::printf("%d %d\n", up.live_count == 0 && up.live_bytes == 0, up.allocs == up.deallocs);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1 1 1\n1 1\n");
    Ok(())
}

#[test]
fn upstream_failure_and_overflow_bounds() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_UPSTREAM}
int main() {{
  TrackUpstream up;
  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 8;
  opts.largest_required_pool_block = 64;
  std::pmr::synchronized_pool_resource pool(opts, &up);

  void* ok1 = pool.allocate(16, 8);
  up.fail_next = true;
  int caught_up = 0;
  try {{
    (void)pool.allocate(512, 32);
  }} catch (const std::bad_alloc&) {{
    caught_up = 1;
  }}

  int caught_ovf = 0;
  try {{
    (void)pool.allocate(static_cast<std::size_t>(-1), 8);
  }} catch (const std::bad_alloc&) {{
    caught_ovf = 1;
  }}

  void* ok2 = pool.allocate(16, 8);
  std::printf("%d %d %d\n", caught_up, caught_ovf, ok1 != nullptr && ok2 != nullptr);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1 1 1\n");
    Ok(())
}

#[test]
fn independent_instances_polymorphic_and_monotonic_upstream() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <memory_resource>

int main() {
  alignas(64) unsigned char arena[4096];
  std::pmr::monotonic_buffer_resource mbr(arena, sizeof(arena), std::pmr::null_memory_resource());
  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 8;
  opts.largest_required_pool_block = 64;

  std::pmr::synchronized_pool_resource p1(opts, &mbr);
  std::pmr::synchronized_pool_resource p2(opts, std::pmr::new_delete_resource());
  std::pmr::polymorphic_allocator<int> a1(&p1);
  std::pmr::polymorphic_allocator<int> a2(&p2);

  int* x = a1.allocate(4);
  int* y = a2.allocate(4);
  for (int i = 0; i < 4; ++i) {
    a1.construct(x + i, i + 1);
    a2.construct(y + i, (i + 1) * 10);
  }
  int sum = 0;
  for (int i = 0; i < 4; ++i) {
    sum += x[i] + y[i];
    a1.destroy(x + i);
    a2.destroy(y + i);
  }
  a1.deallocate(x, 4);
  a2.deallocate(y, 4);

  std::printf("%d %d\n", sum, a1 != a2 && p1 != p2);
  return 0;
}
"#;
    assert_eq!(run(src)?, "110 1\n");
    Ok(())
}

#[test]
fn negative_deleted_copy_and_assignment() -> Result<(), String> {
    let copy_ctor = r#"
#include <memory_resource>
int main() {
  std::pmr::synchronized_pool_resource a;
  std::pmr::synchronized_pool_resource b(a);
  return 0;
}
"#;
    assert!(compile_err(copy_ctor).is_ok());

    let copy_assign = r#"
#include <memory_resource>
int main() {
  std::pmr::synchronized_pool_resource a;
  std::pmr::synchronized_pool_resource b;
  b = a;
  return 0;
}
"#;
    assert!(compile_err(copy_assign).is_ok());
    Ok(())
}
