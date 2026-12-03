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
                    name: cand.to_string_lossy().as_ref().to_string(),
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
    let wasm_path = std::env::temp_dir().join(format!("pmr_adv_{id}_{c}.wasm"));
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

const LIMITED_RESOURCE_HEADER: &str = r#"
#include <memory_resource>
#include <vector>
#include <utility>
#include <new>
#include <cstdio>
#include <cstddef>

struct LimitedResource : std::pmr::memory_resource {
  int allocs = 0;
  int deallocs = 0;
  int live_blocks = 0;
  std::size_t live_bytes = 0;
  std::size_t max_live_bytes;

  explicit LimitedResource(std::size_t cap = static_cast<std::size_t>(-1))
      : max_live_bytes(cap) {}

  void* do_allocate(std::size_t bytes, std::size_t align) override {
    if (bytes > max_live_bytes || live_bytes > max_live_bytes - bytes) {
      throw std::bad_alloc();
    }
    void* p = ::operator new(bytes, static_cast<std::align_val_t>(align));
    ++allocs;
    ++live_blocks;
    live_bytes += bytes;
    return p;
  }

  void do_deallocate(void* p, std::size_t bytes, std::size_t align) override {
    ++deallocs;
    --live_blocks;
    live_bytes -= bytes;
    ::operator delete(p, bytes, static_cast<std::align_val_t>(align));
  }

  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
    return this == &o;
  }
};
"#;

#[test]
fn nested_unequal_resources_and_allocator_aware_copy_move() -> Result<(), String> {
    let src = format!(
        r#"{LIMITED_RESOURCE_HEADER}
int main() {{
  LimitedResource rA, rB, rDef;
  std::pmr::memory_resource* prev = std::pmr::set_default_resource(&rDef);
  {{
    std::pmr::vector<std::pmr::vector<int>> outer(&rA);
    std::pmr::vector<int> src_inner({{10, 20, 30}}, &rB);
    outer.push_back(src_inner);
    outer.emplace_back(4, 99);

    if (outer[0].get_allocator().resource() != &rA) return 1;
    if (outer[1].get_allocator().resource() != &rA) return 2;
    if (src_inner.get_allocator().resource() != &rB) return 3;

    // Copy construction without explicit allocator uses default resource (rDef).
    std::pmr::vector<std::pmr::vector<int>> copy_def(outer);
    if (copy_def.get_allocator().resource() != &rDef) return 4;
    if (copy_def[0].get_allocator().resource() != &rDef) return 5;

    // Move construction with unequal explicit allocator relocates elements onto rB.
    std::pmr::vector<std::pmr::vector<int>> moved_unequal(std::move(copy_def), &rB);
    if (moved_unequal.get_allocator().resource() != &rB) return 6;
    if (moved_unequal[1].get_allocator().resource() != &rB) return 7;
    if (moved_unequal[1].size() != 4 || moved_unequal[1][3] != 99) return 8;
  }}
  std::pmr::set_default_resource(prev);
  if (rA.live_blocks != 0 || rA.live_bytes != 0) return 9;
  if (rB.live_blocks != 0 || rB.live_bytes != 0) return 10;
  if (rDef.live_blocks != 0 || rDef.live_bytes != 0) return 11;
  std::printf("ok\n");
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "ok\n");
    Ok(())
}

#[test]
fn partial_nested_construction_exception_cleanup() -> Result<(), String> {
    let src = format!(
        r#"{LIMITED_RESOURCE_HEADER}
struct ThrowBoom {{}};
struct BombOnCopy {{
  static int countdown;
  int val;
  explicit BombOnCopy(int v) : val(v) {{}}
  BombOnCopy(const BombOnCopy& o) : val(o.val) {{
    if (--countdown == 0) throw ThrowBoom();
  }}
  BombOnCopy(BombOnCopy&& o) noexcept : val(o.val) {{}}
}};
int BombOnCopy::countdown = 0;

int main() {{
  LimitedResource rA, rB;
  {{
    std::pmr::vector<std::pair<std::pmr::vector<int>, BombOnCopy>> vec(&rA);
    vec.emplace_back(std::piecewise_construct,
                     std::forward_as_tuple(3, 7),
                     std::forward_as_tuple(1));
    vec.emplace_back(std::piecewise_construct,
                     std::forward_as_tuple(3, 8),
                     std::forward_as_tuple(2));

    // Build a source vector on rB with 3 elements; copy-constructing vec_copy
    // on rA will construct 2 pairs (and 3rd pair's first vector<int>) then throw on 3rd BombOnCopy.
    std::pmr::vector<std::pair<std::pmr::vector<int>, BombOnCopy>> src(&rB);
    src.emplace_back(std::piecewise_construct, std::forward_as_tuple(5, 1), std::forward_as_tuple(10));
    src.emplace_back(std::piecewise_construct, std::forward_as_tuple(5, 2), std::forward_as_tuple(20));
    src.emplace_back(std::piecewise_construct, std::forward_as_tuple(5, 3), std::forward_as_tuple(30));

    int before_rA_bytes = static_cast<int>(rA.live_bytes);
    BombOnCopy::countdown = 3;
    bool caught = false;
    try {{
      std::pmr::vector<std::pair<std::pmr::vector<int>, BombOnCopy>> doomed(src, &rA);
    }} catch (const ThrowBoom&) {{
      caught = true;
    }}
    if (!caught) return 1;
    if (static_cast<int>(rA.live_bytes) != before_rA_bytes) return 2;
    if (vec.size() != 2 || vec[0].first[0] != 7 || vec[1].second.val != 2) return 3;
  }}
  if (rA.live_blocks != 0 || rA.live_bytes != 0) return 4;
  if (rB.live_blocks != 0 || rB.live_bytes != 0) return 5;
  std::printf("ok\n");
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "ok\n");
    Ok(())
}

#[test]
fn exhaustion_recovery_across_resources_and_vector_bool() -> Result<(), String> {
    let src = format!(
        r#"{LIMITED_RESOURCE_HEADER}
int main() {{
  // 1. Monotonic buffer exhaustion + recovery
  {{
    LimitedResource up(200);
    std::pmr::monotonic_buffer_resource mbr(64, &up);
    void* p1 = mbr.allocate(32, 8);
    if (!p1) return 1;
    bool threw = false;
    try {{
      mbr.allocate(256, 8);
    }} catch (const std::bad_alloc&) {{
      threw = true;
    }}
    if (!threw) return 2;
    mbr.release();
    up.max_live_bytes = 1024;
    void* p2 = mbr.allocate(256, 8);
    if (!p2) return 3;
  }}

  // 2. Unsynchronized & synchronized pool exhaustion + recovery
  {{
    LimitedResource up(256);
    std::pmr::pool_options opts;
    opts.max_blocks_per_chunk = 16;
    opts.largest_required_pool_block = 64;
    std::pmr::synchronized_pool_resource spr(opts, &up);
    bool threw = false;
    try {{
      spr.allocate(512, 16);
    }} catch (const std::bad_alloc&) {{
      threw = true;
    }}
    if (!threw) return 4;
    up.max_live_bytes = 65536;
    void* okp = spr.allocate(512, 16);
    if (!okp) return 5;
    spr.deallocate(okp, 512, 16);
  }}

  // 3. vector<bool> allocation failure safety & recovery
  {{
    LimitedResource vb_up(4);
    std::pmr::vector<bool> vb(&vb_up);
    for (int i = 0; i < 16; ++i) vb.push_back((i % 2) == 0);
    std::size_t prev_cap = vb.capacity();
    bool threw = false;
    try {{
      vb.reserve(1024);
    }} catch (const std::bad_alloc&) {{
      threw = true;
    }}
    if (!threw) return 6;
    if (vb.size() != 16 || vb.capacity() != prev_cap) return 7;
    for (int i = 0; i < 16; ++i) {{
      if (vb[i] != ((i % 2) == 0)) return 8;
    }}
    vb_up.max_live_bytes = 4096;
    vb.reserve(128);
    if (vb.capacity() < 128) return 9;
    if (vb.get_allocator().resource() != &vb_up) return 10;
  }}
  std::printf("ok\n");
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "ok\n");
    Ok(())
}

#[test]
fn pool_size_class_and_alignment_boundaries_and_overaligned_elements() -> Result<(), String> {
    let src = format!(
        r#"{LIMITED_RESOURCE_HEADER}
struct alignas(32) OverAlignedElem {{
  std::pmr::polymorphic_allocator<int> alloc;
  int tag;
  using allocator_type = std::pmr::polymorphic_allocator<int>;
  OverAlignedElem(int t, allocator_type a) : alloc(a), tag(t) {{}}
  OverAlignedElem(const OverAlignedElem& o, allocator_type a) : alloc(a), tag(o.tag) {{}}
}};

int main() {{
  LimitedResource up;
  {{
    std::pmr::unsynchronized_pool_resource upr(&up);
    const std::size_t sizes[9]  = {{0, 1, 7, 8, 9, 15, 16, 64, 512}};
    const std::size_t aligns[6] = {{1, 2, 4, 8, 32, 64}};
    for (int s = 0; s < 9; ++s) {{
      for (int a = 0; a < 6; ++a) {{
        void* p = upr.allocate(sizes[s], aligns[a]);
        if ((reinterpret_cast<std::size_t>(p) & (aligns[a] - 1)) != 0) return 1;
        if (sizes[s] > 0) {{
          static_cast<unsigned char*>(p)[0] = 0x5A;
          static_cast<unsigned char*>(p)[sizes[s] - 1] = 0xA5;
        }}
        upr.deallocate(p, sizes[s], aligns[a]);
      }}
    }}

    // Over-aligned allocator-aware elements inside pmr::vector backed by pool
    std::pmr::vector<OverAlignedElem> vec(&upr);
    for (int i = 0; i < 6; ++i) {{
      vec.emplace_back(i + 100);
      if ((reinterpret_cast<std::size_t>(&vec.back()) & 31) != 0) return 2;
      if (vec.back().alloc.resource() != &upr) return 3;
    }}
  }}
  if (up.live_blocks != 0 || up.live_bytes != 0) return 4;
  std::printf("ok\n");
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "ok\n");
    Ok(())
}
