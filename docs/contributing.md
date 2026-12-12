# Contributing Guide

Thank you for contributing to `cppbolt`! This document outlines development workflows, code standards, how to add a language feature end-to-end, and the required pull request checklist.

---

## 1. Development Environment & Build

Building the project requires a standard Rust toolchain (2024 edition).

```sh
# Build the native CLI compiler (target/release/cppbolt-cli)
cargo build --release

# Run Rust unit and integration tests
cargo test --all-targets

# Run formatting and linting gates
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

---

## 2. Running Tests & the Compiler

### Running the Corpus Runner
Use `cppbolt-testrunner` to run the positive, diagnostic, and runtime trap fixtures. Install the npm dependencies so the runner can build the execution host.

```sh
npm ci --prefix npm

# Run all discovered test groups
cargo run --bin cppbolt-testrunner -- target/release/cppbolt-cli

# Run a specific feature group (e.g. c_basics)
cargo run --bin cppbolt-testrunner -- target/release/cppbolt-cli c_basics
```

For full details on the test categories (variants, independent tests, golden hashes, native oracle gates, and census metrics), see the dedicated [Testing System Guide](https://github.com/AJTimePyro/cppbolt/blob/main/docs/book/internals/testing.md).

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

---

## 3. Adding a New Language Feature End-to-End

When adding a new C++ language feature or expression form to `cppbolt`, modifications typically flow through each stage of the compiler pipeline:

1. **Tokens (`src/lexer/`)**:
   - If the feature introduces new keywords or operators, add variants to `src/lexer/token.rs` and update lexer scanning in `src/lexer/mod.rs`.
2. **Abstract Syntax Tree (`src/ast/`)**:
   - Define the node in the relevant part of `src/ast/`. Record its source position for diagnostics.
3. **Parser (`src/parser/`)**:
   - Add grammar rules under `src/parser/`. Expressions, statements, declarations, classes, templates, and types each have their own directory.
   - If lifting a restriction on a previously unsupported feature, update `src/parser/unsupported.rs`.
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
- **Function and File Size Limits**: Enforced by `src/bin/cppbolt-census.rs` and verified by `tests/census_fixture.rs`:
  - No function may exceed 80 lines.
  - No function may take more than 5 parameters (excluding `self`).
  - No file in `src/` may exceed 500 lines.
- **Module Tree Reachability**: Run `python3 tools/check_module_tree.py` to check that Cargo reaches every Rust source file under `src/`.
- **Deterministic Compiler Maps**: Import `crate::collections::{HashMap, HashSet}` instead of the `std` types. They use a fixed-seed hasher, so iteration order cannot leak into the emitted Wasm. Clippy's `disallowed_types` lint (configured in `clippy.toml`) enforces this in CI, and `tests/reproducibility.rs` compiles fixtures repeatedly and compares the bytes.
- **Preserve Documentation Integrity**: Comments should document invariants, ABI decisions, and memory models, rather than narrating line-by-line changes.

---

## 5. Pull Request Checklist

Before submitting a pull request, ensure all of the following items are complete:

- [ ] **Tests Pass**: `cargo test --all-targets` exits 0.
- [ ] **Corpus Runner Passes**: `cargo run --bin cppbolt-testrunner -- target/release/cppbolt-cli` reports 0 unexpected failures and 0 manifest violations.
- [ ] **Code Quality Gates Pass**:
  - `cargo fmt --all -- --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo run --release --bin cppbolt-census` reports 0 violations.
- [ ] **Feature Matrix Updated**: New features or changed statuses are reflected in [Supported C++](https://github.com/AJTimePyro/cppbolt/blob/main/docs/book/user/supported-cpp.md) with links to test files.
- [ ] **Documentation Updated**: Relevant mdBook chapters or doc comments (`///`, `//!`) updated.
- [ ] **ADR Created (if applicable)**: An Architecture Decision Record was added to [`docs/adr/`](adr/template.md) if an architectural, memory model, or ABI decision was made.
