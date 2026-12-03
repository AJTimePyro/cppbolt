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
    let wasm_path = std::env::temp_dir().join(format!("vec_c17_{id}_{c}.wasm"));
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
        Ok(_) => Err(format!(
            "Expected compilation failure, but succeeded for:\n{source}"
        )),
        Err(e) => Ok(e.to_string()),
    }
}

#[test]
fn all_constructors_accessors_comparisons_and_defaulted_ctors() -> Result<(), String> {
    let src = r#"
#include <vector>
#include <memory_resource>
#include <stdexcept>
#include <cstdio>

struct DefaultedPair {
  int a = 7;
  DefaultedPair() = default;
  DefaultedPair(const DefaultedPair&) = default;
  DefaultedPair(DefaultedPair&&) = default;
  DefaultedPair& operator=(const DefaultedPair&) = default;
  DefaultedPair& operator=(DefaultedPair&&) = default;
  ~DefaultedPair() = default;
};

int main() {
  // Defaulted special members including polymorphic_allocator
  std::pmr::polymorphic_allocator<int> pa1;
  std::pmr::polymorphic_allocator<int> pa2(pa1);
  if (pa1 != pa2) return 1;
  DefaultedPair dp1;
  DefaultedPair dp2(dp1);
  dp2.a = 9;
  dp1 = dp2;
  if (dp1.a != 9) return 2;

  // All constructors + integral-vs-iterator disambiguation
  std::vector<int> v_empty;
  if (!v_empty.empty() || v_empty.size() != 0) return 3;

  std::vector<int> v_n(4);
  if (v_n.size() != 4 || v_n[0] != 0 || v_n[3] != 0) return 4;

  std::vector<int> v_fill(3, 42);
  if (v_fill.size() != 3 || v_fill.front() != 42 || v_fill.back() != 42) return 5;

  int arr[4] = {10, 20, 30, 40};
  std::vector<int> v_range(arr, arr + 4);
  if (v_range.size() != 4 || v_range.data()[2] != 30) return 6;

  // Reverse and const iterators
  int sum_rev = 0;
  for (auto it = v_range.crbegin(); it != v_range.crend(); ++it) {
    sum_rev = sum_rev * 100 + *it;
  }
  if (sum_rev != 40302010) return 7;

  // at() out_of_range
  bool caught_oor = false;
  try {
    (void)v_range.at(4);
  } catch (const std::out_of_range&) {
    caught_oor = true;
  }
  if (!caught_oor) return 8;

  // Comparisons & swap
  std::vector<int> v_lt{10, 20, 29, 99};
  if (!(v_lt < v_range) || !(v_lt <= v_range) || !(v_range > v_lt) || !(v_range >= v_lt)) return 9;
  if (v_lt == v_range || !(v_lt != v_range)) return 10;
  std::swap(v_lt, v_range);
  if (v_lt[2] != 30 || v_range[2] != 29) return 11;

  // CTAD
  std::vector ctad_range(arr, arr + 3);
  if (ctad_range.size() != 3 || ctad_range[1] != 20) return 12;

  std::printf("ok\n");
  return 0;
}
"#;
    assert_eq!(run(src)?, "ok\n");

    // Negative: explicit constructors reject copy-initialization and copy-list-init
    compile_err(
        r#"
#include <memory_resource>
int main() { std::allocator_arg_t a = {}; return 0; }
"#,
    )?;
    compile_err(
        r#"
#include <vector>
int main() { std::vector<int> v = 5; return 0; }
"#,
    )?;
    compile_err(
        r#"
#include <vector>
#include <memory>
int main() { std::allocator<int> a; std::vector<int> v = a; return 0; }
"#,
    )?;
    Ok(())
}

#[test]
fn input_iterators_move_iterator_incomplete_and_non_default_alloc() -> Result<(), String> {
    let src = r#"
#include <vector>
#include <iterator>
#include <new>
#include <cstdio>
#include <cstddef>

template <class T>
struct NonDefaultAlloc {
  using value_type = T;
  int id;
  explicit NonDefaultAlloc(int i) : id(i) {}
  template <class U>
  NonDefaultAlloc(const NonDefaultAlloc<U>& o) : id(o.id) {}
  T* allocate(std::size_t n) {
    return static_cast<T*>(::operator new(n * sizeof(T), static_cast<std::align_val_t>(alignof(T))));
  }
  void deallocate(T* p, std::size_t n) {
    ::operator delete(p, n * sizeof(T), static_cast<std::align_val_t>(alignof(T)));
  }
  template <class U>
  bool operator==(const NonDefaultAlloc<U>& o) const { return id == o.id; }
  template <class U>
  bool operator!=(const NonDefaultAlloc<U>& o) const { return id != o.id; }
};

struct SinglePassIter {
  using iterator_category = std::input_iterator_tag;
  using value_type = int;
  using difference_type = std::ptrdiff_t;
  using pointer = int*;
  using reference = int&;
  const int* p;
  SinglePassIter& operator++() { ++p; return *this; }
  int operator*() const { return *p; }
  bool operator==(const SinglePassIter& o) const { return p == o.p; }
  bool operator!=(const SinglePassIter& o) const { return p != o.p; }
};

struct TrackMove {
  int v;
  explicit TrackMove(int x) : v(x) {}
  TrackMove(const TrackMove&) = delete;
  TrackMove& operator=(const TrackMove&) = delete;
  TrackMove(TrackMove&& o) noexcept : v(o.v) { o.v = -1; }
  TrackMove& operator=(TrackMove&& o) noexcept { v = o.v; o.v = -1; return *this; }
};

struct Node {
  int val;
  std::vector<Node> children;
};

int main() {
  // 1. Non-default-constructible stateful allocator with single-pass input_iterator insert & assign
  NonDefaultAlloc<int> alloc(7);
  std::vector<int, NonDefaultAlloc<int>> sv({1, 5}, alloc);
  const int raw[3] = {2, 3, 4};
  sv.insert(sv.begin() + 1, SinglePassIter{raw}, SinglePassIter{raw + 3});
  if (sv.size() != 5 || sv[0] != 1 || sv[1] != 2 || sv[3] != 4 || sv[4] != 5) return 1;
  sv.assign(SinglePassIter{raw}, SinglePassIter{raw + 2});
  if (sv.size() != 2 || sv[0] != 2 || sv[1] != 3) return 2;

  // 2. std::move_iterator & std::make_move_iterator: range ctor, assign, insert, arithmetic, comparisons
  std::vector<TrackMove> src;
  src.emplace_back(20);
  src.emplace_back(30);
  src.emplace_back(50);

  auto m_beg = std::make_move_iterator(src.begin());
  auto m_end = std::make_move_iterator(src.end());
  if ((m_end - m_beg) != 3) return 3;
  if (!((m_beg + 1) < m_end) || !((1 + m_beg) <= m_end) || (m_beg == m_end)) return 4;
  std::move_iterator<const TrackMove*> cm_beg(m_beg);
  if (cm_beg != m_beg) return 5;

  // Range construction with move_iterator
  std::vector<TrackMove> dst(m_beg, m_beg + 2);
  if (dst.size() != 2 || dst[0].v != 20 || dst[1].v != 30) return 6;
  if (src[0].v != -1 || src[1].v != -1 || src[2].v != 50) return 7;

  // In-capacity range insertion with move_iterator
  dst.reserve(8);
  dst.insert(dst.begin() + 1, std::make_move_iterator(src.begin() + 2), std::make_move_iterator(src.end()));
  if (dst.size() != 3 || dst[0].v != 20 || dst[1].v != 50 || dst[2].v != 30) return 8;
  if (src[2].v != -1) return 9;

  // Range assignment with move_iterator
  std::vector<TrackMove> src2;
  src2.emplace_back(77);
  src2.emplace_back(88);
  dst.assign(std::make_move_iterator(src2.begin()), std::make_move_iterator(src2.end()));
  if (dst.size() != 2 || dst[0].v != 77 || dst[1].v != 88) return 10;
  if (src2[0].v != -1 || src2[1].v != -1) return 11;

  // 3. Incomplete element type Node
  Node root;
  root.val = 1;
  Node child;
  child.val = 2;
  root.children.push_back(child);
  if (root.children.size() != 1 || root.children[0].val != 2) return 12;

  std::printf("ok\n");
  return 0;
}
"#;
    assert_eq!(run(src)?, "ok\n");

    // Negative: move-only element cannot be copy-constructed
    compile_err(
        r#"
#include <vector>
struct MO { MO(int) {} MO(const MO&) = delete; MO(MO&&) = default; };
int main() {
  std::vector<MO> a;
  std::vector<MO> b(a);
  return 0;
}
"#,
    )?;
    Ok(())
}

#[test]
fn adversarial_exception_lifetime_aliasing_and_overflow() -> Result<(), String> {
    let src = r#"
#include <vector>
#include <stdexcept>
#include <new>
#include <cstdio>
#include <cstddef>

struct Boom {};

struct Tracked {
  static int live;
  static int copy_countdown;
  int v;
  explicit Tracked(int x = 0) : v(x) { ++live; }
  Tracked(const Tracked& o) : v(o.v) {
    if (copy_countdown > 0 && --copy_countdown == 0) throw Boom();
    ++live;
  }
  Tracked& operator=(const Tracked& o) {
    if (copy_countdown > 0 && --copy_countdown == 0) throw Boom();
    v = o.v;
    return *this;
  }
  ~Tracked() { --live; }
};
int Tracked::live = 0;
int Tracked::copy_countdown = 0;

int main() {
  {
    std::vector<Tracked> v;
    v.reserve(8);
    v.emplace_back(10);
    v.emplace_back(20);
    // Aliasing: push_back, insert, resize, assign referencing v[0]
    v.push_back(v[0]);
    v.insert(v.begin() + 1, 2, v[0]);
    if (v.size() != 5 || v[1].v != 10 || v[4].v != 10) return 1;
    v.resize(12, v[0]); // triggers reallocation while aliasing v[0]
    if (v.size() != 12 || v[11].v != 10) return 2;
    v.assign(20, v[0]); // triggers reallocation while aliasing v[0]
    if (v.size() != 20 || v[19].v != 10) return 3;

    // Strong exception guarantee on push_back reallocation when copy throws
    v.shrink_to_fit();
    std::size_t old_cap = v.capacity();
    int before_live = Tracked::live;
    Tracked::copy_countdown = 3;
    bool caught = false;
    try {
      v.push_back(Tracked(99));
    } catch (const Boom&) {
      caught = true;
    }
    Tracked::copy_countdown = 0;
    if (!caught) return 4;
    if (v.size() != 20 || v.capacity() != old_cap || Tracked::live != before_live) return 5;
  }
  if (Tracked::live != 0) return 6;

  // Overflow / max_size boundary
  {
    std::vector<int> ov;
    bool caught_len = false;
    try {
      ov.reserve(ov.max_size() + 1);
    } catch (const std::length_error&) {
      caught_len = true;
    }
    if (!caught_len) return 7;
  }
  std::printf("ok\n");
  return 0;
}
"#;
    assert_eq!(run(src)?, "ok\n");
    Ok(())
}

#[test]
fn vector_bool_bit_boundaries_stateful_insert_and_ops() -> Result<(), String> {
    let src = r#"
#include <vector>
#include <memory_resource>
#include <cstdio>
#include <cstddef>

template <class T>
struct BoolAlloc {
  using value_type = T;
  int id;
  explicit BoolAlloc(int i) : id(i) {}
  template <class U>
  BoolAlloc(const BoolAlloc<U>& o) : id(o.id) {}
  T* allocate(std::size_t n) { return static_cast<T*>(::operator new(n * sizeof(T))); }
  void deallocate(T* p, std::size_t n) { ::operator delete(p, n * sizeof(T)); }
  template <class U> bool operator==(const BoolAlloc<U>& o) const { return id == o.id; }
  template <class U> bool operator!=(const BoolAlloc<U>& o) const { return id != o.id; }
};

int main() {
  // Non-default-constructible stateful allocator with vector<bool>::insert range
  BoolAlloc<bool> ba(3);
  std::vector<bool, BoolAlloc<bool>> vb(ba);
  const std::size_t lens[7] = {0, 1, 7, 8, 9, 63, 65};
  for (int k = 0; k < 7; ++k) {
    vb.assign(lens[k], false);
    for (std::size_t i = 0; i < lens[k]; ++i) {
      if ((i % 3) == 0) vb[i] = true;
    }
    vb.flip();
    for (std::size_t i = 0; i < lens[k]; ++i) {
      if (vb[i] != ((i % 3) != 0)) return 1;
    }
  }
  bool arr[3] = {true, false, true};
  vb.assign(2, false);
  vb.insert(vb.begin() + 1, arr, arr + 3);
  if (vb.size() != 5 || !vb[1] || vb[2] || !vb[3]) return 2;

  // Proxy swap & reverse iterators
  std::vector<bool>::swap(vb[0], vb[1]);
  if (!vb[0] || vb[1]) return 3;
  int rev_count = 0;
  for (auto it = vb.crbegin(); it != vb.crend(); ++it) ++rev_count;
  if (rev_count != 5) return 4;

  // PMR vector<bool> comparison & shrink_to_fit
  std::pmr::monotonic_buffer_resource mbr(256);
  std::pmr::vector<bool> pb1({true, false, true}, &mbr);
  std::pmr::vector<bool> pb2({true, false, false}, &mbr);
  if (!(pb2 < pb1) || pb1 == pb2) return 5;
  pb1.reserve(64);
  pb1.shrink_to_fit();
  if (pb1.capacity() != 3 || !pb1[0] || pb1[1] || !pb1[2]) return 6;

  std::printf("ok\n");
  return 0;
}
"#;
    assert_eq!(run(src)?, "ok\n");
    Ok(())
}
