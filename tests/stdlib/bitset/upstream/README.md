# Upstream libc++ `<bitset>` tests (adapted)

Ported from LLVM libc++ 23.1.5 (`libcxx/test/std/utilities/template.bitset`),
plus its `bitset_test_cases.h` helper, with a cppbolt `test_macros.h` shim
(C++17 values). Compile-only lit tests gain an empty `main()`.

Adaptations, all marked "Port note" at the site:
- `bitset_test_cases.h` generates equivalent cases programmatically instead
  of explicit function-template specializations (unsupported by the parser).
- `index_const`: const-subscript assertion adapted from C++23 bool-return
  to C++17 convertible-to-bool, and the live-proxy read asserted directly.
- `to_string` is split into narrow/wide files so each compiles well
  under the 60s test-runner cap (the <1000> instantiations pushed the
  combined file to ~50s).
- `to_ulong`/`to_ullong` spell `numeric_limits<...>::digits + 1` through a
  local constexpr variable (dependent nested names are not accepted inside
  expression template arguments).

Skipped files:
- `bitset.cons/string_view_ctor.pass.cpp` — C++26 bitset<string_view> ctor.
- `bitset.hash/enabled_hash.pass.cpp` — needs the full type_algorithms
  concatenate machinery (partial-specialization matching cppbolt lacks);
  hash behavior is covered by `bitset.hash/bitset.pass.cpp`.
