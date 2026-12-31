# CPPBolt

A dependency-free C++ to WebAssembly subset compiler written in Rust.

`cppbolt` compiles a defined subset of C++17 directly into WebAssembly (`.wasm`) binaries without relying on LLVM, Emscripten, or external native toolchains. It is built to run both natively as a CLI and in the browser (via a WebAssembly build of the compiler itself and a minimal JavaScript host runtime).

`cppbolt` implements a C++17 subset including classes, templates, variadic templates, SFINAE, two-phase lookup with ADL, move semantics, `<algorithm>`, `<numeric>`, `<execution>`, `<type_traits>`, `<cstring>`, `<cassert>`, standard containers (`std::vector`, `std::deque`, `std::queue`, `std::stack`, `std::map`, `std::set`, `std::unordered_map`, `std::unordered_multimap`, `std::unordered_set`, `std::unordered_multiset`, `std::bitset`, `std::array`, `std::tuple`), exception handling (`try`/`catch`/`throw`) via WebAssembly `try_table` unwinding, virtual inheritance, and RTTI (`typeid`, `dynamic_cast`) via generated side-table records (see [ADR 0017](docs/adr/0017-rtti-side-table.md)).

---

## npm Package

Install the published package with npm:

```sh
npm install cppbolt
```

In Node.js, create a compiler and compile C++17 source into a WebAssembly
module:

```js
import { createCompiler } from "cppbolt";

const compiler = await createCompiler();
const wasm = compiler.compile(`
    #include <iostream>
    int main() {
        std::cout << "cppbolt says hello!" << std::endl;
        return 0;
    }
`);
```

To compile and run a program in one call:

```js
import { createCompiler, compileAndRun } from "cppbolt";

const compiler = await createCompiler();
const { stdout, exitCode } = await compileAndRun(
  compiler,
  `
    #include <iostream>
    int main() {
        std::cout << "cppbolt says hello!" << std::endl;
        return 0;
    }
`,
);

console.log(stdout);
console.log(exitCode);
```

Both runners return `stdout` and `stderr` separately. The isolated worker runner also accepts a timeout, cancellation, stdin, and streaming output callbacks.

```js
import { createCompiler, compileAndRunAsync } from "cppbolt";

const compiler = await createCompiler();
const { stdout, exitCode } = await compileAndRunAsync(
  compiler,
  `
    #include <iostream>
    int main() {
        int x;
        std::cin >> x;
        std::cout << "Value: " << x * 2 << std::endl;
        return 0;
    }
`,
  {
    stdin: "21\n",
    timeoutMs: 2000,
    onStdout: (chunk) => console.log("chunk:", chunk),
  },
);
```

Browser bundlers resolve the same `import { createCompiler } from "cppbolt"`
to the browser ES module build, with the wasm binary loaded relative to that
module. Native browser modules should import `dist/index.browser.mjs` directly
(or through an import map).

For a classic CDN script, the build exposes the global `CppBolt`:

```html
<script src="https://cdn.jsdelivr.net/npm/cppbolt@1.0.1/dist/cppbolt.browser.js"></script>
<script>
  (async () => {
    const compiler = await CppBolt.createCompiler();
    const { stdout, exitCode } = await CppBolt.compileAndRun(compiler, `
      #include <iostream>
      int main() {
          std::cout << "cppbolt says hello!" << std::endl;
          return 0;
      }
    `,
    );
    console.log(stdout, exitCode);
  })();
</script>
```

See [`npm/README.md`](npm/README.md) for the complete package API, host runtime
options, and WebAssembly ABI details.

---

## Quick Demo

### 1. Build and Run Natively

The corpus runner uses Node.js 18 or newer and the Coreutils commands `timeout` and `sha256sum`. Build the compiler and run the corpus:

```sh
# Install the JavaScript toolchain once (used to generate the host runtime)
npm ci --prefix npm

# Build the native CLI compiler (target/release/cppbolt-cli)
cargo build --release

# Run the testrunner against the compiled CLI
cargo run --bin cppbolt-testrunner -- target/release/cppbolt-cli
```

Compile a simple C++ program to WebAssembly:

```sh
echo '
#include <iostream>

int main() {
    std::cout << "Hello from WebAssembly C++!" << std::endl;
    return 0;
}
' > hello.cpp

target/release/cppbolt-cli hello.cpp -o hello.wasm
```

### 2. Try in the Browser (Playground)

You can try the compiler directly in your browser:

- **Live Online Playground**: [https://ajtimepyro.is-a.dev/cppbolt/](https://ajtimepyro.is-a.dev/cppbolt/)
- **Online Documentation**: [https://ajtimepyro.is-a.dev/cppbolt/book/](https://ajtimepyro.is-a.dev/cppbolt/book/)

To build and run the playground locally:

```sh
npm ci --prefix npm

# Build the compiler library for WebAssembly
cargo build --release --target wasm32-unknown-unknown --lib

# Assemble the browser playground assets
tools/build_site.sh

# Serve locally
python3 -m http.server --directory site 8000
# Open http://localhost:8000 in your browser
```

The playground compiles C++ in a Web Worker. `tools/build_site.sh` bundles the worker and the [execution host](npm/src/host.ts) into `site/`. The same build generates `web/host.cjs` for the Node.js test runner.

---

## Documentation

Comprehensive project documentation is published via mdBook at [https://ajtimepyro.is-a.dev/cppbolt/book/](https://ajtimepyro.is-a.dev/cppbolt/book/):

- **[Getting Started](docs/book/user/getting-started.md)**: Guide to installing, building, and using the compiler.
- **[Supported C++ Subset](docs/book/user/supported-cpp.md)**: Feature matrix with test links and known limitations.
- **[Browser Integration](docs/book/user/browser-integration.md)**: WebAssembly C ABI, host JavaScript runtime, and worker architecture.
- **[Diagnostics & Errors](docs/book/user/errors.md)**: Compiler diagnostics catalog with real trigger examples.
- **[Compiler Architecture](docs/book/internals/architecture.md)**: Pipeline architecture, stages, and data flows.
- **[Stage Internals](docs/book/internals/lexer.md)**: Reference documentation for the [Preprocessor](docs/book/internals/preprocessor.md), [Lexer](docs/book/internals/lexer.md), [Parser & AST](docs/book/internals/parser-and-ast.md), [Semantic Analysis](docs/book/internals/semantic-analysis.md), [WASM Codegen](docs/book/internals/wasm-codegen.md), and [Runtime](docs/book/internals/runtime.md).
- **[Testing System](docs/book/internals/testing.md)**: Test runner, golden baseline, variant tests, and native compiler oracle.
- **[Architecture Decision Records (ADRs)](docs/adr/template.md)**: Accepted architectural and ABI decisions.
- **[Contributing Guide](docs/contributing.md)**: How to contribute, verify changes, and add language features.
- **[Development Log](docs/devlog.md)**: Ongoing development notes.

---

## Project Structure

| Path                                                             | Responsibility                                                                                  |
| ---------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| [`src/lib.rs`](src/lib.rs)                                       | Core compiler pipeline (`preprocessor -> lexer -> parser -> sema -> codegen`)                   |
| [`src/main.rs`](src/main.rs)                                     | Native CLI front end (`cppbolt-cli`) with filesystem include resolution                         |
| [`src/ffi.rs`](src/ffi.rs)                                       | WebAssembly C ABI entry points for embedding in browser or Node.js                              |
| [`src/bin/cppbolt-testrunner.rs`](src/bin/cppbolt-testrunner.rs) | Corpus test runner, golden baseline verification, and native oracle gates                       |
| [`src/bin/cppbolt-census.rs`](src/bin/cppbolt-census.rs)         | Code-quality scanner enforcing function length and parameter limits                             |
| [`stdlib/`](stdlib/)                                             | Embedded standard library C++ headers (`<iostream>`, `<string>`, `<cstdio>`, etc.)              |
| [`web/`](web/)                                                   | Browser playground HTML and worker script; the host runtime is generated from `npm/src/host.ts` |
| [`tests/`](tests/)                                               | Compiler test suite (positive tests, negative error tests, runtime traps, variants)             |
| [`docs/`](docs/)                                                 | mdBook documentation, ADRs, contributing guide, and devlog                                      |

## Development Status

cppbolt is still under active development. You may encounter bugs, unexpected behavior, or unsupported cases. If something doesn't work as expected, please [open an issue](../../issues) with a reproduction example.

## Support

If you find cppbolt interesting or useful and want to support my work, consider [sponsoring me](YOUR_GITHUB_SPONSORS_URL).

If you can't sponsor, that's completely fine! A ⭐ on this repository is equally appreciated. Have suggestions or ideas? Feel free to [open an issue](../../issues).

## License

cppbolt is licensed under the [Apache License 2.0](LICENSE).
