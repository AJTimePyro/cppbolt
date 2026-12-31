# Testing System & Verification Gates

The corpus runner discovers C++ fixtures by feature directory. It needs Node.js, Coreutils (`timeout` and `sha256sum`), and the npm dependencies to build the execution host. Install them before running the corpus from a fresh checkout.

`tests/PASSING.txt` lists the fixtures expected to pass. The runner counts files
before dispatch and compares that count with the number of results.

```sh
npm ci --prefix npm
cargo build --release --bin cppbolt-cli --bin cppbolt-testrunner
target/release/cppbolt-testrunner
```

---

## 1. Test Execution & Exit Codes

The test runner discovers tests by directory:
- **Positive Tests**: Contain `<name>.cpp` and `<name>.expected` files (with optional `<name>.input` providing stdin).
- **Runtime Trap Tests**: Expect a runtime failure (`tests/runtime_trap/`). Timeouts fail the check.
- **Negative Tests**: Compare the first diagnostic line with the first line of `<name>.expected_err` (`tests/negative/`).

The command syntax is:
```sh
cppbolt-testrunner [compiler|ref] [group]
```
With no arguments, the runner uses `target/release/cppbolt-cli` and runs the
full corpus. Pass `ref` to use the host `g++` or add a feature group as the
second argument to limit the run.

The corpus runner, golden checks, native oracle, sanitizer gate, and diagnostic
sweep default to up to four workers per process, capped by the available CPUs.
Set `CPPBOLT_JOBS=1` to run serially. The corpus runner allows 60 seconds per
compile by default. Set `CPPBOLT_COMPILE_TIMEOUT=120s` if the host needs more time.
Individual fixtures whose solo compile time approaches the cap under parallel
contention carry a raised override in the runner (currently
`numeric/numeric_basic` and the five-fixture `unordered_set` cluster
(`unordered_set_allocators`, `unordered_set_fancy_pmr`, `unordered_set_basic`,
`unordered_multiset_basic`, `unordered_set_node_handle`) at 180s, with solo
times recorded in the runner's override table); keep the override list to
fixtures measured near the cap.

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
- `cargo test --test semantics` runs compiler semantics regressions. `cargo test --test stdlib` runs allocator, memory-resource, and vector suites and checks that an unused `<iostream>` stays under its 170KB growth guard (an empty `<iostream>` TU currently emits about 155KB because every global initializer and every registered class's virtual methods are reachability roots). Native sanitizer cases live with the resource they exercise.
- The release profile sets `panic = "abort"` in `Cargo.toml`, and test harnesses need unwinding, so Cargo keeps abort and unwind variants of the library side by side in `target/release`. A cold `cargo test --release --test semantics` has failed while selecting between those variants; running the same command again passes once both variants exist, and the dev profile (`cargo test --test semantics`, no `--release`) sidesteps the selection entirely. A `[profile.test]` panic override does not help here, because `--release` selects the release profile for test targets too. CI does not run the standalone semantics target under `--release`.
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
Use the combined check for a full gate. It reuses each positive fixture's
compile and execution results for corpus and golden validation.

```sh
target/release/cppbolt-testrunner --corpus-check-golden tests/golden.txt
```

`tests/golden.txt` stores separate SHA-256 hashes for emitted Wasm and raw
stdout from positive fixtures that compile, including expected traps. Use
`--check-golden tests/golden.txt` for a golden-only check. For deliberate
emitter changes, use `--golden` with a separate output path and review the
changes before updating the tracked manifest.

### Native Oracle Gate (`--oracle`)
The Rust integration suite runs the oracle with GCC and Clang and requires both.
The oracle uses system headers and compares stdout followed by stderr against
`.expected`. It skips known incompatibilities, including the fancy-pointer
deque and queue fixtures. Each skip entry in the oracle's table carries its
reason (a libstdc++/libc++ divergence, a fixture pinning cppbolt-internal
semantics, or a fixture that does not compile natively at all). A native
compile that times out at the default 10s first attempt (exit 124 from
`timeout`) is retried once at 60s, and a second timeout is reported as a
timeout rather than a compilation error; `CPPBOLT_ORACLE_TIMEOUT` overrides
the retry cap. Use `cppbolt-testrunner --oracle [group]` to rerun the
oracle on demand with the installed compilers.

### Embedded Header Sanitizers

Run `python3 tools/verify_mini_stl_gxx.py` to check selected fixtures against
the embedded headers with GCC, Clang, ASan, and UBSan.

---

## 4. Size & Complexity Census (`cppbolt-census`)

Run `cargo test --test census_fixture` to enforce the limits of 80 lines per
function, five parameters excluding `self`, and 500 lines per file in `src/`.
The fixture tracks three ceilings in `tests/census_fixture.rs`:
`MAX_LONG_FUNCTIONS` is `0` (every function is 80 lines or fewer), while
`MAX_WIDE_FUNCTIONS` (`13`) and `MAX_LONG_FILES` (`45`) act as ratchets.
Exceeding a ceiling fails and prompts a split instead of raising the limit.
Lower a ceiling whenever a split brings its count down.
Use `cargo run --bin cppbolt-census` for a detailed report.
