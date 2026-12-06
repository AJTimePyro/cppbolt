# Getting Started with cppbolt

`cppbolt` is a dependency-free C++ to WebAssembly subset compiler written in Rust. It compiles a defined subset of C++17 directly to WebAssembly bytecode without requiring LLVM, Clang, or Emscripten.

---

## Prerequisites

To build and run `cppbolt`, you will need:
- **Rust Toolchain**: Stable Rust with the 2024 edition (`rustc` and `cargo`).
- **WebAssembly Target** (for browser build): `rustup target add wasm32-unknown-unknown`.
- **Node.js 18 or newer and npm** for the execution host, tests, and browser playground.
- **Coreutils** (`timeout` and `sha256sum`) for the corpus runner.
- **Python 3** (optional, for local HTTP serving of the playground).
- **GCC and Clang** for the native oracle, which compares the corpus against both compilers.

---

## 1. Building the Native Compiler

Clone the repository and build the release binary:

```sh
# Build the native CLI compiler (target/release/cppbolt-cli)
cargo build --release
```

The compiled binary will be placed at `target/release/cppbolt-cli`.

---

## 2. Compiling Your First C++ Program

Create a simple C++ program, for example `hello.cpp`:

```cpp
#include <iostream>

int main() {
    std::cout << "Hello from WebAssembly C++!" << std::endl;
    return 0;
}
```

Compile it to WebAssembly using the CLI:

```sh
target/release/cppbolt-cli hello.cpp -o hello.wasm
```

### Running the WebAssembly Module

The emitted `.wasm` binary imports output, input, and exit functions from `env`. Build the Node.js host and use it to execute the module:

```sh
npm ci --prefix npm
tools/build_web_host.sh
node - hello.wasm <<'JS'
const { readFileSync } = require("node:fs");
const { createWasmHost, isWasmExit } = require("./web/host.cjs");

async function main() {
    const host = createWasmHost();
    const { instance } = await WebAssembly.instantiate(
        readFileSync(process.argv[2]), host.imports,
    );
    try {
        process.exitCode = instance.exports.main() ?? 0;
    } catch (error) {
        if (!isWasmExit(error)) throw error;
        process.exitCode = error.code;
    } finally {
        process.stdout.write(host.getStdout());
        process.stderr.write(host.getStderr());
    }
}

main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
JS
```

Expected output:
```text
Hello from WebAssembly C++!
```

---

## 3. Running the Test Suite

`cppbolt` includes a corpus test runner that verifies output and error diagnostics. The [testing guide](../internals/testing.md#golden-hashes-testsgoldentxt) describes the separate golden hash check:

```sh
# Run the testrunner against the release CLI binary
npm ci --prefix npm
cargo run --bin cppbolt-testrunner -- target/release/cppbolt-cli
```

The test runner will discover all test groups, verify the manifest in `tests/PASSING.txt`, and check that all positive tests match their expected output.

---

## 4. Running the Browser Playground Locally

You can try the compiler directly in the live [Online Playground](https://ajtimepyro.is-a.dev/cppbolt/) without local installation, or build and run it locally:

```sh
npm ci --prefix npm

# 1. Build the compiler as a WebAssembly cdylib
cargo build --release --target wasm32-unknown-unknown --lib

# 2. Assemble the playground assets into site/
tools/build_site.sh

# 3. Serve the site locally
python3 -m http.server --directory site 8000
```

Open `http://localhost:8000/` in your browser.

The playground executes compilation inside a background Web Worker so deep compilations never block the main browser thread. You can write C++ code in the browser editor, click **Run**, and see stdout rendered in real time.

For more details on integrating the compiler into web applications, see [Browser Integration](browser-integration.md).
