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
    let wasm_path = std::env::temp_dir().join(format!("mr_wasm_{id}_{c}.wasm"));
    fs::write(&wasm_path, wasm).map_err(|e| format!("Failed to write wasm: {e}"))?;
    let host_js = root.join("web/host.js");
    let script = format!(
        r#"
const fs = require("fs");
const {{ createWasmHost }} = require({:?});
const bytes = fs.readFileSync({:?});
const host = createWasmHost({{ stdin: "", onExit: (code) => {{ process.exit(code); }} }});
WebAssembly.instantiate(bytes, host.imports).then(({{ instance }}) => {{
    try {{ if (instance.exports.main) instance.exports.main(); }}
    catch (e) {{ console.error("WASM_TRAP: " + e.message); process.exit(134); }}
    process.stdout.write(host.getStdout());
}}).catch((e) => {{ console.error(e); process.exit(134); }});
"#,
        host_js.to_string_lossy(),
        wasm_path.to_string_lossy()
    );
    let node = std::env::var("NODE").unwrap_or_else(|_| "node".to_string());
    let output = Command::new(node)
        .arg("-e")
        .arg(&script)
        .output()
        .map_err(|e| format!("Failed to run node: {e}"))?;
    let _ = fs::remove_file(&wasm_path);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    if !output.status.success() {
        return Err(format!(
            "Execution failed: {}\nstdout: {stdout}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(stdout)
}

#[test]
fn zero_byte_and_alignment() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
int main() {
  auto* r = std::pmr::new_delete_resource();
  void* p0 = r->allocate(0, 1);
  r->deallocate(p0, 0, 1);
  void* p1 = r->allocate(1, 32);
  void* p2 = r->allocate(1, 64);
  void* p3 = r->allocate(1, 128);
  std::printf("%d %d %d\n",
    (int)(((unsigned long)p1 % 32) == 0),
    (int)(((unsigned long)p2 % 64) == 0),
    (int)(((unsigned long)p3 % 128) == 0));
  r->deallocate(p1, 1, 32);
  r->deallocate(p2, 1, 64);
  r->deallocate(p3, 1, 128);
}
"#;
    assert_eq!(run(src)?, "1 1 1\n");
    Ok(())
}

#[test]
fn forwarding_and_ownership() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
struct Rec : std::pmr::memory_resource {
  void* last_p = nullptr; size_t last_bytes = 0; size_t last_align = 0; int deallocs = 0;
  void* do_allocate(size_t b, size_t a) override { last_bytes=b; last_align=a; last_p=::operator new(b, (std::align_val_t)a); return last_p; }
  void do_deallocate(void* p, size_t b, size_t a) override { ++deallocs; last_bytes=b; last_align=a; ::operator delete(p,b,(std::align_val_t)a); }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this==&o; }
};
int main() {
  Rec r;
  void* p = r.allocate(24, 16);
  std::printf("%d %d %d\n", (int)(p==r.last_p), (int)(r.last_bytes==24), (int)(r.last_align==16));
  r.deallocate(p, 24, 16);
  std::printf("%d %d %d\n", r.deallocs, (int)(r.last_bytes==24), (int)(r.last_align==16));
}
"#;
    assert_eq!(run(src)?, "1 1 1\n1 1 1\n");
    Ok(())
}

#[test]
fn repeated_alloc_dealloc() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
int main() {
  auto* r = std::pmr::new_delete_resource();
  int ok = 1;
  for (int i = 0; i < 200; ++i) {
    void* p = r->allocate(32, 8);
    if (!p) ok = 0;
    ((unsigned char*)p)[0] = 1;
    r->deallocate(p, 32, 8);
  }
  std::printf("%d\n", ok);
}
"#;
    assert_eq!(run(src)?, "1\n");
    Ok(())
}

#[test]
fn null_resource_throws_independent_of_new_handler() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
#include <new>
static int calls = 0;
static void handler() { ++calls; std::set_new_handler(0); }
int main() {
  std::set_new_handler(handler);
  auto* r = std::pmr::null_memory_resource();
  int caught = 0;
  try { (void)r->allocate(8, 8); } catch (const std::bad_alloc&) { caught = 1; }
  std::printf("%d %d\n", caught, calls);
}
"#;
    assert_eq!(run(src)?, "1 0\n");
    Ok(())
}

#[test]
fn usable_after_handled_failure() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
#include <new>
int main() {
  auto* r = std::pmr::null_memory_resource();
  int caught = 0;
  try { (void)r->allocate(1, 1); } catch (const std::bad_alloc&) { caught = 1; }
  auto* n = std::pmr::new_delete_resource();
  void* p = n->allocate(16, 16);
  ((int*)p)[0] = 42;
  int v = ((int*)p)[0];
  n->deallocate(p, 16, 16);
  std::printf("%d %d\n", caught, v);
}
"#;
    assert_eq!(run(src)?, "1 42\n");
    Ok(())
}

#[test]
fn singleton_first_access_no_replaceable_new() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <new>
#include <memory_resource>
static int new_calls = 0;
void* operator new(std::size_t n) { ++new_calls; void* p = std::malloc(n); if(!p) throw std::bad_alloc(); return p; }
void operator delete(void* p) noexcept { std::free(p); }
void operator delete(void* p, std::size_t) noexcept { std::free(p); }
int main() {
  int before = new_calls;
  auto* d = std::pmr::new_delete_resource();
  auto* n = std::pmr::null_memory_resource();
  std::printf("%d %d %d\n", before, new_calls - before, (int)(d!=0 && n!=0 && d!=n));
}
"#;
    assert_eq!(run(src)?, "0 0 1\n");
    Ok(())
}

#[test]
fn upstream_traits_noexcept_and_dispatch() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
#include <type_traits>

struct Probe : std::pmr::memory_resource {
  int* eq_calls;
  Probe(int* p) : eq_calls(p) {}
  void* do_allocate(std::size_t, std::size_t) override { return nullptr; }
  void do_deallocate(void*, std::size_t, std::size_t) override {}
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
    ++(*eq_calls);
    return this == &o;
  }
};

static_assert(std::is_nothrow_destructible_v<std::pmr::memory_resource>, "nothrow dtor");

int main() {
  int a_calls = 0, b_calls = 0;
  Probe a(&a_calls), b(&b_calls);
  std::pmr::memory_resource& ma = a;
  std::pmr::memory_resource& mb = b;

  int nx_alloc = noexcept(ma.allocate(1, 1));
  int nx_alloc1 = noexcept(ma.allocate(1));
  int nx_dealloc = noexcept(ma.deallocate(nullptr, 1, 1));
  int nx_dealloc1 = noexcept(ma.deallocate(nullptr, 1));
  int nx_iseq = noexcept(ma.is_equal(mb));
  int nx_eq = noexcept(ma == mb);
  int nx_ne = noexcept(ma != mb);
  int nx_nd = noexcept(std::pmr::new_delete_resource());
  int nx_nl = noexcept(std::pmr::null_memory_resource());
  int nx_gd = noexcept(std::pmr::get_default_resource());
  int nx_sd = noexcept(std::pmr::set_default_resource(nullptr));

  // Identity short-circuit must not invoke do_is_equal.
  bool self_eq = (ma == ma);
  bool self_ne = (ma != ma);
  int eq_after_self = a_calls;

  // Cross-object comparison must invoke do_is_equal on LHS only.
  bool cross_eq = (ma == mb);
  bool cross_ne = (ma != mb);

  std::printf("%d %d %d %d %d %d %d %d %d %d %d | %d %d %d | %d %d %d %d\n",
      nx_alloc, nx_alloc1, nx_dealloc, nx_dealloc1,
      nx_iseq, nx_eq, nx_ne, nx_nd, nx_nl, nx_gd, nx_sd,
      (int)self_eq, (int)self_ne, eq_after_self,
      (int)cross_eq, (int)cross_ne, a_calls, b_calls);
  return 0;
}
"#;
    assert_eq!(run(src)?, "0 0 0 0 1 1 1 1 1 1 1 | 1 0 0 | 0 1 2 0\n");
    Ok(())
}
