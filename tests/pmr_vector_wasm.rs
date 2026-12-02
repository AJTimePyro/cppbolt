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
    let wasm_path = std::env::temp_dir().join(format!("pmr_vec_wasm_{id}_{c}.wasm"));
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

const TRACKING_RES: &str = r#"
#include <cstdio>
#include <cstddef>
#include <new>
#include <vector>

struct TrackRes : public std::pmr::memory_resource {
  int allocs = 0;
  int deallocs = 0;
  int live_blocks = 0;
  std::size_t live_bytes = 0;
  std::size_t last_align = 0;
  bool fail_next = false;

  void* do_allocate(std::size_t bytes, std::size_t align) override {
    if (fail_next) {
      fail_next = false;
      throw std::bad_alloc();
    }
    ++allocs;
    ++live_blocks;
    live_bytes += bytes;
    last_align = align;
    return std::pmr::new_delete_resource()->allocate(bytes, align);
  }

  void do_deallocate(void* p, std::size_t bytes, std::size_t align) override {
    ++deallocs;
    --live_blocks;
    live_bytes -= bytes;
    std::pmr::new_delete_resource()->deallocate(p, bytes, align);
  }

  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
    return this == &o;
  }
};
"#;

#[test]
fn vector_header_alone_and_resource_accounting() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_RES}
int main() {{
  TrackRes r1;
  std::pmr::memory_resource* prev = std::pmr::set_default_resource(&r1);
  {{
    std::pmr::vector<int> v;
    v.push_back(1);
    v.emplace_back(2);
    v.insert(v.begin() + 1, 9);
    v.emplace(v.end(), 3);
    v.erase(v.begin());
    v.reserve(16);
    v.resize(6, 4);
    v.shrink_to_fit();
    v.assign({{10, 20, 30}});
    int ok = (v.get_allocator().resource() == &r1) &&
             (v.size() == 3 && v[0] == 10 && v[1] == 20 && v[2] == 30) &&
             (r1.allocs > 0 && r1.live_blocks == 1);
    std::printf("%d\n", ok);
  }}
  std::pmr::set_default_resource(prev);
  std::printf("%d\n", r1.live_blocks == 0 && r1.live_bytes == 0 && r1.allocs == r1.deallocs);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1\n1\n");
    Ok(())
}

#[test]
fn copy_move_assignment_and_swap_propagation() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_RES}
int main() {{
  TrackRes r1;
  TrackRes r2;
  std::pmr::memory_resource* prev = std::pmr::set_default_resource(&r1);
  {{
    std::pmr::vector<int> src({{1, 2, 3, 4}}, &r1);
    std::pmr::set_default_resource(&r2);
    std::pmr::vector<int> c_def(src);
    std::pmr::vector<int> c_exp(src, &r1);
    std::pmr::set_default_resource(&r1);

    int* src_ptr = src.data();
    int r1_allocs = r1.allocs;
    std::pmr::vector<int> m_eq(std::move(src), &r1);
    int eq_move = (m_eq.data() == src_ptr) && (r1.allocs == r1_allocs);

    int r2_allocs = r2.allocs;
    std::pmr::vector<int> m_uneq(std::move(c_exp), &r2);
    int uneq_move = (m_uneq.data() != nullptr) && (r2.allocs > r2_allocs) &&
                    (m_uneq.get_allocator().resource() == &r2);

    c_def = m_eq;
    int copy_assign = (c_def.get_allocator().resource() == &r2) && (c_def == m_eq);

    int* m_eq_ptr = m_eq.data();
    std::pmr::vector<int> ma_eq(&r1);
    ma_eq = std::move(m_eq);
    int move_assign_eq = (ma_eq.data() == m_eq_ptr) && (ma_eq.get_allocator().resource() == &r1);

    std::pmr::vector<int> ma_uneq(&r2);
    ma_uneq = std::move(ma_eq);
    int move_assign_uneq = (ma_uneq.get_allocator().resource() == &r2) &&
                           (ma_uneq.size() == 4 && ma_uneq[3] == 4);

    std::pmr::vector<int> sw1({{7, 8}}, &r1);
    std::pmr::vector<int> sw2({{9, 10, 11}}, &r1);
    sw1.swap(sw2);
    int sw_ok = (sw1.size() == 3 && sw2.size() == 2 && sw1[0] == 9 && sw2[1] == 8);

    std::printf("%d %d %d %d %d %d %d\n",
                c_def.get_allocator().resource() == &r2,
                eq_move,
                uneq_move,
                copy_assign,
                move_assign_eq,
                move_assign_uneq,
                sw_ok);
  }}
  std::pmr::set_default_resource(prev);
  std::printf("%d\n", r1.live_blocks == 0 && r2.live_blocks == 0);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1 1 1 1 1 1 1\n1\n");
    Ok(())
}

#[test]
fn overaligned_and_move_only_elements() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_RES}
struct alignas(64) OverAligned {{
  int x;
  OverAligned(int v = 0) : x(v) {{}}
}};

struct MoveOnly {{
  int x;
  explicit MoveOnly(int v) : x(v) {{}}
  MoveOnly(const MoveOnly&) = delete;
  MoveOnly& operator=(const MoveOnly&) = delete;
  MoveOnly(MoveOnly&& o) noexcept : x(o.x) {{ o.x = -1; }}
  MoveOnly& operator=(MoveOnly&& o) noexcept {{ x = o.x; o.x = -1; return *this; }}
}};

int main() {{
  TrackRes r;
  {{
    std::pmr::vector<OverAligned> vo(&r);
    for (int i = 0; i < 5; ++i) vo.emplace_back(i * 3);
    int ok_align = (r.last_align >= 64) &&
                   ((reinterpret_cast<std::size_t>(vo.data()) & 63) == 0) &&
                   (vo[4].x == 12);

    std::pmr::vector<MoveOnly> vm(&r);
    vm.emplace_back(11);
    vm.push_back(MoveOnly(22));
    vm.emplace_back(33);
    int ok_move = (vm.size() == 3 && vm[0].x == 11 && vm[1].x == 22 && vm[2].x == 33);
    std::printf("%d %d\n", ok_align, ok_move);
  }}
  std::printf("%d\n", r.live_blocks == 0 && r.live_bytes == 0);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1 1\n1\n");
    Ok(())
}

#[test]
fn exception_safety_and_partial_construction_cleanup() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_RES}
struct Bomb {{
  static int live_count;
  static int fail_at;
  int id;
  Bomb(int v) : id(v) {{
    if (live_count == fail_at) throw 99;
    ++live_count;
  }}
  Bomb(const Bomb& o) : id(o.id) {{
    if (live_count == fail_at) throw 99;
    ++live_count;
  }}
  ~Bomb() {{ --live_count; }}
}};
int Bomb::live_count = 0;
int Bomb::fail_at = -1;

int main() {{
  TrackRes r;
  // Allocation failure leaves existing vector intact.
  {{
    std::pmr::vector<int> v(&r);
    v.push_back(5);
    v.push_back(6);
    r.fail_next = true;
    int caught = 0;
    try {{
      v.reserve(64);
    }} catch (const std::bad_alloc&) {{
      caught = 1;
    }}
    std::printf("%d %d\n", caught, v.size() == 2 && v[0] == 5 && v[1] == 6);
  }}

  // Throwing element constructor during resize / vector<Bomb> cleanup.
  Bomb::live_count = 0;
  Bomb::fail_at = 3;
  int caught_elem = 0;
  try {{
    std::pmr::vector<Bomb> vb(5, Bomb(1), &r);
  }} catch (int) {{
    caught_elem = 1;
  }}
  Bomb::fail_at = -1;
  int clean_elem = (caught_elem == 1) && (Bomb::live_count == 0) && (r.live_blocks == 0);

  // Nested container partial construction cleanup on allocation failure.
  int caught_nested = 0;
  {{
    std::pmr::vector<std::pmr::vector<int>> nv(&r);
    nv.emplace_back(4, 1);
    nv.emplace_back(4, 2);
    r.fail_next = true;
    try {{
      nv.emplace_back(8, 3);
    }} catch (const std::bad_alloc&) {{
      caught_nested = 1;
    }}
    caught_nested = caught_nested && (nv.size() == 2 && nv[0][0] == 1 && nv[1][0] == 2);
  }}
  std::printf("%d %d %d\n", clean_elem, caught_nested, r.live_blocks == 0 && r.live_bytes == 0);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1 1\n1 1 1\n");
    Ok(())
}

#[test]
fn vector_bool_pmr_conformance() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_RES}
int main() {{
  TrackRes r1;
  TrackRes r2;
  {{
    std::pmr::vector<bool> vb1(&r1);
    for (int i = 0; i < 64; ++i) vb1.push_back((i & 1) == 0);
    vb1[1] = true;
    vb1[0].flip();
    int rebind_ok = (r1.last_align == 1) && (r1.live_blocks == 1) && (r1.live_bytes >= 8);

    vb1.reserve(128);
    vb1.resize(70, true);
    vb1.shrink_to_fit();

    int iter_count = 0;
    for (auto it = vb1.begin(); it != vb1.end(); ++it) {{
      if (*it) ++iter_count;
    }}

    std::pmr::vector<bool> vb2(&r2);
    vb2 = vb1;
    std::pmr::vector<bool> vb3(std::move(vb1), &r2);
    std::pmr::vector<bool> vb4({{true, false, true}}, &r2);
    vb4.swap(vb2);

    r2.fail_next = true;
    int caught = 0;
    try {{
      vb4.reserve(4096);
    }} catch (const std::bad_alloc&) {{
      caught = 1;
    }}

    int ok = rebind_ok &&
             (vb3.get_allocator().resource() == &r2) &&
             (vb4.size() == 70 && !vb4[0] && vb4[1] && vb4[69]) &&
             (vb2.size() == 3 && vb2[0] && !vb2[1] && vb2[2]) &&
             (iter_count == 38) &&
             (caught == 1);
    std::printf("%d\n", ok);
  }}
  std::printf("%d\n", r1.live_blocks == 0 && r2.live_blocks == 0 &&
                      r1.live_bytes == 0 && r2.live_bytes == 0);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1\n1\n");
    Ok(())
}

#[test]
fn nested_vectors_pairs_and_all_resources() -> Result<(), String> {
    let src = format!(
        r#"{TRACKING_RES}
#include <utility>

int main() {{
  TrackRes tr;
  alignas(64) unsigned char arena[16384];
  std::pmr::monotonic_buffer_resource mbr(arena, sizeof(arena), std::pmr::null_memory_resource());
  std::pmr::pool_options opts;
  opts.max_blocks_per_chunk = 8;
  opts.largest_required_pool_block = 128;
  std::pmr::unsynchronized_pool_resource upr(opts, &mbr);
  std::pmr::synchronized_pool_resource spr(opts, &upr);

  // Bounded monotonic + pool workload.
  {{
    std::pmr::vector<std::pmr::vector<int>> nv(&spr);
    nv.emplace_back(4, 7);
    std::pmr::vector<int> tmp({{1, 2, 3}}, &tr);
    nv.push_back(tmp);
    nv.push_back(std::move(tmp));

    std::pmr::vector<std::pair<std::pmr::vector<int>, int>> pv(&spr);
    pv.emplace_back(std::piecewise_construct,
                    std::forward_as_tuple(std::pmr::vector<int>({{9, 8}}, &tr)),
                    std::forward_as_tuple(55));

    int ok_prop = (nv[0].get_allocator().resource() == &spr) &&
                  (nv[1].get_allocator().resource() == &spr) &&
                  (nv[2].get_allocator().resource() == &spr) &&
                  (pv[0].first.get_allocator().resource() == &spr) &&
                  (nv[0][3] == 7 && nv[2][2] == 3 && pv[0].first[0] == 9 && pv[0].second == 55);
    std::printf("%d\n", ok_prop);
  }}

  // new_delete_resource & null_memory_resource failure
  std::pmr::vector<int> ndv(std::pmr::new_delete_resource());
  ndv.push_back(42);
  std::pmr::vector<int> nlv(std::pmr::null_memory_resource());
  int null_caught = 0;
  try {{
    nlv.push_back(1);
  }} catch (const std::bad_alloc&) {{
    null_caught = 1;
  }}

  // Reusable pool after release
  spr.release();
  std::pmr::vector<int> reused(&spr);
  reused.push_back(123);
  std::printf("%d %d %d\n", ndv[0] == 42, null_caught, reused[0] == 123 && tr.live_blocks == 0);
  return 0;
}}
"#
    );
    assert_eq!(run(&src)?, "1\n1 1 1\n");
    Ok(())
}
