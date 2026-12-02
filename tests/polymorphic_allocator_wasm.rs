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
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    let wasm = compile_with_provider(source, "<input>", 256, &includes)
        .map_err(|e| format!("Compilation error: {e}"))?;
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let wasm_path = std::env::temp_dir().join(format!("pa_wasm_{id}_{c}.wasm"));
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

fn compile_err(source: &str) -> Result<String, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    match compile_with_provider(source, "<input>", 256, &includes) {
        Ok(_) => Err("expected compilation failure, but compilation succeeded".to_string()),
        Err(e) => Ok(e.to_string()),
    }
}

#[test]
fn resource_identity_and_default_capture() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
struct IdRes : std::pmr::memory_resource {
  int id;
  IdRes(int i) : id(i) {}
  void* do_allocate(size_t b, size_t a) override { return ::operator new(b, (std::align_val_t)a); }
  void do_deallocate(void* p, size_t b, size_t a) override { ::operator delete(p, b, (std::align_val_t)a); }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this == &o; }
};
int main() {
  IdRes r1(1), r2(2);
  std::pmr::polymorphic_allocator<int> a0;
  std::pmr::set_default_resource(&r1);
  std::pmr::polymorphic_allocator<int> a1;
  std::pmr::set_default_resource(&r2);
  std::pmr::polymorphic_allocator<double> a1_conv(a1);
  std::pmr::polymorphic_allocator<int> a1_copy(a1);
  std::pmr::polymorphic_allocator<int> a2(&r2);
  auto a_sel = a1.select_on_container_copy_construction();
  std::pmr::set_default_resource(nullptr);
  std::printf("%d %d %d %d %d %d\n",
    (int)(a0.resource() == std::pmr::new_delete_resource()),
    (int)(a1.resource() == &r1),
    (int)(a1_conv.resource() == &r1),
    (int)(a1_copy.resource() == &r1),
    (int)(a2.resource() == &r2),
    (int)(a_sel.resource() == &r2));
}
"#;
    assert_eq!(run(src)?, "1 1 1 1 1 1\n");
    Ok(())
}

#[test]
fn byte_count_align_overflow_and_bad_alloc() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
#include <new>
struct alignas(64) Over64 { int x; };
struct TrackRes : std::pmr::memory_resource {
  size_t bytes = 0, align = 0;
  void* do_allocate(size_t b, size_t a) override {
    bytes = b; align = a;
    return ::operator new(b, (std::align_val_t)a);
  }
  void do_deallocate(void* p, size_t b, size_t a) override {
    bytes = b; align = a;
    ::operator delete(p, b, (std::align_val_t)a);
  }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this == &o; }
};
int main() {
  TrackRes r;
  std::pmr::polymorphic_allocator<Over64> a(&r);
  Over64* p = a.allocate(2);
  std::printf("%zu %zu\n", r.bytes, r.align);
  a.deallocate(p, 2);
  std::printf("%zu %zu\n", r.bytes, r.align);

  int got_len = 0;
  try {
    (void)a.allocate((~size_t(0) / sizeof(Over64)) + 1);
  } catch (const std::bad_array_new_length&) {
    got_len = 1;
  }

  std::pmr::polymorphic_allocator<int> null_alloc(std::pmr::null_memory_resource());
  int got_bad_alloc = 0;
  try {
    (void)null_alloc.allocate(1);
  } catch (const std::bad_alloc&) {
    got_bad_alloc = 1;
  }
  std::printf("%d %d\n", got_len, got_bad_alloc);
}
"#;
    assert_eq!(run(src)?, "128 64\n128 64\n1 1\n");
    Ok(())
}

#[test]
fn cross_type_equality_and_traits() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory>
#include <memory_resource>
struct EqGroupRes : std::pmr::memory_resource {
  int magic = 0x51515151;
  int group;
  EqGroupRes(int g) : group(g) {}
  void* do_allocate(size_t b, size_t a) override { return ::operator new(b, (std::align_val_t)a); }
  void do_deallocate(void* p, size_t b, size_t a) override { ::operator delete(p, b, (std::align_val_t)a); }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override {
    const EqGroupRes* other = (const EqGroupRes*)&o;
    return other->magic == 0x51515151 && other->group == group;
  }
};
int main() {
  EqGroupRes r1a(7), r1b(7), r2(9);
  std::pmr::polymorphic_allocator<int> a1(&r1a);
  std::pmr::polymorphic_allocator<double> a1b(&r1b);
  std::pmr::polymorphic_allocator<char> a2(&r2);
  using Traits = std::allocator_traits<std::pmr::polymorphic_allocator<int>>;
  std::printf("%d %d %d %d %d %d %d\n",
    (int)(a1 == a1b),
    (int)(a1 != a1b),
    (int)(a1 == a2),
    (int)(a1 != a2),
    (int)Traits::propagate_on_container_copy_assignment::value,
    (int)Traits::propagate_on_container_move_assignment::value,
    (int)Traits::propagate_on_container_swap::value);
}
"#;
    assert_eq!(run(src)?, "1 0 0 1 0 0 0\n");
    Ok(())
}

#[test]
fn uses_allocator_forwarding_and_nesting() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory>
#include <memory_resource>
#include <utility>
struct Res : std::pmr::memory_resource {
  void* do_allocate(size_t b, size_t a) override { return ::operator new(b, (std::align_val_t)a); }
  void do_deallocate(void* p, size_t b, size_t a) override { ::operator delete(p, b, (std::align_val_t)a); }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this == &o; }
};
struct MoveOnly {
  int val;
  MoveOnly(int v) : val(v) {}
  MoveOnly(const MoveOnly&) = delete;
  MoveOnly(MoveOnly&& o) noexcept : val(o.val) { o.val = -1; }
};
struct Inner {
  using allocator_type = std::pmr::polymorphic_allocator<int>;
  MoveOnly m;
  std::pmr::memory_resource* res;
  Inner(std::allocator_arg_t, const allocator_type& a, MoveOnly&& mo)
      : m(std::move(mo)), res(a.resource()) {}
};
struct Outer {
  using allocator_type = std::pmr::polymorphic_allocator<int>;
  Inner* inner;
  allocator_type alloc;
  Outer(MoveOnly&& m, const allocator_type& a) : alloc(a) {
    std::pmr::polymorphic_allocator<Inner> ai(a);
    inner = ai.allocate(1);
    ai.construct(inner, std::move(m));
  }
  ~Outer() {
    std::pmr::polymorphic_allocator<Inner> ai(alloc);
    ai.destroy(inner);
    ai.deallocate(inner, 1);
  }
};
int main() {
  Res r;
  std::pmr::polymorphic_allocator<Outer> ao(&r);
  Outer* o = ao.allocate(1);
  MoveOnly m(88);
  ao.construct(o, std::move(m));
  std::printf("%d %d %d\n", o->inner->m.val, (int)(o->inner->res == &r), m.val);
  ao.destroy(o);
  ao.deallocate(o, 1);
}
"#;
    assert_eq!(run(src)?, "88 1 -1\n");
    Ok(())
}

#[test]
fn pair_construction_forms_and_unwind_cleanup() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <memory_resource>
#include <tuple>
#include <utility>
struct Res : std::pmr::memory_resource {
  void* do_allocate(size_t b, size_t a) override { return ::operator new(b, (std::align_val_t)a); }
  void do_deallocate(void* p, size_t b, size_t a) override { ::operator delete(p, b, (std::align_val_t)a); }
  bool do_is_equal(const std::pmr::memory_resource& o) const noexcept override { return this == &o; }
};
struct Plain { int x; Plain(int v = 5) : x(v) {} };
struct Tag {
  using allocator_type = std::pmr::polymorphic_allocator<int>;
  int x;
  std::pmr::memory_resource* res;
  Tag(std::allocator_arg_t, const allocator_type& a, int v = 7) : x(v), res(a.resource()) {}
  Tag(std::allocator_arg_t, const allocator_type& a, const Tag& o) : x(o.x + 1), res(a.resource()) {}
  Tag(std::allocator_arg_t, const allocator_type& a, Tag&& o) : x(o.x + 2), res(a.resource()) {}
};
struct TrackedFirst {
  static int destroyed;
  static int live;
  int x;
  TrackedFirst(int v) : x(v) { ++live; }
  TrackedFirst(const TrackedFirst& o) : x(o.x) { ++live; }
  TrackedFirst(TrackedFirst&& o) noexcept : x(o.x) { ++live; }
  ~TrackedFirst() { ++destroyed; --live; }
};
int TrackedFirst::destroyed = 0;
int TrackedFirst::live = 0;
struct ThrowingSecond {
  ThrowingSecond(int) { throw 1; }
};
int main() {
  Res r;
  using P1 = std::pair<Plain, Tag>;
  std::pmr::polymorphic_allocator<P1> a1(&r);
  P1* p1 = a1.allocate(1);
  a1.construct(p1);
  std::printf("%d %d %d\n", p1->first.x, p1->second.x, (int)(p1->second.res == &r));
  a1.destroy(p1);
  a1.construct(p1, 10, 20);
  std::printf("%d %d %d\n", p1->first.x, p1->second.x, (int)(p1->second.res == &r));

  std::pair<int, Tag> src_pair(30, Tag(std::allocator_arg, std::pmr::polymorphic_allocator<int>(), 40));
  a1.destroy(p1);
  a1.construct(p1, src_pair);
  std::printf("%d %d %d\n", p1->first.x, p1->second.x, (int)(p1->second.res == &r));
  a1.destroy(p1);
  a1.construct(p1, std::move(src_pair));
  std::printf("%d %d %d\n", p1->first.x, p1->second.x, (int)(p1->second.res == &r));
  a1.destroy(p1);
  a1.deallocate(p1, 1);

  using PFail = std::pair<TrackedFirst, ThrowingSecond>;
  std::pmr::polymorphic_allocator<PFail> af(&r);
  PFail* pf = af.allocate(1);
  int caught = 0;
  try {
    af.construct(pf, std::piecewise_construct, std::forward_as_tuple(9), std::forward_as_tuple(10));
  } catch (int) {
    caught = 1;
  }
  std::printf("%d %d %d\n", caught, TrackedFirst::live, (int)(TrackedFirst::destroyed >= 1));
  af.deallocate(pf, 1);
}
"#;
    assert_eq!(run(src)?, "5 7 1\n10 20 1\n30 41 1\n30 42 1\n1 0 1\n");
    Ok(())
}

#[test]
fn negative_deleted_copy_assign_and_invalid_uses_allocator() -> Result<(), String> {
    let copy_assign_src = r#"#include <memory_resource>
int main() {
  std::pmr::polymorphic_allocator<int> a, b;
  a = b;
}
"#;
    let err1 = compile_err(copy_assign_src)?;
    assert!(!err1.is_empty());

    let bad_uses_alloc_src = r#"#include <memory_resource>
struct Bad {
  using allocator_type = std::pmr::polymorphic_allocator<int>;
  Bad(int) {}
};
int main() {
  std::pmr::polymorphic_allocator<Bad> a;
  Bad* p = a.allocate(1);
  a.construct(p, 1);
}
"#;
    let err2 = compile_err(bad_uses_alloc_src)?;
    assert!(!err2.is_empty());
    Ok(())
}
