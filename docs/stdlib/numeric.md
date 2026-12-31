# `<numeric>`

## Upstream source

- Tag: `llvmorg-23.1.5` (LLVM libc++ 23.1.5)
- Headers: `libcxx/include/numeric`, the 12 non-PSTL C++17 headers under `libcxx/include/__numeric/` (`accumulate.h`, `adjacent_difference.h`, `exclusive_scan.h`, `gcd_lcm.h`, `inclusive_scan.h`, `inner_product.h`, `iota.h`, `partial_sum.h`, `reduce.h`, `transform_exclusive_scan.h`, `transform_inclusive_scan.h`, `transform_reduce.h`), and `libcxx/include/__numeric/pstl.h`.
- License: Apache License v2.0 with LLVM Exceptions (`SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`), retained in `stdlib/numeric`.

## Supported surface

31 C++17 function templates in `namespace std` (25 non-`ExecutionPolicy` overloads plus 6 upstream `ExecutionPolicy` overloads from `__numeric/pstl.h`), and `__cpp_lib_gcd_lcm` defined to `201606L`:

- Reductions and products: `accumulate` (2), `inner_product` (2), `reduce` (3 non-EP + 3 EP), `transform_reduce` (3 non-EP + 3 EP).
- Prefix and scan operations: `partial_sum` (2), `adjacent_difference` (2), `exclusive_scan` (2), `inclusive_scan` (3), `transform_exclusive_scan` (1), `transform_inclusive_scan` (2).
- Generation and integer arithmetic: `iota` (1), `constexpr gcd` (1), `constexpr lcm` (1).

## Integration approach and adaptations

- `stdlib/numeric` keeps the C++17 surface in a single embedded header (guard `_LIBCPP_NUMERIC`) instead of splitting into 12 files, registered in `src/preprocessor/include.rs` and included from `stdlib/bits/stdc++.h`. It includes `<execution>` for the policy trait constraints.
- The 6 `ExecutionPolicy` overloads (`reduce` and `transform_reduce`) constrain `_ExecutionPolicy` with `enable_if_t<is_execution_policy_v<remove_cv_t<remove_reference_t<_ExecutionPolicy>>>, int> = 0` and forward sequentially to the non-EP overloads. See [`<execution>`](execution.md).
- `gcd` calls `std::__countr_zero` from `stdlib/detail/bit/countr.h`, which dispatches to `__builtin_ctzg(__t, __digits)` under `__CPP_WASM__` or when `__has_builtin(__builtin_ctzg)` holds, and keeps a pure `constexpr` loop otherwise. cppbolt implements `__builtin_ctzg` in semantic analysis (`src/sema/expressions/calls/builtins.rs`), constexpr evaluation (`src/sema/constexpr/eval.rs`), and WebAssembly codegen (`src/codegen/calls/emit.rs`), emitting `i32.ctz` (`0x68`) and `i64.ctz` (`0x7A`) from `src/wasm/opcodes.rs`.
- `lcm` checks multiplication overflow with `__builtin_mul_overflow(__val1, __val2, std::addressof(__res))`, implemented across sema, constexpr evaluation, and WebAssembly codegen. `_LIBCPP_ASSERT_ARGUMENT_WITHIN_DOMAIN` expands to `((void)0)` in `stdlib/compat/compiler/compiler.h` when hardening is disabled.
- The 5-argument `transform_inclusive_scan` overload (without `init`) initializes its accumulator with `auto __init = __u(*__first);` rather than `iterator_traits<_InputIterator>::value_type`, matching `g++ -std=c++17` and avoiding LLVM #60143 (partial `P0452R1`) truncation when `unary_op` returns a different type.
- Assignment expressions preserve the selected `operator=` return type in semantic analysis and codegen (`src/sema/expressions/assignment.rs`, `src/codegen/expressions/types.rs`), so destination types with `void operator=` (such as upstream `adjacent_difference.pass.cpp`) compile without emitting a stray WebAssembly `drop` and reject chained assignment.
- Global `constexpr` variables and non-type template arguments initialized from `constexpr` function template calls (such as `constexpr auto g = std::gcd(12, 18);` and `S<std::gcd(12L, 18L)>`) now fold using disposable sema probes (`src/sema/constexpr/globals.rs`, `src/sema/declarations/program.rs`, `src/sema/templates/non_type/evaluate.rs`), and hard trait `static assertion failed` errors propagate when folding `static const` members (`src/sema/constexpr/globals.rs`, `src/sema/declarations/program.rs`, `src/sema/templates/classes/methods.rs`).

## Known limitations

- The 8 scan `ExecutionPolicy` overloads (`exclusive_scan` (2), `inclusive_scan` (3), `transform_exclusive_scan` (1), `transform_inclusive_scan` (2)) are absent from upstream `llvmorg-23.1.5` `__numeric/pstl.h` and omitted here.
- The 6 shipped `ExecutionPolicy` overloads execute sequentially on single-threaded WebAssembly.
- `lcm` overflow is undefined behavior in C++17; with hardening disabled (`_LIBCPP_ASSERT_ARGUMENT_WITHIN_DOMAIN` expands to `((void)0)`), `lcm` wraps modulo the result type width.
- C++20, C++23, and C++26 additions (`midpoint`, `ranges::iota`, `saturating_*`) are omitted.

## Tests

- `tests/stdlib/numeric.rs`: WebAssembly execution of `tests/stdlib/numeric/numeric_basic.cpp`, standalone `#include <numeric>` and `#include <execution>` checks, 15 compile-fail checks for invalid `gcd`/`lcm` arguments (`bool`, `const bool` deduced and explicit, `double`, unscoped and scoped enums, and pointers), and compile-fail checks for invalid execution policies and C++20 `unseq`/`unsequenced_policy`.
- `tests/stdlib/numeric/numeric_basic.cpp`: covers all 31 templates (25 non-EP + 6 EP with `seq`, `par`, and `par_unseq`), custom single-pass input and output iterators with overloaded `operator,`, empty and single-element ranges, in-place aliasing, `transform_inclusive_scan` type deduction, move-only `adjacent_difference` with `void operator=`, container iterators, and the `constexpr` `gcd`/`lcm` type-pair matrix including LWG 2837 and LLVM PR96196.
- `tests/stdlib/regressions.rs`: verifies global `constexpr` and NTTP folding of `constexpr` function template calls (including `auto` NTTP typing), hard trait error propagation on `static const` members, and constexpr, runtime, and compile-fail coverage for `__builtin_ctzg` and `__builtin_mul_overflow`.
- `python3 tools/verify_mini_stl_gxx.py`: runs `numeric_basic.cpp` under `g++` and `clang++` with `-std=c++17 -nostdinc++ -fno-exceptions -fsanitize=address,undefined`.
