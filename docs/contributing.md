# Contributing Guide

## 1. Build requirements

Use a Rust toolchain that supports edition 2024. Corpus checks also need Node.js
and Coreutils (`timeout` and `sha256sum`).

---

## 2. Running Tests & the Compiler

### Focused checks

Install the npm dependencies so the corpus runner can build the execution host.
Build the CLI with the `fast` profile for local iteration and pass its path to
the runner.

```sh
npm ci --prefix npm
cargo build --profile fast --bin cppbolt-cli
cargo run --bin cppbolt-testrunner -- target/fast/cppbolt-cli c_basics
cargo test --test census_fixture
```

### Full verification

Install GCC and Clang for the native checks. The first command includes the
native oracle. The second runs the corpus diagnostic sweep with optimization,
debug assertions, and overflow checks.

```sh
cargo test --all-targets -- --skip every_corpus_diagnostic_names_a_real_position
cargo test --profile diagnostics --test diagnostic_positions every_corpus_diagnostic_names_a_real_position
cargo build --release --bin cppbolt-cli --bin cppbolt-testrunner
target/release/cppbolt-testrunner --corpus-check-golden tests/golden.txt
python3 tools/verify_mini_stl_gxx.py
```

Run these commands in sequence on shared machines. See the
[testing guide](https://github.com/AJTimePyro/cppbolt/blob/main/docs/book/internals/testing.md)
for worker settings and golden manifest commands.

### Compiling and Running a Sample
Compile a C++ source file using the native CLI:

```sh
# Compile C++ source to a WebAssembly binary
cargo run --release --bin cppbolt-cli -- path/to/sample.cpp -o output.wasm
```

Run the Node.js smoke test for the WebAssembly build of the compiler:

```sh
cargo build --release --target wasm32-unknown-unknown --lib
node tests/node/test_wasm_compiler.js
```

Or test it in the browser playground:

```sh
npm ci --prefix npm
cargo build --release --target wasm32-unknown-unknown --lib
tools/build_site.sh
python3 -m http.server --directory site 8000
```

### Benchmarking the hosted compiler

Save the baseline and candidate release `cppbolt.wasm` files before comparing
them. Run the benchmark on an idle machine.

```sh
node tools/bench_compiler.cjs baseline.wasm candidate.wasm
```

The script reports raw and gzip compiler sizes, warm compile time, and Wasm
linear memory capacity. A difference in emitted bytes fails the comparison.

---

## 3. Adding a New Language Feature End-to-End

When adding a new C++ language feature or expression form to `cppbolt`, modifications typically flow through each stage of the compiler pipeline:

1. **Tokens (`src/lexer/`)**:
   - If the feature introduces new keywords or operators, add variants to `src/lexer/token.rs` and update lexer scanning in `src/lexer/mod.rs`.
2. **Abstract Syntax Tree (`src/ast/`)**:
   - Define the node in the relevant part of `src/ast/`. Record its source position for diagnostics.
3. **Parser (`src/parser/`)**:
   - Add grammar rules under `src/parser/`. Expressions, statements, declarations, classes, templates, and types each have their own directory.
   - Track nesting limits using `self.depth` (`src/depth.rs`) to prevent stack overflow on pathological inputs.
4. **Semantic Analysis (`src/sema/`)**:
   - Add type checking under `src/sema/expressions/` or `src/sema/statements/`. For name lookup, see `src/sema/symbols/lookup.rs` and `src/sema/classes/member_lookup.rs`. Initialization and conversion rules live under `src/sema/initialization/`.
   - Synthesize necessary implicit copy/default constructors or record layouts.
5. **Code Generation (`src/codegen/`)**:
   - Lower the typed AST node in the relevant `src/codegen/` module. Start with `expressions/emit.rs` or `statements/emit.rs` to find the lowering path for a node.
   - Respect stack frame conventions in `src/codegen/functions/frame.rs` and memory layout rules in `src/runtime/memory_layout.rs`.
6. **Corpus Tests (`tests/`)**:
   - Add positive test cases (`.cpp` and `.expected`) in `tests/<feature_group>/`.
   - Add corresponding anti-overfitting structural tests in `tests/<feature_group>_variant/`.
   - If rejecting invalid syntax, add a negative test (`.cpp` and `.expected_err`) in `tests/negative/`.
   - Update `tests/PASSING.txt` and regenerate golden hashes if expected changes are approved:
     ```sh
     cargo run --release --bin cppbolt-testrunner -- --golden tests/golden.txt target/release/cppbolt-cli
     ```

---

## 4. Code Standards & Repository Rules

- **No Compiler Logic Modifications Without Tests**: Every supported behavior must have a positive corpus test. Every unsupported construct must produce a clean diagnostic, not a crash or panic.
- **Panic-Free Policy**: Never use `unwrap()`, `expect()`, or `panic!()` on code paths that can process user input. Use `Result<T, CompileError>`.
- The [census test](https://github.com/AJTimePyro/cppbolt/blob/main/docs/book/internals/testing.md#4-size--complexity-census-cppbolt-census)
  enforces file, function, and parameter limits.
- **Module Tree Reachability**: Run `python3 tools/check_module_tree.py` to check that Cargo reaches every Rust source file under `src/`.
- **Deterministic Compiler Maps**: Import `crate::collections::{HashMap, HashSet}` instead of the `std` types. They use a fixed-seed hasher, so iteration order cannot leak into the emitted Wasm. Clippy's `disallowed_types` lint (configured in `clippy.toml`) enforces this in CI, and `tests/reproducibility.rs` compiles fixtures repeatedly and compares the bytes.
- **Preserve Documentation Integrity**: Comments should document invariants, ABI decisions, and memory models, rather than narrating line-by-line changes.

---

## 5. Pull Request Checklist

Before submitting a pull request, ensure all of the following items are complete:

- [ ] All commands in [Full verification](#full-verification) pass.
- [ ] **Code Quality Gates Pass**:
  - `cargo fmt --all -- --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `python3 tools/check_module_tree.py`
- [ ] **Feature Matrix Updated**: New features or changed statuses are reflected in [Supported C++](https://github.com/AJTimePyro/cppbolt/blob/main/docs/book/user/supported-cpp.md) with links to test files.
- [ ] **Documentation Updated**: Relevant mdBook chapters or doc comments (`///`, `//!`) updated.
- [ ] **ADR Created (if applicable)**: An Architecture Decision Record was added to [`docs/adr/`](adr/template.md) if an architectural, memory model, or ABI decision was made.
