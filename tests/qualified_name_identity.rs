//! Independent regressions for qualified-name and canonical type identity.
//!
//! Source spelling must survive parsing; implicit std lookup is performed at
//! resolution time and never merges a std declaration with a distinct global
//! declaration that happens to share its unqualified name.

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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    let wasm = compile_with_provider(source, "<input>", 256, &includes)
        .map_err(|e| format!("Compilation error: {e}"))?;
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let wasm_path = std::env::temp_dir().join(format!("qualified_name_{id}_{c}.wasm"));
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
    if !output.status.success() {
        return Err(format!(
            "Execution failed: {}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// A real library type and a distinct global type with the same unqualified
/// name must stay distinct. cppbolt WASM32 has a four-byte vptr, so the two
/// `sizeof` values differ; the third field asserts that directly.
#[test]
fn std_type_and_global_type_stay_distinct() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <new>
struct bad_alloc { char pad[3]; };
int main() {
    std::printf("%d %d %d\n", (int)sizeof(::bad_alloc), (int)sizeof(std::bad_alloc),
                (int)(sizeof(std::bad_alloc) != sizeof(::bad_alloc)));
}"#;
    let out = run(src)?;
    let fields: Vec<i32> = out
        .split_whitespace()
        .map(|s| s.parse::<i32>().unwrap_or(-1))
        .collect();
    assert_eq!(fields.len(), 3, "unexpected output: {out}");
    assert_eq!(fields[0], 3);
    assert_eq!(
        fields[2], 1,
        "std::bad_alloc was merged with global bad_alloc"
    );
    Ok(())
}

/// Ordinary nested namespaces must behave the same way, independently of the
/// implicit-std rule.
#[test]
fn nested_namespace_types_stay_distinct() -> Result<(), String> {
    let src = r#"#include <cstdio>
struct Y { int v; Y():v(1){} };
namespace outer { namespace inner { struct Y { int v; Y():v(2){} }; } }
int main() { ::Y a; outer::inner::Y b; std::printf("%d %d\n", a.v, b.v); }"#;
    assert_eq!(run(src)?, "1 2\n");
    Ok(())
}

/// Deeply qualified dependent type names and qualified static members must
/// resolve through the standard library declaration.
#[test]
fn deep_qualified_type_and_static_member() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <type_traits>
int main() {
    std::remove_reference<int&>::type x = 7;
    std::printf("%d %d\n", x, (int)std::is_void<void>::value);
}"#;
    assert_eq!(run(src)?, "7 1\n");
    Ok(())
}

/// Qualified parameter types must not hide user replacement allocation
/// functions from lookup.
#[test]
fn qualified_allocation_parameters_dispatch_to_replacement() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <cstdlib>
#include <new>
static int aligned_delete_calls = 0;
void operator delete(void* p, std::align_val_t a, const std::nothrow_t&) noexcept {
    ++aligned_delete_calls; (void)a; ::operator delete(p);
}
int main() {
    void* p = ::operator new(64, std::align_val_t(64));
    ::operator delete(p, std::align_val_t(64), std::nothrow);
    std::printf("%d\n", aligned_delete_calls);
}"#;
    assert_eq!(run(src)?, "1\n");
    Ok(())
}

/// Enums follow the same rule as structs: a global enum and a std enum with
/// the same unqualified name must not be treated as one type.
#[test]
fn enum_identity_stays_distinct() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <new>
enum class align_val_t { global_value = 9 };
int main() {
    int distinct = (int)align_val_t::global_value != (int)std::align_val_t(0);
    int same_name = (int)(sizeof(align_val_t) == sizeof(std::align_val_t));
    std::printf("%d %d\n", distinct, same_name);
}"#;
    let out = run(src)?;
    let fields: Vec<i32> = out
        .split_whitespace()
        .map(|s| s.parse::<i32>().unwrap_or(-1))
        .collect();
    assert_eq!(fields.len(), 2, "unexpected output: {out}");
    assert_eq!(fields[0], 1, "global enum was merged with std::align_val_t");
    Ok(())
}

/// A user alias declared at global scope must win over a library alias of
/// the same unqualified spelling (implicit std lookup is a fallback only).
#[test]
fn global_alias_overrides_implicit_std_alias() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <type_traits>
using true_type = int;
int main() { true_type v = 5; std::printf("%d\n", v); }"#;
    assert_eq!(run(src)?, "5\n");
    Ok(())
}

/// A second library type (`std::nothrow_t`, an empty tag) must also stay
/// distinct from a global type with the same unqualified name.
#[test]
fn std_tag_type_and_global_type_stay_distinct() -> Result<(), String> {
    let src = r#"#include <cstdio>
#include <new>
struct nothrow_t { int x; };
int main() {
    std::printf("%d %d %d\n", (int)sizeof(::nothrow_t), (int)sizeof(std::nothrow_t),
                (int)(sizeof(::nothrow_t) != sizeof(std::nothrow_t)));
}"#;
    let out = run(src)?;
    let fields: Vec<i32> = out
        .split_whitespace()
        .map(|s| s.parse::<i32>().unwrap_or(-1))
        .collect();
    assert_eq!(fields.len(), 3, "unexpected output: {out}");
    assert_eq!(fields[0], 4);
    assert_eq!(
        fields[2], 1,
        "std::nothrow_t was merged with global nothrow_t"
    );
    Ok(())
}
