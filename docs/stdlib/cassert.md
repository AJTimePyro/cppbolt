# `<cassert>` and `<assert.h>`

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Header: `libcxx/include/cassert`
- License: Apache License v2.0 with LLVM Exceptions.

## Supported functionality

- `assert(expr)` expands to a `void` expression. It evaluates `expr` once when `NDEBUG` is undefined and skips evaluation when `NDEBUG` is defined.
- Both `stdlib/cassert` and `stdlib/assert.h` have no include guard and run `#undef assert` before redefining `assert`. Re-including either header after toggling `NDEBUG` updates `assert` in both directions.
- Failing assertions call `__cppbolt_assert_fail(#expr, __FILE__, __LINE__)` in `stdlib/compat/runtime/runtime.h`. On wasm, it writes `Assertion failed: <expr>, file <file>, line <line>\n` to stderr through `print_int(byte, 0, 0, 0, 0)` and exits with code 134.
- `#expr` is stringized without pre-expanding macro arguments, matching `[cpp.stringize]`.
- Passing `assert(expr)` calls work inside `constexpr` functions.
- `stdlib/assert.h` delegates to `<cassert>` and does not define `static_assert` as a macro in C++17.

Integration tests live in `tests/stdlib/cassert.rs`.

## Divergences from C++17 N4659 / ISO C 7.2.1.1

- `__func__` is not implemented in the compiler, so failure messages omit the enclosing function name.
- `#line` directives are ignored by the preprocessor, so `__FILE__` and `__LINE__` report physical source locations only.
- On wasm, stderr output writes bytes directly via `print_int(byte, 0, 0, 0, 0)` instead of `fprintf(stderr, ...)`. On native (non-wasm) builds, `__cppbolt_assert_fail` uses `printf` because `runtime.h` does not declare `stderr` or `fprintf`.
- No host `<assert.h>` exists on wasm, so `stdlib/cassert` spells the macro directly and `stdlib/assert.h` delegates to it.
