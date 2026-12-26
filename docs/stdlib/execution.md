# `<execution>`

## Upstream source

- Tag: `llvmorg-23.1.5` (LLVM libc++ 23.1.5)
- Headers: `libcxx/include/execution` and `libcxx/include/__pstl/backends/`
- License: Apache License v2.0 with LLVM Exceptions (`SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`), retained in `stdlib/execution`.

## Supported surface

The C++17 execution policy types, constants, and traits inside `namespace std`:

- `std::execution::sequenced_policy`, `std::execution::parallel_policy`, and `std::execution::parallel_unsequenced_policy`.
- `inline constexpr` policy objects `std::execution::seq`, `std::execution::par`, and `std::execution::par_unseq`.
- `std::is_execution_policy<T>` (false primary template, true specializations for the three C++17 policy types) and `std::is_execution_policy_v<T>`.

## Integration approach and adaptations

- `stdlib/execution` keeps the C++17 surface in a single embedded header (guard `_LIBCPP_EXECUTION`), registered in `src/preprocessor/include.rs` and included from `stdlib/bits/stdc++.h` and `stdlib/numeric`.
- All declarations are gated behind `#if _LIBCPP_STD_VER >= 17`.
- `src/sema/templates/variables/lookup.rs` parses variable-template argument lists with `self.parse_class_template_args(arguments)` (which delegates to `parse_types_list_preserving_std`) so qualified names such as `std::execution::sequenced_policy` keep their `std::` prefix when looking up `is_execution_policy_v<...>`.
- Because cppbolt targets single-threaded WebAssembly, execution-policy overloads accept the policy argument for C++17 overload resolution and run sequentially.

## Known limitations

- C++20 `std::execution::unsequenced_policy` and `std::execution::unseq` are omitted.
- `<numeric>` wires the 6 upstream `llvmorg-23.1.5` policy overloads (`reduce` and `transform_reduce`). The 8 scan policy overloads (`exclusive_scan`, `inclusive_scan`, `transform_exclusive_scan`, `transform_inclusive_scan`) are absent from upstream `llvmorg-23.1.5` and omitted.
- `<algorithm>` execution-policy overloads are not yet wired.
- Execution runs sequentially; `par` and `par_unseq` do not spawn threads or emit SIMD instructions.

## Tests

- `tests/stdlib/numeric.rs`: standalone `#include <execution>` check (positive and negative `is_execution_policy` / `is_execution_policy_v` assertions, including cv/ref-qualified types and user types), plus compile-fail checks rejecting non-policy arguments (`42`) to `reduce` and `transform_reduce` and rejecting C++20 `std::execution::unseq` and `std::execution::unsequenced_policy`.
- `tests/stdlib/main.rs`: verifies `stdlib/bits/stdc++.h` includes `<execution>`.
- `tests/stdlib/numeric/numeric_basic.cpp`: invokes all 6 `<numeric>` execution-policy overloads with `seq`, `par`, and `par_unseq` (including `std::execution::sequenced_policy{}`).
