//! `<cassert>` and `<assert.h>` C++17 conformance tests.

use crate::common::{RepoIncludes, compile_with_provider};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn run_with_stderr(source: &str) -> Result<(i32, String, String), String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    let wasm = compile_with_provider(source, "assert_test.cpp", 256, &includes)
        .map_err(|e| format!("Compilation error: {e}"))?;

    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let wasm_path = std::env::temp_dir().join(format!("cassert_test_{id}_{c}.wasm"));
    fs::write(&wasm_path, &wasm).map_err(|e| e.to_string())?;

    let host_js = root.join("web").join("host.cjs");
    let script = format!(
        r#"
const fs = require("fs");
const {{ createWasmHost }} = require({:?});
const bytes = fs.readFileSync({:?});
const host = createWasmHost({{
    stdin: "",
    onExit: (code) => {{
        process.stdout.write(host.getStdout());
        process.stderr.write(host.getStderr());
        process.exit(code);
    }},
}});
WebAssembly.instantiate(bytes, host.imports).then(({{ instance }}) => {{
    let ret = 0;
    try {{
        ret = instance.exports.main ? instance.exports.main() : instance.exports._start();
    }} catch (e) {{
        process.stdout.write(host.getStdout());
        process.stderr.write(host.getStderr());
        console.error("WASM_TRAP: " + (e.stack || e));
        process.exit(134);
    }}
    process.stdout.write(host.getStdout());
    process.stderr.write(host.getStderr());
    process.exit(ret);
}}).catch((e) => {{
    console.error("WASM_TRAP: " + e.message);
    process.exit(134);
}});
"#,
        host_js.to_string_lossy(),
        wasm_path.to_string_lossy()
    );

    let node = std::env::var("NODE").unwrap_or_else(|_| "node".to_string());
    let output = Command::new(&node).arg("-e").arg(&script).output();
    let _ = fs::remove_file(&wasm_path);
    let output = output.map_err(|e| format!("Failed to spawn {node}: {e}"))?;
    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

#[test]
fn assert_pass_and_void_expr_and_constexpr() -> Result<(), String> {
    let (code, stdout, stderr) = run_with_stderr(
        r#"#include <cassert>
#include <cstdio>

int side_effects = 0;
bool check(bool v) {
    side_effects++;
    return v;
}

constexpr int checked_add(int a, int b) {
    assert(a >= 0 && b >= 0);
    return a + b;
}

int main() {
    assert(true);
    assert(check(true));
    int x = (assert(2 > 1), 42);
    constexpr int sum = checked_add(2, 3);
    std::printf("%d %d %d\n", side_effects, x, sum);
    return 0;
}
"#,
    )?;
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, "1 42 5\n");
    assert_eq!(stderr, "");
    Ok(())
}

#[test]
fn ndebug_suppresses_evaluation() -> Result<(), String> {
    let (code, stdout, stderr) = run_with_stderr(
        r#"#define NDEBUG
#include <cassert>
#include <cstdio>

int side_effects = 0;
bool check(bool v) {
    side_effects++;
    return v;
}

int main() {
    assert(false);
    assert(check(false));
    int x = (assert(0), 42);
    std::printf("%d %d\n", side_effects, x);
    return 0;
}
"#,
    )?;
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, "0 42\n");
    assert_eq!(stderr, "");
    Ok(())
}

#[test]
fn assert_fail_reports_unexpanded_expr_func_file_and_line_to_stderr() -> Result<(), String> {
    let (code, stdout, stderr) = run_with_stderr(
        r#"#include <cassert>
#include <cstdio>
#define MACRO_VAL 0

void helper_fn() {
    assert(MACRO_VAL);
}

int main() {
    std::printf("before\n");
    helper_fn();
    std::printf("after\n");
    return 0;
}
"#,
    )?;
    assert_eq!(code, 134);
    assert_eq!(stdout, "before\n");
    assert!(
        stderr.contains("MACRO_VAL"),
        "expected unexpanded expr in stderr: {stderr}"
    );
    assert!(
        stderr.contains("helper_fn"),
        "expected enclosing function in stderr: {stderr}"
    );
    assert!(
        stderr.contains("assert_test.cpp"),
        "expected filename in stderr: {stderr}"
    );
    assert!(
        stderr.contains("6"),
        "expected line number 6 in stderr: {stderr}"
    );

    let (line_code, _, line_stderr) = run_with_stderr(
        r#"#include <cassert>
int main() {
#line 500 "custom.cpp"
    assert(0);
    return 0;
}
"#,
    )?;
    assert_eq!(line_code, 134);
    assert!(
        line_stderr.contains("custom.cpp"),
        "expected #line file in stderr: {line_stderr}"
    );
    assert!(
        line_stderr.contains("500"),
        "expected #line number in stderr: {line_stderr}"
    );
    Ok(())
}

#[test]
fn ndebug_toggle_and_reinclude_both_directions() -> Result<(), String> {
    let (code_on_to_off, stdout_on_to_off, stderr_on_to_off) = run_with_stderr(
        r#"#define NDEBUG
#include <cassert>
#undef NDEBUG
#include <cassert>
#include <cstdio>

int main() {
    std::printf("start\n");
    assert(false);
    std::printf("end\n");
    return 0;
}
"#,
    )?;
    assert_eq!(code_on_to_off, 134);
    assert_eq!(stdout_on_to_off, "start\n");
    assert!(stderr_on_to_off.contains("false"));
    assert!(stderr_on_to_off.contains("assert_test.cpp"));
    assert!(stderr_on_to_off.contains("9"));

    let (code_off_to_on, stdout_off_to_on, stderr_off_to_on) = run_with_stderr(
        r#"#include <cassert>
#define NDEBUG
#include <cassert>
#include <cstdio>

int main() {
    assert(false);
    std::printf("suppressed\n");
    return 0;
}
"#,
    )?;
    assert_eq!(code_off_to_on, 0, "stderr: {stderr_off_to_on}");
    assert_eq!(stdout_off_to_on, "suppressed\n");
    assert_eq!(stderr_off_to_on, "");
    Ok(())
}

#[test]
fn assert_h_works_and_does_not_define_static_assert_macro() -> Result<(), String> {
    let (code, stdout, stderr) = run_with_stderr(
        r#"#include <assert.h>
#ifdef static_assert
#error static_assert must not be defined as a macro in C++17
#endif
#include <cstdio>

int main() {
    static_assert(true, "keyword works");
    assert(true);
    std::printf("ok\n");
    return 0;
}
"#,
    )?;
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, "ok\n");
    Ok(())
}

#[test]
fn func_has_distinct_static_storage_per_function() -> Result<(), String> {
    let (code, stdout, stderr) = run_with_stderr(
        r#"#include <cassert>
#include <cstdio>

namespace A { const char* f() { return __func__; } }
namespace B { const char* f() { return __func__; } }

const char* ov(int) { return __func__; }
const char* ov(double) { return __func__; }

const char* recur(int n) {
    return n == 0 ? __func__ : recur(n - 1);
}

const char* literal_check() {
    assert(__func__ != "literal_check");
    return __func__;
}

int main() {
    assert(A::f() != B::f());
    assert(ov(1) != ov(1.0));
    assert(recur(0) == recur(2));
    literal_check();
    std::printf("distinct ok\n");
    return 0;
}
"#,
    )?;
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, "distinct ok\n");
    Ok(())
}
