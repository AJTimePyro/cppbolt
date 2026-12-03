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

fn run_wasm(source: &str) -> Result<String, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    let wasm = compile_with_provider(source, "<input>", 256, &includes)
        .map_err(|e| format!("Compilation error: {e}"))?;
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let wasm_path = std::env::temp_dir().join(format!("pmr_csem_{id}_{c}.wasm"));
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

fn run_native_compare(compiler: &str, source: &str) -> Result<String, String> {
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let cpp_path = std::env::temp_dir().join(format!("pmr_csem_{id}_{c}.cpp"));
    let bin_path = std::env::temp_dir().join(format!("pmr_csem_{id}_{c}.bin"));
    fs::write(&cpp_path, source).map_err(|e| format!("write cpp: {e}"))?;
    let compile = Command::new(compiler)
        .args(["-std=c++17", "-O1"])
        .arg(&cpp_path)
        .arg("-o")
        .arg(&bin_path)
        .output()
        .map_err(|e| format!("run native compiler: {e}"))?;
    if !compile.status.success() {
        return Err(format!(
            "{compiler} failed: {}",
            String::from_utf8_lossy(&compile.stderr)
        ));
    }
    let run = Command::new(&bin_path)
        .output()
        .map_err(|e| format!("run native bin: {e}"))?;
    let _ = fs::remove_file(&cpp_path);
    let _ = fs::remove_file(&bin_path);
    if !run.status.success() {
        return Err(format!("{compiler} runtime failed"));
    }
    Ok(String::from_utf8_lossy(&run.stdout).into_owned())
}

#[test]
fn adl_template_positive_and_native_parity() -> Result<(), String> {
    let src = r#"
#include <cstdio>

namespace assoc {
  template <class T>
  struct Tag { T v; };

  template <class T>
  int probe(const Tag<T>& t) { return t.v + 10; }

  template <class T>
  bool operator==(const Tag<T>& a, const Tag<T>& b) { return a.v == b.v; }
}

template <class X>
int call_probe(const X& x, const X& y) {
  return probe(x) + ((x == y) ? 1 : 0);
}

int main() {
  assoc::Tag<int> a{5}, b{5}, c{6};
  std::printf("%d %d\n", call_probe(a, b), call_probe(a, c));
  return 0;
}
"#;
    let wasm_out = run_wasm(src)?;
    assert_eq!(wasm_out, "16 15\n");
    assert_eq!(run_native_compare("g++", src)?, wasm_out);
    assert_eq!(run_native_compare("clang++", src)?, wasm_out);
    Ok(())
}

#[test]
fn adl_template_negative_isolation() -> Result<(), String> {
    // 1. Unrelated namespace template must NOT be found via ADL.
    compile_err(
        r#"
namespace ns_a { struct S { int v; }; }
namespace ns_b { template <class T> int probe(const T& x) { return x.v; } }
template <class X> int call_it(const X& x) { return probe(x); }
int main() { ns_a::S s{1}; return call_it(s); }
"#,
    )?;

    // 2. Qualified call must NOT trigger ADL into another namespace.
    compile_err(
        r#"
namespace ns_a { struct S { int v; }; template <class T> int probe(const T& x) { return x.v; } }
namespace ns_b { int dummy() { return 0; } }
template <class X> int call_it(const X& x) { return ns_b::probe(x); }
int main() { ns_a::S s{1}; return call_it(s); }
"#,
    )?;

    // 3. Nested detail namespace is NOT an associated namespace of enclosing ns_a::S.
    compile_err(
        r#"
namespace ns_a {
  struct S { int v; };
  namespace detail { template <class T> int probe(const T& x) { return x.v; } }
}
template <class X> int call_it(const X& x) { return probe(x); }
int main() { ns_a::S s{1}; return call_it(s); }
"#,
    )?;

    // 4. Fundamental types have no associated namespace.
    compile_err(
        r#"
namespace ns_b { template <class T> int probe(const T& x) { return x; } }
template <class X> int call_it(const X& x) { return probe(x); }
int main() { return call_it(42); }
"#,
    )?;
    Ok(())
}

#[test]
fn nested_alias_template_converting_ctor_and_partial_spec_injected_name() -> Result<(), String> {
    let src = r#"
#include <cstdio>

template <class T>
struct Outer {
  template <class U>
  using Inner = U*;
};

template <class T>
struct PtrBox {
  T* ptr;
  PtrBox(T* p) : ptr(p) {}
};

int take_box(PtrBox<int> b) { return *b.ptr; }

template <class T>
struct PartialSelf {
  int v;
};

template <class T>
struct PartialSelf<T*> {
  T val;
  PartialSelf(T x) : val(x) {}
  PartialSelf clone() const { return PartialSelf(val + 1); }
};

int main() {
  int x = 41;
  Outer<double>::Inner<int> p = &x;
  int got = take_box(p);
  PartialSelf<int*> ps(7);
  PartialSelf<int*> ps2 = ps.clone();
  std::printf("%d %d\n", got, ps2.val);
  return 0;
}
"#;
    let wasm_out = run_wasm(src)?;
    assert_eq!(wasm_out, "41 8\n");
    assert_eq!(run_native_compare("g++", src)?, wasm_out);
    assert_eq!(run_native_compare("clang++", src)?, wasm_out);

    // Nested alias template name must NOT leak into global scope.
    compile_err(
        r#"
template <class T>
struct Outer {
  template <class U>
  using LeakedAlias = U*;
};
int main() {
  LeakedAlias<int> p = nullptr;
  return p == nullptr ? 0 : 1;
}
"#,
    )?;
    Ok(())
}

#[test]
fn empty_copy_list_rejects_explicit_default_constructor() -> Result<(), String> {
    for source in [
        "struct Tag { explicit Tag() {} }; Tag tag = {}; int main() {}",
        "struct Tag { explicit Tag() {} }; int main() { Tag tag = {}; }",
        "struct Tag { explicit Tag() {} }; struct Holder { Tag tag = {}; }; int main() { Holder h; }",
        "#include <memory>\nstd::allocator_arg_t tag = {}; int main() {}",
    ] {
        assert!(compile_err(source)?.contains("explicit in copy-list-initialization"));
    }
    run_wasm(
        "struct Tag { explicit Tag() {} }; struct Holder { Tag tag{}; }; int main() { Tag tag{}; Holder h; }",
    )?;
    Ok(())
}
