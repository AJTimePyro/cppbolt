# `<functional>`: hash layer

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Header: `libcxx/include/__functional/hash.h`
- License: Apache License v2.0 with LLVM Exceptions (retained in the
  adapted header; `SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`).

cppbolt's `<functional>` keeps the upstream hash layer in
`stdlib/detail/functional/hash.h`: `__hash_memory`, `__scalar_hash`, the
`hash` specializations for scalar types and pointers, and the requirement
detection helpers.

## Supported functionality

- `std::hash<T>` for every cv-unqualified integral type, every enumeration
  type, `float`, `double`, `long double`, pointer types and `nullptr_t`.
- `std::hash<std::basic_string<C, Tr, A>>` in `<string>` for `char`, `wchar_t`, `char16_t`, and `char32_t`.
- `std::hash<std::basic_string_view<C, Tr>>` in `<string_view>` for the same character types.
- `std::hash<std::bitset<N>>` in `<bitset>`.
- `std::hash<std::unique_ptr<T, D>>` in `<memory>`.
- `std::hash<std::vector<bool>>` in `<vector>`.
- `__hash_memory(const void*, size_t)` for byte ranges.
- `std::plus` and `std::multiplies`, including the transparent `void` specializations, in `<functional>`.
- Requirement detection: `__check_hash_requirements`, `__has_enabled_hash`
  and a pass-through `__enable_hash_helper`.

## Integration approach

1. Byte hashing is 32-bit murmur2 on every target. The word type stays
   `unsigned` so the wasm (32-bit `size_t`) and native (64-bit `size_t`)
   builds run the same algorithm. Hash values are not part of cppbolt's ABI,
   so libc++'s cityhash64 branch is not ported.
2. `__scalar_hash` uses `memcpy` into a zeroed `size_t` (or a `size_t[N]`
   buffer for wider types) instead of upstream's union punning, because
   cppbolt has no union support.
3. The enum specialization of `hash` is written directly on `hash` rather
   than inherited from `__hash_impl`: an enum parameter inherited from a base
   is not converted from the enum's value type by cppbolt.
4. `is_enum` is backed by the `__cppbolt_is_enum` intrinsic; native builds use
   `__is_enum`. `underlying_type` is backed by
   `__cppbolt_underlying_type_tag`, which returns the enum's underlying type
   (native builds use `__underlying_type`), so the enum hash matches the
   hashed width.

## Known limitations

- `__is_invocable_r` detects a single-argument call through the presence of
  `operator()`. cppbolt does not diagnose calls to objects without a call
  operator, so a call expression cannot be used as a SFINAE probe yet.
- `__enable_hash_helper` does not SFINAE-restrict its type: a pack expansion of
  a member value inside a template argument list does not parse.
- `hash<type_index>`, `hash<error_code>`, `hash<shared_ptr>`, `hash<optional>`,
  `hash<variant>`, and `hash<filesystem>` types are not provided because those
  types and headers do not exist in cppbolt.
- `hash` specializations do not provide the deprecated C++17
  `argument_type`/`result_type` members.
