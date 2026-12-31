# `<cassert>` and `<assert.h>`

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Header: `libcxx/include/cassert`
- License: Apache License v2.0 with LLVM Exceptions.

## Supported functionality

- `assert(expr)` expands to a `void` expression. It evaluates `expr` once when `NDEBUG` is undefined and skips evaluation when `NDEBUG` is defined.
- Both `stdlib/cassert` and `stdlib/assert.h` have no include guard and run `#undef assert` before redefining `assert`. Re-including either header after toggling `NDEBUG` updates `assert` in both directions.
- Failing assertions call `__cppbolt_assert_fail(#expr, __FILE__, __LINE__, __func__)` in `stdlib/compat/runtime/runtime.h`. It writes `Assertion failed: <expr>, function <func>, file <file>, line <line>\n` to stderr and aborts (exit code 134 on wasm via `__cppbolt_exit_immediately(134)`, `abort()` on native).
- `#expr` is stringized without pre-expanding macro arguments, matching `[cpp.stringize]`.
- `__FILE__` and `__LINE__` follow `#line` directives and `#include` nesting.
- `__func__` resolves to the enclosing function name (`const char[N+1]`) in free functions, member functions, and lambdas.
- Passing `assert(expr)` calls work inside `constexpr` functions.
- `stdlib/assert.h` delegates to `<cassert>` and does not define `static_assert` as a macro in C++17.

Integration tests live in `tests/stdlib/cassert.rs`.

## Implementation notes

- On wasm, stderr output writes bytes directly via `print_int(byte, 0, 0, 0, 0)` (the same channel used by `stdlib/cstdio`). On native builds, `__cppbolt_assert_fail` writes via `fprintf(stderr, ...)`.
- `Sema::resolve_identifier` lowers `__func__` to `Expr::FuncName { owner, name }`, keyed by the enclosing function's signature and source location. Codegen emits one non-interned static char array per function in `Codegen::func_name_table`, so `__func__` has distinct addresses across distinct functions (including overloads and same-named functions in different namespaces) and is distinct from matching string literals.
