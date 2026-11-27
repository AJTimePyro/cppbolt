# `<memory>`: LLVM libc++ 23.1.5 Integration

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Implementation: `libcxx/include/__memory/addressof.h`,
  `libcxx/include/__memory/pointer_traits.h`, and
  `libcxx/include/__type_traits/{detected_or,nat,is_empty}.h`.
- License: Apache License v2.0 with LLVM Exceptions (retained in every
  imported header; `SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`).

## Integration approach

The C++17 parts of the upstream headers are imported into
`stdlib/detail/memory/` and `stdlib/detail/type_traits/`, with include paths
rewritten from `<__memory/...>` to `<detail/memory/...>` and `<__config>` to
`<compat/compiler/compiler.h>`. New files are registered in
`src/preprocessor/include.rs` so the embedded compiler sees them.

| Upstream construct | Why it needed adaptation | Adaptation |
|---|---|---|
| Objective-C++ `addressof` overloads, attributes | Outside the C++17 subset | Omitted; the deleted `addressof(const T&&)` overload is kept |
| `__is_empty(T)` as a non-type template argument of `integral_constant` | cppbolt folds `__is_empty(T)` as a value but cannot use it as a template argument | `is_empty` keeps the same public members directly |
| `rebind` inherited from `__pointer_traits_impl` | cppbolt cannot reach an inherited alias template through the derived name | `pointer_traits` forwards `rebind` explicitly |
| `static_assert(false, ...)` in `__pointer_traits_rebind_impl` | Evaluated eagerly at definition time | Dependent false condition with the same diagnostic |
| C++20 `to_address`, `__static_fancy_pointer_cast`, C++23 facilities | Not C++17 | Not imported |

## Supported functionality

- `std::addressof` with `__builtin_addressof` semantics: overloaded `operator&`
  is ignored, rvalues are rejected, and the call is `constexpr`.
- `std::pointer_traits` for raw pointers and pointer-like types: `element_type`
  from a member or template inference, `difference_type` with `ptrdiff_t`
  fallback, explicit `rebind` member or implicit template rebinding that keeps
  trailing policy arguments, and `pointer_to`.
- `std::is_empty`, `std::is_empty_v`, and the `__detected_or_t` / `__nat`
  helpers used by allocator infrastructure.

## Verification

`tests/cxx17/allocator_addressof_pointer_traits.cpp` covers the public
interface with native GCC/Clang comparison; negative corpus cases reject an
rvalue passed to `addressof` and an opaque type without `element_type`.
