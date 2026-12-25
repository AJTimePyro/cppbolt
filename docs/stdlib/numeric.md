# `<numeric>`

## Upstream source

- Tag: `llvmorg-23.1.5` (LLVM libc++ 23.1.5)
- Headers: `libcxx/include/numeric` and the 12 non-PSTL C++17 headers under `libcxx/include/__numeric/` (`accumulate.h`, `adjacent_difference.h`, `exclusive_scan.h`, `gcd_lcm.h`, `inclusive_scan.h`, `inner_product.h`, `iota.h`, `partial_sum.h`, `reduce.h`, `transform_exclusive_scan.h`, `transform_inclusive_scan.h`, `transform_reduce.h`).
- License: Apache License v2.0 with LLVM Exceptions (`SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`), retained in `stdlib/numeric`.

## Supported surface

All 25 non-`ExecutionPolicy` C++17 function templates in `namespace std`, plus `__cpp_lib_gcd_lcm` defined to `201606L`:

- Reductions and products: `accumulate` (2), `inner_product` (2), `reduce` (3), `transform_reduce` (3).
- Prefix and scan operations: `partial_sum` (2), `adjacent_difference` (2), `exclusive_scan` (2), `inclusive_scan` (3), `transform_exclusive_scan` (1), `transform_inclusive_scan` (2).
- Generation and integer arithmetic: `iota` (1), `constexpr gcd` (1), `constexpr lcm` (1).

## Integration approach and adaptations

- `stdlib/numeric` keeps the C++17 surface in a single embedded header (guard `_LIBCPP_NUMERIC`) instead of splitting into 12 files, registered in `src/preprocessor/include.rs` and included from `stdlib/bits/stdc++.h`.
- `gcd` calls `std::__countr_zero` from `stdlib/detail/bit/countr.h` (pure `constexpr` C++, mirroring `detail/bit/countl.h`) instead of `__builtin_ctzg`.
- `lcm` checks multiplication overflow with `numeric_limits<_Rp>::max() / __val2 >= __val1` instead of `__builtin_mul_overflow`, which cppbolt does not provide. `_LIBCPP_ASSERT_ARGUMENT_WITHIN_DOMAIN` expands to `((void)0)` in `stdlib/compat/compiler/compiler.h` when hardening is disabled.
- The 5-argument `transform_inclusive_scan` overload (without `init`) initializes its accumulator with `auto __init = __u(*__first);` rather than `iterator_traits<_InputIterator>::value_type`, matching `g++ -std=c++17` and avoiding LLVM #60143 (partial `P0452R1`) truncation when `unary_op` returns a different type.
- Assignment expressions now preserve the selected `operator=` return type in both semantic analysis and codegen (`src/sema/expressions/assignment.rs`, `src/codegen/expressions/types.rs`), so destination types with `void operator=` (such as upstream `adjacent_difference.pass.cpp`) compile without emitting a stray WebAssembly `drop` and reject chained assignment.

## Known limitations

- Execution-policy (PSTL) overloads and `<execution>` are omitted, matching upstream libc++ 23.1.5's default configuration (`_LIBCPP_HAS_EXPERIMENTAL_PSTL` disabled) and cppbolt's `<algorithm>`.
- Global `constexpr` variables and non-type template arguments initialized from `constexpr` function template calls (such as `constexpr auto g = std::gcd(12, 18); static_assert(g == 6);`) are not yet folded before global analysis; direct `static_assert(std::gcd(12, 18) == 6);` works.
- C++20, C++23, and C++26 additions (`midpoint`, `ranges::iota`, `saturating_*`) are omitted.

## Tests

- `tests/stdlib/numeric.rs`: WebAssembly execution of `tests/stdlib/numeric/numeric_basic.cpp`, standalone `#include <numeric>` check, and 15 compile-fail checks for invalid `gcd`/`lcm` arguments (`bool`, `const bool` deduced and explicit, `double`, unscoped and scoped enums, and pointers).
- `tests/stdlib/numeric/numeric_basic.cpp`: covers all 25 templates, custom single-pass input and output iterators with overloaded `operator,`, empty and single-element ranges, in-place aliasing, `transform_inclusive_scan` type deduction, move-only `adjacent_difference` with `void operator=`, container iterators, and the `constexpr` `gcd`/`lcm` type-pair matrix including LWG 2837 and LLVM PR96196.
- `python3 tools/verify_mini_stl_gxx.py`: runs `numeric_basic.cpp` under `g++` and `clang++` with `-std=c++17 -nostdinc++ -fno-exceptions -fsanitize=address,undefined`.
