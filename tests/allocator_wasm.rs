//! WASM-specific allocation failure and new_handler retry regressions.
//! Uses a small bounded heap so failure is deterministic without host exhaustion.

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
        for path in candidates {
            if let Ok(content) = fs::read_to_string(&path) {
                return Some(ResolvedInclude {
                    name: path.to_string_lossy().into_owned(),
                    content,
                });
            }
        }
        None
    }
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn run(source: &str) -> Result<String, String> {
    run_with_heap(source, 256)
}

fn run_small_heap(source: &str) -> Result<String, String> {
    run_with_heap(source, 2)
}

fn run_with_heap(source: &str, heap_pages: usize) -> Result<String, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    let wasm = compile_with_provider(source, "<input>", heap_pages as u32, &includes)
        .map_err(|e| format!("Compilation error: {e}"))?;
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let wasm_path = std::env::temp_dir().join(format!("alloc_wasm_{id}_{c}.wasm"));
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

const FILL: &str = r#"
static void* held[65536];
static int n = 0, calls = 0;
static void fill_heap() {
    for (;;) {
        void* p = malloc(1024);
        if (!p || n >= 65536) break;
        held[n++] = p;
    }
}
"#;

#[test]
fn new_handler_retry_succeeds() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; if (n > 0) free(held[--n]); }}
int main() {{
    std::set_new_handler(handler);
    fill_heap();
    void* q = ::operator new(1024);
    std::printf("calls=%d ok=%d\n", calls, q != 0);
    ::operator delete(q);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "calls=1 ok=1\n");
    Ok(())
}

#[test]
fn new_handler_multiple_retries() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; if (calls % 2 == 0 && n > 0) free(held[--n]); }}
int main() {{
    std::set_new_handler(handler);
    fill_heap();
    void* q = ::operator new(1024);
    std::printf("calls=%d ok=%d\n", calls, q != 0);
    ::operator delete(q);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "calls=2 ok=1\n");
    Ok(())
}

#[test]
fn new_handler_removal_then_bad_alloc() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; std::set_new_handler(0); }}
int main() {{
    std::set_new_handler(handler);
    fill_heap();
    int caught = 0;
    try {{ void* q = ::operator new(1024); ::operator delete(q); }}
    catch (const std::bad_alloc&) {{ caught = 1; }}
    std::printf("caught=%d calls=%d\n", caught, calls);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "caught=1 calls=1\n");
    Ok(())
}

#[test]
fn new_handler_throw_propagates() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; throw std::bad_alloc(); }}
int main() {{
    std::set_new_handler(handler);
    fill_heap();
    int caught = 0;
    try {{ void* q = ::operator new(1024); ::operator delete(q); }}
    catch (const std::bad_alloc&) {{ caught = 1; }}
    std::printf("caught=%d calls=%d\n", caught, calls);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "caught=1 calls=1\n");
    Ok(())
}

#[test]
fn nothrow_allocation_failure_returns_null() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; std::set_new_handler(0); }}
int main() {{
    std::set_new_handler(handler);
    fill_heap();
    void* q = ::operator new(1024, std::nothrow);
    std::printf("q=%d calls=%d\n", q != 0, calls);
    ::operator delete(q, std::nothrow);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "q=0 calls=1\n");
    Ok(())
}

const FILL_ALIGNED: &str = r#"
static void* held[65536];
static int n = 0, calls = 0;
static void fill_heap() {
    for (;;) {
        void* p = malloc(320);
        if (!p || n >= 65536) break;
        held[n++] = p;
    }
}
struct alignas(64) Over { int v; Over() : v(7) {} ~Over() {} };
"#;

#[test]
fn aligned_array_handler_retry_succeeds() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL_ALIGNED}
static void* reserved;
static void handler() {{
    ++calls;
    std::set_new_handler(0);
    if (reserved) {{ ::operator delete(reserved, std::align_val_t(64)); reserved = 0; }}
}}
int main() {{
    reserved = ::operator new(256, std::align_val_t(64));
    std::set_new_handler(handler);
    fill_heap();
    Over* p = new Over[3];
    int ok = p != 0 && ((unsigned long)p % 64) == 0 && p[0].v == 7 && p[2].v == 7;
    std::printf("calls=%d ok=%d\n", calls, ok);
    delete[] p;
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "calls=1 ok=1\n");
    Ok(())
}

#[test]
fn aligned_nothrow_handler_retry_succeeds() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL_ALIGNED}
static void* reserved;
static void handler() {{
    ++calls;
    if (reserved) {{ ::operator delete(reserved, std::align_val_t(64)); reserved = 0; }}
}}
int main() {{
    reserved = ::operator new(1024, std::align_val_t(64));
    std::set_new_handler(handler);
    fill_heap();
    void* q = ::operator new(1024, std::align_val_t(64), std::nothrow);
    std::printf("q=%d calls=%d\n", q != 0 && ((unsigned long)q % 64) == 0, calls);
    ::operator delete(q, std::align_val_t(64), std::nothrow);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "q=1 calls=1\n");
    Ok(())
}

#[test]
fn aligned_nothrow_failure_returns_null() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; std::set_new_handler(0); }}
int main() {{
    std::set_new_handler(handler);
    fill_heap();
    void* q = ::operator new(1024, std::align_val_t(64), std::nothrow);
    std::printf("q=%d calls=%d\n", q != 0, calls);
    ::operator delete(q, std::align_val_t(64), std::nothrow);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "q=0 calls=1\n");
    Ok(())
}

#[test]
fn nothrow_array_failure_constructs_nothing() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <new>
static int ctors = 0, calls = 0;
struct alignas(64) Big { int v; Big() : v(7) { ++ctors; } ~Big() {} };
void* operator new[](size_t, std::align_val_t, const std::nothrow_t&) noexcept {
    ++calls; return nullptr;
}
void operator delete[](void*, std::align_val_t, const std::nothrow_t&) noexcept {}
int main() {
    Big* p = new (std::nothrow) Big[3];
    std::printf("null=%d ctors=%d calls=%d\n", p == 0, ctors, calls);
}"#;
    assert_eq!(run_small_heap(src)?, "null=1 ctors=0 calls=1\n");
    Ok(())
}

#[test]
fn nothrow_array_handler_retry_succeeds() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL_ALIGNED}
static void* reserved;
static void handler() {{
    ++calls;
    if (reserved) {{ ::operator delete(reserved, std::align_val_t(64)); reserved = 0; }}
}}
struct alignas(64) Big {{ int v; Big() : v(7) {{}} ~Big() {{}} }};
int main() {{
    reserved = ::operator new(256, std::align_val_t(64));
    std::set_new_handler(handler);
    fill_heap();
    Big* p = new (std::nothrow) Big[3];
    int ok = p != 0 && p[0].v == 7 && p[2].v == 7;
    std::printf("ok=%d calls=%d\n", ok, calls);
    delete[] p;
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "ok=1 calls=1\n");
    Ok(())
}

#[test]
fn nothrow_allocation_handler_retry_succeeds() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; if (n > 0) free(held[--n]); }}
int main() {{
    std::set_new_handler(handler);
    fill_heap();
    void* q = ::operator new(1024, std::nothrow);
    std::printf("q=%d calls=%d\n", q != 0, calls);
    ::operator delete(q, std::nothrow);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "q=1 calls=1\n");
    Ok(())
}

#[test]
fn nothrow_primitive_array_default_failure_returns_null() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; std::set_new_handler(0); }}
int main() {{
    int canary = 0x5a5a5a5a;
    std::set_new_handler(handler);
    fill_heap();
    int* a = new(std::nothrow) int[1024];
    double* b = new(std::nothrow) double[1024];
    char* c = new(std::nothrow) char[1024];
    int* d = new(std::nothrow) int[1024];
    std::printf("a=%d b=%d c=%d d=%d can=%d calls=%d\n",
        a == 0, b == 0, c == 0, d == 0, canary == 0x5a5a5a5a, calls);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "a=1 b=1 c=1 d=1 can=1 calls=1\n");
    Ok(())
}

#[test]
fn nothrow_list_init_primitive_array_default_failure_returns_null() -> Result<(), String> {
    let src = format!(
        r#"#include <cstdio>
#include <cstdlib>
#include <new>
{FILL}
static void handler() {{ ++calls; std::set_new_handler(0); }}
int main() {{
    int canary = 0x5a5a5a5a;
    std::set_new_handler(handler);
    fill_heap();
    int* e = new(std::nothrow) int[1024]{{1,2,3,4}};
    std::printf("e=%d can=%d calls=%d\n", e == 0, canary == 0x5a5a5a5a, calls);
}}"#
    );
    assert_eq!(run_small_heap(&src)?, "e=1 can=1 calls=1\n");
    Ok(())
}

#[test]
fn memory_resource_new_delete_bounded_heap_retry() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <cstdlib>
#include <memory_resource>
#include <new>
static void* held[65536];
static int n = 0, calls = 0;
static void* reserved;
static void fill_heap() {{
    for (;;) {{
        void* p = malloc(1024);
        if (!p || n >= 65536) break;
        held[n++] = p;
    }}
}}
static void handler() {{ ++calls; if (reserved) {{ free(reserved); reserved = nullptr; }} }}
int main() {{
    reserved = malloc(2048);
    auto* r = std::pmr::new_delete_resource();
    std::set_new_handler(handler);
    fill_heap();
    void* p = r->allocate(1024, 16);
    std::printf("p=%d calls=%d\n", p != 0, calls);
    r->deallocate(p, 1024, 16);
}}"#;
    assert_eq!(run_small_heap(src)?, "p=1 calls=1\n");
    Ok(())
}

#[test]
fn memory_resource_null_throws_bad_alloc() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
#include <new>
int main() {
    auto* r = std::pmr::null_memory_resource();
    int caught = 0;
    try { (void)r->allocate(1, 1); } catch (const std::bad_alloc&) { caught = 1; }
    std::printf("caught=%d\n", caught);
    return 0;
}
"#;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    let wasm = compile_with_provider(src, "<input>", 2, &includes)
        .map_err(|e| format!("Compilation error: {e}"))?;
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let wasm_path = std::env::temp_dir().join(format!("mr_null_{id}_{c}.wasm"));
    fs::write(&wasm_path, wasm).map_err(|e| e.to_string())?;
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
        .map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&wasm_path);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    assert_eq!(stdout, "caught=1\n");
    Ok(())
}

#[test]
fn memory_resource_singletons_and_equality() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
int main() {
    auto* nd = std::pmr::new_delete_resource();
    auto* nu = std::pmr::null_memory_resource();
    std::printf("%d %d %d %d\n",
        nd == std::pmr::new_delete_resource(),
        nu == std::pmr::null_memory_resource(),
        nd->is_equal(*nd),
        nd->is_equal(*nu));
}
"#;
    assert_eq!(run(src)?, "1 1 1 0\n");
    Ok(())
}

#[test]
fn memory_resource_default_resource_install_reset() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
int main() {
    auto* orig = std::pmr::get_default_resource();
    auto* nd = std::pmr::new_delete_resource();
    auto* nu = std::pmr::null_memory_resource();
    auto* old = std::pmr::set_default_resource(nu);
    auto* cur = std::pmr::get_default_resource();
    auto* old2 = std::pmr::set_default_resource(nullptr);
    auto* cur2 = std::pmr::get_default_resource();
    std::pmr::set_default_resource(orig);
    std::printf("%d %d %d %d %d\n",
        old == orig, cur == nu, old2 == nu, cur2 == nd, cur2 == orig);
}
"#;
    assert_eq!(run(src)?, "1 1 1 1 1\n");
    Ok(())
}

#[test]
fn memory_resource_max_align_is_sufficient() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <cstddef>
#include <memory_resource>
#include <new>
int main() {
    std::printf("%d %d %d %d %d\n",
        alignof(std::max_align_t) >= alignof(long long),
        alignof(std::max_align_t) >= alignof(double),
        alignof(std::max_align_t) >= alignof(long),
        alignof(std::max_align_t) >= alignof(void*),
        std::pmr::new_delete_resource() != nullptr);
}
"#;
    assert_eq!(run(src)?, "1 1 1 1 1\n");
    Ok(())
}
