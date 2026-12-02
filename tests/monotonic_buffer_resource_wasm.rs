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
    let wasm_path = std::env::temp_dir().join(format!("mbr_wasm_{id}_{c}.wasm"));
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

#[test]
fn constructors_and_upstream_identity() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>

struct MarkerRes : std::pmr::memory_resource {
    int allocs = 0;
    void* do_allocate(std::size_t b, std::size_t a) override {
        ++allocs;
        return std::pmr::new_delete_resource()->allocate(b, a);
    }
    void do_deallocate(void* p, std::size_t b, std::size_t a) override {
        std::pmr::new_delete_resource()->deallocate(p, b, a);
    }
    bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
        return this == &o;
    }
};

int main() {
    MarkerRes m1;
    MarkerRes m2;
    auto* prev = std::pmr::set_default_resource(&m1);

    unsigned char buf[64];
    std::pmr::monotonic_buffer_resource r0;
    std::pmr::monotonic_buffer_resource r1(128);
    std::pmr::monotonic_buffer_resource r2(buf, sizeof(buf));
    std::pmr::monotonic_buffer_resource r3(&m2);
    std::pmr::monotonic_buffer_resource r4(256, &m2);
    std::pmr::monotonic_buffer_resource r5(buf, 0, &m2);

    std::pmr::set_default_resource(prev);

    void* z = r5.allocate(0, 1);
    void* u = r5.allocate(8, 8);
    std::printf("%d %d %d %d %d %d %d %d %d\n",
                r0.upstream_resource() == &m1,
                r1.upstream_resource() == &m1,
                r2.upstream_resource() == &m1,
                r3.upstream_resource() == &m2,
                r4.upstream_resource() == &m2,
                r5.upstream_resource() == &m2,
                z != nullptr,
                u != nullptr,
                m2.allocs >= 1);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1 1 1 1 1 1 1\n");
    Ok(())
}

#[test]
fn supplied_buffer_exhaustion_alignment_and_zero_byte() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>

struct CountingRes : std::pmr::memory_resource {
    int allocs = 0;
    void* do_allocate(std::size_t b, std::size_t a) override {
        ++allocs;
        return std::pmr::new_delete_resource()->allocate(b, a);
    }
    void do_deallocate(void* p, std::size_t b, std::size_t a) override {
        std::pmr::new_delete_resource()->deallocate(p, b, a);
    }
    bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
        return this == &o;
    }
};

static bool aligned(void* p, std::size_t a) {
    return (reinterpret_cast<std::size_t>(p) & (a - 1)) == 0;
}

int main() {
    CountingRes up;
    alignas(64) unsigned char raw[200];
    // Start at an underaligned interior pointer.
    void* start = raw + 3;
    std::pmr::monotonic_buffer_resource r(start, 160, &up);

    void* z = r.allocate(0, 1);
    void* p1 = r.allocate(12, 4);
    void* p2 = r.allocate(24, 32);
    void* p3 = r.allocate(16, 64);
    int within = (z >= start && z <= raw + 163) &&
                 (p1 >= start && p1 < raw + 163) &&
                 (p2 >= start && p2 < raw + 163) &&
                 (p3 >= start && p3 < raw + 163) &&
                 aligned(p1, 4) && aligned(p2, 32) && aligned(p3, 64) &&
                 up.allocs == 0;

    // Exhaust supplied buffer and request extended alignment 128.
    void* p4 = r.allocate(128, 128);
    int fell_back = (p4 != nullptr) && aligned(p4, 128) && (up.allocs == 1);
    std::printf("%d %d\n", within, fell_back);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1\n");
    Ok(())
}

#[test]
fn chunk_growth_deallocate_noop_and_release_reuse() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>

struct LedgerRes : std::pmr::memory_resource {
    struct Entry { void* p; std::size_t b; std::size_t a; bool live; };
    Entry entries[16];
    int count = 0;
    int live = 0;
    int allocs = 0;
    int deallocs = 0;
    void* forbid_lo = nullptr;
    void* forbid_hi = nullptr;
    bool bad_dealloc = false;

    void* do_allocate(std::size_t b, std::size_t a) override {
        ++allocs;
        void* p = std::pmr::new_delete_resource()->allocate(b, a);
        if (count < 16) entries[count++] = {p, b, a, true};
        ++live;
        return p;
    }
    void do_deallocate(void* p, std::size_t b, std::size_t a) override {
        ++deallocs;
        if (forbid_lo && p >= forbid_lo && p < forbid_hi) bad_dealloc = true;
        for (int i = 0; i < count; ++i) {
            if (entries[i].live && entries[i].p == p && entries[i].b == b && entries[i].a == a) {
                entries[i].live = false;
                --live;
                break;
            }
        }
        std::pmr::new_delete_resource()->deallocate(p, b, a);
    }
    bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
        return this == &o;
    }
};

int main() {
    LedgerRes up;
    alignas(64) unsigned char buf[64];
    up.forbid_lo = buf;
    up.forbid_hi = buf + sizeof(buf);
    int ok_mid = 0;
    {
        std::pmr::monotonic_buffer_resource mbr(buf, sizeof(buf), &up);
        void* a = mbr.allocate(32, 16);
        mbr.deallocate(a, 32, 16);
        int noop_dealloc = (up.deallocs == 0);

        // Multiple upstream chunks.
        void* c1 = mbr.allocate(128, 16);
        void* c2 = mbr.allocate(512, 32);
        void* c3 = mbr.allocate(1024, 64);
        int multi = (c1 && c2 && c3) && (up.allocs >= 3) && (up.live >= 3);

        mbr.release();
        int rel1 = (up.live == 0) && (up.deallocs == up.allocs);
        mbr.release();
        int rel2 = (up.live == 0) && (up.deallocs == up.allocs);

        int prev_allocs = up.allocs;
        void* reused = mbr.allocate(32, 16);
        int reuse_ok = (reused >= buf && reused < buf + sizeof(buf)) && (up.allocs == prev_allocs);

        void* c4 = mbr.allocate(256, 32);
        ok_mid = noop_dealloc && multi && rel1 && rel2 && reuse_ok && (c4 != nullptr) && (up.live >= 1);
    }
    std::printf("%d %d %d %d\n",
                ok_mid,
                up.live == 0,
                up.deallocs == up.allocs,
                !up.bad_dealloc);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1 1\n");
    Ok(())
}

#[test]
fn upstream_failure_recovery_and_overflow_bounds() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>
#include <new>

int main() {
    alignas(16) unsigned char buf[32];
    std::pmr::monotonic_buffer_resource mbr(buf, sizeof(buf), std::pmr::null_memory_resource());
    void* p1 = mbr.allocate(16, 16);
    int got_bad_alloc = 0;
    try {
        (void)mbr.allocate(64, 16);
    } catch (const std::bad_alloc&) {
        got_bad_alloc = 1;
    }
    // Existing supplied buffer remains usable for remaining 16 bytes.
    void* p2 = mbr.allocate(16, 16);

    int ov1 = 0;
    try {
        (void)mbr.allocate(static_cast<std::size_t>(-1), 8);
    } catch (const std::bad_alloc&) {
        ov1 = 1;
    }
    int ov2 = 0;
    try {
        (void)mbr.allocate(static_cast<std::size_t>(-1) - 16, 16);
    } catch (const std::bad_alloc&) {
        ov2 = 1;
    }

    std::pmr::monotonic_buffer_resource huge_init(
        static_cast<std::size_t>(-1), std::pmr::new_delete_resource());
    int ov3 = 0;
    try {
        (void)huge_init.allocate(16, 16);
    } catch (const std::bad_alloc&) {
        ov3 = 1;
    }

    std::printf("%d %d %d %d %d %d\n",
                p1 != nullptr, got_bad_alloc, p2 != nullptr, ov1, ov2, ov3);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1 1 1 1\n");
    Ok(())
}

#[test]
fn equality_polymorphic_allocator_and_align() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory>
#include <memory_resource>

int main() {
    alignas(32) unsigned char buf1[128];
    alignas(32) unsigned char buf2[128];
    std::pmr::monotonic_buffer_resource a(buf1, sizeof(buf1));
    std::pmr::monotonic_buffer_resource b(buf2, sizeof(buf2));

    int eq_ok = (a == a) && (a != b) && a.is_equal(a) && !a.is_equal(b);

    std::pmr::polymorphic_allocator<int> pa(&a);
    std::pmr::polymorphic_allocator<int> pb(&b);
    int* x = pa.allocate(2);
    pa.construct(x, 123);
    pa.construct(x + 1, 456);
    int poly_ok = (pa != pb) && (x[0] == 123) && (x[1] == 456);
    pa.destroy(x + 1);
    pa.destroy(x);
    pa.deallocate(x, 2);

    alignas(16) unsigned char space_buf[48];
    void* ptr = space_buf + 3;
    std::size_t space = sizeof(space_buf) - 3;
    void* aligned = std::align(16, 16, ptr, space);
    int align_ok = (aligned == space_buf + 16) && (ptr == aligned) && (space == 32);

    std::printf("%d %d %d\n", eq_ok, poly_ok, align_ok);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1\n");
    Ok(())
}

#[test]
fn negative_deleted_copy_and_assignment() -> Result<(), String> {
    let copy_ctor = r#"
#include <memory_resource>
int main() {
    std::pmr::monotonic_buffer_resource a;
    std::pmr::monotonic_buffer_resource b(a);
    return 0;
}
"#;
    let err_ctor = compile_err(copy_ctor)?;
    assert!(
        err_ctor.contains("deleted") || err_ctor.contains("copy"),
        "unexpected copy-ctor error: {err_ctor}"
    );

    let copy_assign = r#"
#include <memory_resource>
int main() {
    std::pmr::monotonic_buffer_resource a;
    std::pmr::monotonic_buffer_resource b;
    b = a;
    return 0;
}
"#;
    let err_assign = compile_err(copy_assign)?;
    assert!(
        err_assign.contains("deleted") || err_assign.contains("operator="),
        "unexpected copy-assign error: {err_assign}"
    );
    Ok(())
}

#[test]
fn std_align_edge_cases() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory>

int main() {
    alignas(16) unsigned char buf[32];

    // Already aligned: returns ptr, space unchanged.
    void* p0 = buf;
    std::size_t s0 = 16;
    void* r0 = std::align(16, 16, p0, s0);
    int already_aligned = (r0 == buf) && (p0 == buf) && (s0 == 16);

    // Insufficient storage (sz > space): returns nullptr, args unchanged.
    void* p1 = buf + 1;
    std::size_t s1 = 15;
    void* r1 = std::align(16, 16, p1, s1);
    int too_small = (r1 == nullptr) && (p1 == buf + 1) && (s1 == 15);

    // Insufficient storage after padding (d = 15 > 30 - 16 = 14): returns nullptr, args unchanged.
    void* p2 = buf + 1;
    std::size_t s2 = 30;
    void* r2 = std::align(16, 16, p2, s2);
    int pad_too_small = (r2 == nullptr) && (p2 == buf + 1) && (s2 == 30);

    // Exact fit after padding (d = 15 == 31 - 16): consumes padding.
    void* p3 = buf + 1;
    std::size_t s3 = 31;
    void* r3 = std::align(16, 16, p3, s3);
    int exact_fit = (r3 == buf + 16) && (p3 == buf + 16) && (s3 == 16);

    std::printf("%d %d %d %d\n", already_aligned, too_small, pad_too_small, exact_fit);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1 1\n");
    Ok(())
}
