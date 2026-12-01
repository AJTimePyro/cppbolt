//! Regression: default arguments in class member declarations must be
//! evaluated in the class scope.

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
    let wasm_path = std::env::temp_dir().join(format!("defarg_{id}_{c}.wasm"));
    fs::write(&wasm_path, wasm).map_err(|e| e.to_string())?;
    let host_js = root.join("web/host.js");
    let script = format!(
        r#"const fs=require("fs");const {{createWasmHost}}=require({:?});const bytes=fs.readFileSync({:?});const host=createWasmHost({{stdin:"",onExit:(c)=>{{process.exit(c)}}}});WebAssembly.instantiate(bytes,host.imports).then(({{instance}})=>{{try{{if(instance.exports.main)instance.exports.main();}}catch(e){{console.error("WASM_TRAP: "+e.message);process.exit(134);}}process.stdout.write(host.getStdout());}}).catch((e)=>{{console.error(e);process.exit(134);}});"#,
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

#[test]
fn private_static_member_default_arg() -> Result<(), String> {
    let src = r#"#include <cstdio>
struct S {
private:
    static constexpr int kAlign = 16;
public:
    static int f(int a = kAlign) { return a; }
};
int main() { std::printf("%d\n", S::f()); }"#;
    assert_eq!(run(src)?, "16\n");
    Ok(())
}

#[test]
fn public_static_member_default_arg() -> Result<(), String> {
    let src = r#"#include <cstdio>
struct S {
    static constexpr int k = 7;
    static int f(int a = k) { return a; }
};
int main() { std::printf("%d\n", S::f()); }"#;
    assert_eq!(run(src)?, "7\n");
    Ok(())
}

#[test]
fn constructor_default_arg_uses_static_member() -> Result<(), String> {
    let src = r#"#include <cstdio>
struct S {
private:
    static constexpr int k = 3;
public:
    int v;
    S(int a = k) : v(a) {}
};
int main() { std::printf("%d\n", S().v); }"#;
    assert_eq!(run(src)?, "3\n");
    Ok(())
}

#[test]
fn undeclared_default_arg_is_rejected() {
    let src = r#"struct S { static int f(int a = no_such_member); };
int main() { S::f(); }"#;
    assert!(run(src).is_err());
}
