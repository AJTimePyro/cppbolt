//! The browser flow: the WebAssembly build of the compiler compiles a
//! program, and the JavaScript host shim runs the result.
//!
//! The playground of `web/playground.html` uses exactly this sequence, so
//! the test keeps the flow of a browser host working.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The script that compiles a source and runs the result.
const BROWSER_FLOW: &str = r#"
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

async function main() {
    const [, , root, compilerPath, sourcePath] = process.argv;
    const compiler = fs.readFileSync(compilerPath);
    const source = fs.readFileSync(sourcePath, "utf8");
    let message;
    let loads = 0;
    const context = vm.createContext({
        WebAssembly, TextDecoder, TextEncoder, performance,
        fetch: () => {
            loads++;
            return new Response(compiler, { headers: { "Content-Type": "application/wasm" } });
        },
    });
    context.self = context;
    context.postMessage = (reply, transfer) => {
        message = structuredClone(reply, { transfer });
    };
    for (const script of ["host.js", "playground-worker.bundle.js"]) {
        vm.runInContext(fs.readFileSync(path.join(root, "web", script), "utf8"), context);
    }
    const url = "cppbolt.wasm";
    await context.onmessage({ data: { id: 1, url, source: "int main( {" } });
    assert.equal(message.id, 1);
    assert.equal(message.ok, false);
    assert.match(message.diagnostic, /.+/);

    await context.onmessage({ data: { id: 2, url, source } });
    assert.equal(message.id, 2);
    assert.equal(message.ok, true, message.diagnostic);
    assert.equal(message.loadMs, null);
    assert.equal(loads, 1);

    const module = message.bytes;
    const { createWasmHost } = context.CppBoltHost;
    const host = createWasmHost({
        stdin: "",
        onExit: (code) => {
            process.stdout.write(host.getStdout());
            process.exit(code);
        },
    });
    const program = await WebAssembly.instantiate(module, host.imports);
    let code = 0;
    try {
        if (program.instance.exports.main) {
            code = program.instance.exports.main();
        } else if (program.instance.exports._start) {
            code = program.instance.exports._start();
        }
    } catch (error) {
        console.error("WASM_TRAP: " + error.message);
        process.exit(134);
    }
    process.stdout.write(host.getStdout());
    if (code) {
        process.exit(code);
    }
}

main().catch((error) => {
    console.error(error);
    process.exit(1);
});
"#;

/// The program the flow compiles and runs.
const PROGRAM: &str = r#"#include <cstdio>
#include <string>

struct Point {
    int x;
    int y;
    Point(int a, int b) : x(a), y(b) {
        std::printf("Point(%d, %d)\n", x, y);
    }
};

struct Base {
    virtual ~Base() {}
    virtual int value() { return 1; }
};
struct Other {
    virtual ~Other() {}
    virtual int value() { return 2; }
};
struct Derived : Base, Other {
    int value() override { return 9; }
};

int main() {
    Point p(3, 4);
    std::string text = "hello";
    std::printf("%s %d\n", text.c_str(), p.x + p.y);
    Derived d{};
    Base* b = &d;
    Other* o = &d;
    int (Other::* pm)() = &Other::value;
    std::printf("virtual %d %d %d\n", b->value(), o->value(), (d.*pm)());
    return 0;
}
"#;

/// Builds the WebAssembly build of the compiler and returns its path.
fn wasm_compiler(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let isolated = root.join("target/abi-wasm");
    let wasm = isolated.join("wasm32-unknown-unknown/release/cppbolt.wasm");
    if wasm.exists() {
        return Ok(wasm);
    }
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let status = Command::new(cargo)
        .args([
            "build",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--lib",
        ])
        .current_dir(root)
        .env("CARGO_TARGET_DIR", &isolated)
        .status()?;
    if !status.success() {
        return Err("cannot build the WebAssembly compiler".into());
    }
    if !wasm.exists() {
        return Err(format!("the WebAssembly compiler is missing at {}", wasm.display()).into());
    }
    Ok(wasm)
}

/// Generates the playground scripts when they are missing.
fn ensure_playground_scripts(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let scripts_exist = || {
        ["web/host.js", "web/playground-worker.bundle.js"]
            .iter()
            .all(|script| root.join(script).exists())
    };
    if scripts_exist() {
        return Ok(());
    }
    let status = Command::new("bash")
        .arg(root.join("tools/build_web_host.sh"))
        .current_dir(root)
        .status()?;
    if !status.success() || !scripts_exist() {
        return Err("cannot bundle playground scripts; run `npm ci --prefix npm` first".into());
    }
    Ok(())
}

#[test]
fn a_browser_host_compiles_and_runs_a_program() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    ensure_playground_scripts(&root)?;
    let wasm = wasm_compiler(&root)?;
    let node = std::env::var("NODE").unwrap_or_else(|_| "node".to_string());
    let work = root.join("target/browser-flow");
    std::fs::create_dir_all(&work)?;
    let script = work.join("flow.js");
    let source = work.join("program.cpp");
    std::fs::write(&script, BROWSER_FLOW)?;
    std::fs::write(&source, PROGRAM)?;

    let output = Command::new(node)
        .arg(&script)
        .arg(&root)
        .arg(&wasm)
        .arg(&source)
        .output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "the browser flow failed\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert_eq!(stdout, "Point(3, 4)\nhello 7\nvirtual 9 9 9\n");
    Ok(())
}
