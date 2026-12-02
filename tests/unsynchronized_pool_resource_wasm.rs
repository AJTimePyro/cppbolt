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
    let wasm_path = std::env::temp_dir().join(format!("upr_wasm_{id}_{c}.wasm"));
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
fn constructors_options_and_upstream_identity() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>

int main() {
    std::pmr::memory_resource* nul = std::pmr::null_memory_resource();
    std::pmr::memory_resource* prev = std::pmr::set_default_resource(nul);

    std::pmr::pool_options small_opts;
    small_opts.max_blocks_per_chunk = 3;
    small_opts.largest_required_pool_block = 5;

    std::pmr::pool_options non_pow2;
    non_pow2.max_blocks_per_chunk = 24;
    non_pow2.largest_required_pool_block = 20;

    std::pmr::unsynchronized_pool_resource p_def;
    std::pmr::unsynchronized_pool_resource p_up(std::pmr::new_delete_resource());
    std::pmr::unsynchronized_pool_resource p_small(small_opts);
    std::pmr::unsynchronized_pool_resource p_custom(non_pow2, std::pmr::new_delete_resource());

    std::pmr::set_default_resource(prev);

    auto o_def = p_def.options();
    auto o_small = p_small.options();
    auto o_custom = p_custom.options();

    // Upstream llvmorg-23.1.5 normalization:
    // min_blocks_per_chunk=16, smallest_block_size=8, default largest=(1<<20), max_blocks=(1<<20).
    std::printf("%d %d %d %d %d %d %d %d %d %d\n",
                p_def.upstream_resource() == nul,
                p_up.upstream_resource() == std::pmr::new_delete_resource(),
                p_small.upstream_resource() == nul,
                p_custom.upstream_resource() == std::pmr::new_delete_resource(),
                o_def.max_blocks_per_chunk == (std::size_t(1) << 20),
                o_def.largest_required_pool_block == (std::size_t(1) << 20),
                o_small.max_blocks_per_chunk == 16,
                o_small.largest_required_pool_block == 8,
                o_custom.max_blocks_per_chunk == 24,
                o_custom.largest_required_pool_block == 32);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1 1 1 1 1 1 1 1\n");
    Ok(())
}

#[test]
fn size_classes_reuse_and_chunk_growth() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>

struct Ledger : std::pmr::memory_resource {
    int allocs = 0;
    int deallocs = 0;
    std::size_t last_bytes = 0;
    void* do_allocate(std::size_t b, std::size_t a) override {
        ++allocs;
        last_bytes = b;
        return std::pmr::new_delete_resource()->allocate(b, a);
    }
    void do_deallocate(void* p, std::size_t b, std::size_t a) override {
        ++deallocs;
        std::pmr::new_delete_resource()->deallocate(p, b, a);
    }
    bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
        return this == &o;
    }
};

int main() {
    Ledger up;
    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;

    std::pmr::unsynchronized_pool_resource pool(opts, &up);
    void* a1 = pool.allocate(8, 8);
    void* a2 = pool.allocate(8, 8);
    int allocs_pool0 = up.allocs; // 1 for __fixed_pools_ + 1 for chunk 0
    pool.deallocate(a1, 8, 8);
    pool.deallocate(a2, 8, 8);
    void* r2 = pool.allocate(8, 8);
    void* r1 = pool.allocate(8, 8);
    int lifo_reuse = (r2 == a2) && (r1 == a1) && (up.allocs == allocs_pool0);

    // Distinct size class (64 bytes) allocates its own chunk.
    void* b1 = pool.allocate(64, 8);
    int distinct_class = (b1 != nullptr) && (up.allocs == allocs_pool0 + 1);

    // Exhaust 64-byte chunk (16 blocks) to force chunk growth.
    for (int i = 0; i < 20; ++i) {
        (void)pool.allocate(64, 8);
    }
    int grew = up.allocs > allocs_pool0 + 1;

    std::printf("%d %d %d\n", lifo_reuse, distinct_class, grew);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1\n");
    Ok(())
}

#[test]
fn oversized_alignment_and_zero_byte() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>

struct TrackRes : std::pmr::memory_resource {
    int allocs = 0;
    int deallocs = 0;
    void* do_allocate(std::size_t b, std::size_t a) override {
        ++allocs;
        return std::pmr::new_delete_resource()->allocate(b, a);
    }
    void do_deallocate(void* p, std::size_t b, std::size_t a) override {
        ++deallocs;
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
    TrackRes up;
    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;
    std::pmr::unsynchronized_pool_resource pool(opts, &up);

    // Zero-byte allocation uses smallest pool.
    void* z = pool.allocate(0, 1);
    int z_ok = (z != nullptr) && aligned(z, 8);
    pool.deallocate(z, 0, 1);

    // Oversized bytes (> 64) goes to ad-hoc pool and immediately returns to upstream on deallocate.
    int d0 = up.deallocs;
    void* big = pool.allocate(128, 8);
    pool.deallocate(big, 128, 8);
    int big_ok = (big != nullptr) && (up.deallocs == d0 + 1);

    // Over-aligned request (> max_align_t) also goes to ad-hoc pool.
    int d1 = up.deallocs;
    void* oa = pool.allocate(16, 64);
    int oa_aligned = (oa != nullptr) && aligned(oa, 64);
    pool.deallocate(oa, 16, 64);
    int oa_ok = oa_aligned && (up.deallocs == d1 + 1);

    std::printf("%d %d %d\n", z_ok, big_ok, oa_ok);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1\n");
    Ok(())
}

#[test]
fn release_reuse_and_destructor_accounting() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>

struct ExactLedger : std::pmr::memory_resource {
    struct Entry { void* p; std::size_t b; std::size_t a; bool live; };
    Entry entries[64];
    int count = 0;
    int live = 0;
    int allocs = 0;
    int deallocs = 0;

    void* do_allocate(std::size_t b, std::size_t a) override {
        ++allocs;
        void* p = std::pmr::new_delete_resource()->allocate(b, a);
        if (count < 64) entries[count++] = {p, b, a, true};
        ++live;
        return p;
    }
    void do_deallocate(void* p, std::size_t b, std::size_t a) override {
        ++deallocs;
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
    ExactLedger up;
    int mid_ok = 0;
    {
        std::pmr::pool_options opts;
        opts.max_blocks_per_chunk = 16;
        opts.largest_required_pool_block = 64;
        std::pmr::unsynchronized_pool_resource pool(opts, &up);

        (void)pool.allocate(16, 8);
        (void)pool.allocate(32, 8);
        (void)pool.allocate(256, 32);

        pool.release();
        int r1 = (up.live == 0) && (up.deallocs == up.allocs);
        pool.release();
        int r2 = (up.live == 0) && (up.deallocs == up.allocs);

        void* x = pool.allocate(16, 8);
        void* y = pool.allocate(512, 64);
        mid_ok = r1 && r2 && (x != nullptr) && (y != nullptr) && (up.live >= 2);
    }
    std::printf("%d %d %d\n", mid_ok, up.live == 0, up.deallocs == up.allocs);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1\n");
    Ok(())
}

#[test]
fn upstream_failure_and_overflow_bounds() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>
#include <new>

struct FailOnce : std::pmr::memory_resource {
    bool fail = false;
    void* do_allocate(std::size_t b, std::size_t a) override {
        if (fail) {
            fail = false;
            throw std::bad_alloc();
        }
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
    std::pmr::unsynchronized_pool_resource nul_pool(std::pmr::null_memory_resource());
    int nul_threw = 0;
    try {
        (void)nul_pool.allocate(16, 8);
    } catch (const std::bad_alloc&) {
        nul_threw = 1;
    }

    FailOnce up;
    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;
    std::pmr::unsynchronized_pool_resource pool(opts, &up);
    void* p = pool.allocate(16, 8);

    up.fail = true;
    int adhoc_threw = 0;
    try {
        (void)pool.allocate(256, 32);
    } catch (const std::bad_alloc&) {
        adhoc_threw = 1;
    }

    int ov1 = 0;
    try {
        (void)pool.allocate(static_cast<std::size_t>(-1), 8);
    } catch (const std::bad_alloc&) {
        ov1 = 1;
    }
    int ov2 = 0;
    try {
        (void)pool.allocate(static_cast<std::size_t>(-1) - 16, 16);
    } catch (const std::bad_alloc&) {
        ov2 = 1;
    }

    pool.deallocate(p, 16, 8);
    void* p2 = pool.allocate(16, 8);
    std::printf("%d %d %d %d %d %d\n", nul_threw, p != nullptr, adhoc_threw, ov1, ov2, p2 == p);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1 1 1 1 1\n");
    Ok(())
}

#[test]
fn independent_instances_polymorphic_and_monotonic_upstream() -> Result<(), String> {
    let src = r#"
#include <cstdio>
#include <cstddef>
#include <memory_resource>

int main() {
    alignas(64) unsigned char arena[4096];
    std::pmr::monotonic_buffer_resource mbr(arena, sizeof(arena), std::pmr::null_memory_resource());

    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;

    std::pmr::unsynchronized_pool_resource p1(opts, &mbr);
    std::pmr::unsynchronized_pool_resource p2(opts, &mbr);
    int eq_ok = (p1 == p1) && (p1 != p2) && p1.is_equal(p1) && !p1.is_equal(p2);

    std::pmr::polymorphic_allocator<int> pa(&p1);
    std::pmr::polymorphic_allocator<int> pb(&p2);
    int* x = pa.allocate(1);
    int* y = pb.allocate(1);
    pa.construct(x, 31);
    pb.construct(y, 11);
    int poly_ok = (pa != pb) && (*x + *y == 42);
    pa.destroy(x);
    pb.destroy(y);
    pa.deallocate(x, 1);
    pb.deallocate(y, 1);

    std::printf("%d %d\n", eq_ok, poly_ok);
    return 0;
}
"#;
    assert_eq!(run(src)?, "1 1\n");
    Ok(())
}

#[test]
fn negative_deleted_copy_and_assignment() -> Result<(), String> {
    let copy_ctor = r#"
#include <memory_resource>
int main() {
    std::pmr::unsynchronized_pool_resource a;
    std::pmr::unsynchronized_pool_resource b(a);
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
    std::pmr::unsynchronized_pool_resource a;
    std::pmr::unsynchronized_pool_resource b;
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
