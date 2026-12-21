# Testing System & Verification Gates

The corpus runner discovers C++ fixtures by feature directory. It needs Node.js, Coreutils (`timeout` and `sha256sum`), and the npm dependencies to build the execution host. Install them before running the corpus from a fresh checkout.

The expected passing baseline is defined in `tests/PASSING.txt`. To run the test suite and verify current counts:

```sh
cargo build --release
npm ci --prefix npm
cargo build --release --bin cppbolt-cli
cargo run --bin cppbolt-testrunner -- target/release/cppbolt-cli
```

---

## 1. Test Execution & Exit Codes

The test runner discovers tests by directory:
- **Positive Tests**: Contain `<name>.cpp` and `<name>.expected` files (with optional `<name>.input` providing stdin).
- **Runtime Trap Tests**: Assert that execution produces a non-zero WebAssembly `unreachable` trap (`tests/runtime_trap/`).
- **Negative Tests**: Contain `<name>.cpp` and `<name>.expected_err` files, asserting exact diagnostic output (`tests/negative/`).

The command syntax is:
```sh
cppbolt-testrunner [compiler|ref] [group]
```
Each test's compile step has a 60 second budget. Set `CPPBOLT_COMPILE_TIMEOUT` (for example `CPPBOLT_COMPILE_TIMEOUT=120s`) when running on a slower or heavily loaded machine.
The first argument selects the compiler binary (or `ref` to run host `g++`). The optional second argument filters execution to a single feature group.

### The Passing Manifest (`tests/PASSING.txt`)
A failing test that is absent from `tests/PASSING.txt` is treated as an **expected failure** (e.g. planned template and STL container tests): the runner executes it, reports the failure under `Expected failures`, but does not cause the process to exit with an error.

The runner exits `0` if and only if:
1. Every test listed in `tests/PASSING.txt` passes.
2. Every passing test is listed in `tests/PASSING.txt`.
3. Every discovered test executes without unhandled errors.
4. The structural variant gate passes.
5. The independent test manifest matches.

Unexpected test failures or manifest discrepancies exit `1`.

---

## 2. Test Categories

### Main Tests (`tests/<feature>/`)
Contains hand-written and generated tests covering supported C++ features across groups:
- `c_basics`: Fundamental C types, control flow, functions, pointers, preprocessor, and formatted I/O.
- `classes_oop`: Object-oriented language constructs, inheritance hierarchies, member pointers, and move semantics.
- `templates_operators`: Function and class templates, variadics, SFINAE, and operator overloading.
- `stdlib`: Embedded standard library headers (`<vector>`, `<string>`, `<algorithm>`, `<iostream>`, etc.).
- `memory_model`: WebAssembly linear memory layout, stack-heap boundaries, and dynamic allocation.
- `cxx17` and `cxx17_variant`: C++17 features and their structural variants. The dependent-default fixtures cover specialization selection, instantiation identity, and nested templates.
- `negative`: Exact compile-time diagnostic checks (`<name>.expected_err`).
- `runtime_trap`: Unreachable WebAssembly runtime trap assertions.

### Integration & Harness Tests (`tests/**/*.rs`, `tests/node/`)
- Cargo integration tests under `tests/` (`browser_flow.rs`, `ffi_lifecycle.rs`, `wasm_stack_safety.rs`, `nesting.rs`, `census_fixture.rs`, `oracle_gate.rs`, `reproducibility.rs`) verify compiler limits, ABI stability, reproducible output, and repo invariants.
- `cargo test --test exceptions` covers unwind behavior, including bounded heap use when temporary construction throws.
- `cargo test --test semantics` runs compiler semantics regressions. `cargo test --test stdlib` runs allocator, memory-resource, and vector suites and checks that an unused `<iostream>` stays within the Wasm size limit. Native sanitizer cases live with the resource they exercise.
- CI uses `python3 tools/check_module_tree.py` to check that Cargo reaches every Rust source under `src/`.
- Node.js runner scripts and npm package verification tests reside in `tests/node/` (`tests/node/test_npm_*.js`, `tests/node/ffi_lifecycle.js`, `tests/node/wasm_stack_safety.js`).

The npm release workflow checks stream I/O and process exit in both runners. With the npm dependencies installed, run the same tests locally from the repository root.

```sh
cargo build --release --target wasm32-unknown-unknown --lib
npm --prefix npm run build
node tests/node/test_npm_streams.js
node tests/node/test_npm_process_exit.js
```

The stream tests cover shared input, embedded NUL bytes, extraction at EOF, floating-point limits, and separate output channels. The exit tests check output and status in both runners and count `onExit` calls on the synchronous host.

### Anti-Overfitting Variants (`tests/<feature>_variant/`)
A variant with a main counterpart uses the same relative path under the matching `_variant` group. Variants guard against overfitting to specific test inputs. The runner compares those pairs and enforces:
- **Fail**: Sources that are byte-identical or differ only in comments/whitespace fail the gate.
- **Warn**: Sources that differ only in identifier names or numeric literals emit a warning.
- **Pass**: Sources that differ structurally (e.g. using helper functions, loops, or scoped blocks) pass cleanly.

### Cleanroom Independent Tests (`tests/independent/`)
The `tests/independent/` directory currently contains the cleanroom test policy and its hash manifest. Authors of future cases should use the C++17 specification and public compiler documentation without inspecting the implementation or existing corpus cases.
- Expected outputs are generated with `g++ -std=c++17 -O0` and verified with `clang++ -std=c++17 -O0`.
- All files in the directory are cryptographically pinned in `tests/independent/MANIFEST.sha256`. The test runner fails if any file changes or disappears without owner approval.

### Generated Differential Tests
Large parameter matrices (such as `lvalue_matrix.cpp` generated by `tools/generate_lvalue_matrix.py` and `printf_table.cpp` generated by `tools/generate_printf_table.py`) are generated mechanically to exhaustively verify operator and formatting combinations against native compilers.

---

## 3. Golden Baseline & Native Oracle Gates

### Golden Hashes (`tests/golden.txt`)
Before any behavior-preserving refactor, verify the golden baseline:

```sh
cargo run --release --bin cppbolt-testrunner -- --check-golden tests/golden.txt target/release/cppbolt-cli
```

`tests/golden.txt` records separate SHA-256 hashes for the emitted Wasm and stdout. If a refactor deliberately changes the emitted binary, generate a candidate with `--golden` and compare the stdout hashes before updating the manifest. The Node integration tests check stderr and process exit behavior.

### Native Oracle Gate (`--oracle`)
Run the native compiler oracle with

```sh
cargo run --release --bin cppbolt-testrunner -- --oracle
```

The oracle compiles eligible positive fixtures with `g++ -std=c++17 -O0` and `clang++ -std=c++17 -O0` and asserts that native stdout matches the checked-in `.expected` files. The integration test `tests/oracle_gate.rs` runs this check as part of `cargo test`. To test selected cases with the embedded headers and native sanitizers, run `python3 tools/verify_mini_stl_gxx.py`.

A few fixtures exercise behavior the host standard library does not provide, so the oracle reports them as mismatches even though cppbolt compiles and runs them: fancy-pointer `std::deque` and `std::queue` (`deque_fancy_ptr`, `queue_fancy_ptr`) and the C++17 `priority_queue(InputIt, InputIt, Allocator)` deduction guide (`priority_queue_alloc_ctad`), which libstdc++ rejects. Treat those as native-library gaps, not cppbolt regressions.

Under `-nostdinc++`, the embedded `limits.h` resolves through GCC's C `<limits.h>`, so `tools/verify_mini_stl_gxx.py` reports `LLONG_*`/`ULLONG_*` undeclared for `climits_basic` under `g++`; `clang++` passes. This affects the manual native gate only: cppbolt passes both `climits` tests.

---

## 4. Size & Complexity Census (`cppbolt-census`)

To maintain long-term codebase health, `src/bin/cppbolt-census.rs` scans Rust source files and reports function lengths, parameter counts, and file sizes:

```sh
cargo run --release --bin cppbolt-census
```

Verified by `tests/census_fixture.rs`, the project strictly enforces:
- No function may exceed 80 lines.
- No function may accept more than 5 parameters (excluding `self`).
- No source file in `src/` may exceed 500 lines.
