# Preprocessor Internals

The preprocessor is the entry stage of the compilation pipeline, implemented in `src/preprocessor/`. It transforms raw C++ source text into an expanded translation unit while preserving accurate line origin metadata.

---

## 1. Role in the Pipeline

1. **Backslash-Newline Splicing**: Splices lines ending in `\` with subsequent lines prior to tokenization.
2. **Include Directive Processing**: Resolves `#include <...>` / `#include "..."` and `#include_next <...>` / `#include_next "..."` using an `IncludeProvider` abstraction without direct filesystem operations in the core library. `IncludeOrigin` tracks whether each file came from the embedded table, the quoted parent directory, an `-I` directory index, or the working directory so `#include_next` resumes strictly after the current file's slot. A quoted sibling that resolves inside an `-I` directory records that `IncludeDir(idx)` origin to avoid self-inclusion.
3. **Macro Expansion & Undefinition**: Expands object-like and function-like `#define` macros using standard painted-blue hide sets, macro argument expansion, raw token concatenation (`##`), stringification (`#`), and recursive replacement rescanning. Synthesizes `__FILE__` (escaped string literal from the active `#line` override or `include_stack` entry, preserving whitespace) and `__LINE__` (current 1-based logical line number), and reports both as defined in `#ifdef`, `#ifndef`, and `defined(...)`. Supports `#line` with macro expansion, optional filename strings, and range validation (`1..=2147483647`). Removes macro definitions on `#undef`.
4. **Conditional Compilation**: Parses and evaluates constant integer expressions in `#if`, `#elif`, `#ifdef`, `#ifndef`, `#else`, and `#endif` blocks, including `defined(NAME)`, `__has_include(...)`, and `__has_include_next(...)`.
5. **Origin Line Tracking**: Records structured line origin mappings (`PreprocessedSource`) so subsequent compiler errors from included headers accurately report the header file path and original line number.

---

## 2. Key Data Structures

`multiline.rs` buffers function-like macro invocations until the argument list
closes, including nested calls and comments inside arguments. An invocation
left open at EOF produces a diagnostic. Include operands such as
`#include HEADER` expand before lookup. Literal names in quotes or angle
brackets go directly to include resolution.

`condition/has_include.rs` rewrites `__has_include` and `__has_include_next` before macro expansion of the surrounding line. Direct `<...>` and `"..."` operands go straight to resolution; non-delimited `pp-tokens` operands find their closing `)` via `multiline::matching_paren` (which skips comments and quoted literals through `macros::advance_quoted_literal`) and expand the inner text first. Unclosed delimiters, missing `)`, empty header names, and malformed macro expansions return a compile error.

`condition/eval.rs` evaluates `#if` and `#elif` with signed and unsigned 64-bit
values, corresponding to `intmax_t` and `uintmax_t`. Mixed operands follow the
usual arithmetic conversions, and an unsigned right shift is logical.

- `Preprocessor`: The main preprocessor driver holding macro symbol tables, active condition stacks, the include stack (used for cycle and depth checks), and the current `IncludeProvider`.
- `PreprocessedSource`: Output struct holding the expanded source string (`.text`) and the line origin metadata table (`.origins: Vec<LineOrigin>`).
- `LineOrigin`: Represents the origin of a preprocessed line, mapping each output line back to its original file and line number.
- `MacroDef`: Stores macro definitions:
  ```rust
  pub(in crate::preprocessor) enum MacroDef {
      Object(String),
      Function { params: Vec<String>, body: String },
  }
  ```
- `HideSet`: Set of macro names currently disabled during expansion to prevent infinite mutual recursion (standard C++ "painted-blue" algorithm).

---

## 3. Error Handling

The preprocessor returns `Result<PreprocessedSource, CompileError>`:
- **Include Cycles**: Detected by tracking active file paths on the include stack; returns `include cycle detected: '<path>'` (`tests/negative/include_cycle.cpp`).
- **Include Depth Exhaustion**: Enforces a strict limit of 128 nested include files to prevent call stack overflow.
- **Unclosed Conditionals**: Unterminated `#if` blocks at EOF trigger `Unterminated #if/#ifdef/#ifndef block at EOF`.
- **Stray Conditionals**: `#endif without #if` or `#else without #if`.
- **Diagnostic Directives**: `#error <msg>` immediately stops preprocessing with an error diagnostic; `#warning <msg>` emits a diagnostic to stderr without halting compilation.

---

## 4. Real Input & Output Example

Taken from `tests/c_basics/preprocessor/macro_rescan.cpp` and `tests/c_basics/preprocessor/preprocessor_macros.cpp`:

### Input C++ Source
```cpp
#define STRINGIFY(x) #x
#define CONCAT(a, b) a ## b

#define VALUE 42
#define GET_VAL() VALUE

int CONCAT(test_, var) = GET_VAL();
const char* name = STRINGIFY(CONCAT(hello, world));
```

### Preprocessed Output
```cpp
int test_var = 42;
const char* name = "CONCAT(hello, world)";
```

The preprocessed text is emitted alongside line origin tables so any subsequent syntax or semantic error within `test_var` points to line 7 of the source file.
