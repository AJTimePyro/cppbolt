# `<cstring>` / `<string.h>`

cppbolt provides the full C++17 `<cstring>` surface backed by an embedded `<string.h>`. The global C names live in `<string.h>`, and `<cstring>` exports them into `namespace std` along with `std::size_t` and `NULL`.

## Upstream source

- Tag: `llvmorg-23.1.5` (LLVM libc++ 23.1.5)
- Umbrella: `libcxx/include/cstring`
- License: Apache License v2.0 with LLVM Exceptions (`SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`)

`stdlib/cstring` keeps the upstream `using ::<name> _LIBCPP_USING_IF_EXISTS;` declarations inside `namespace std`. It swaps `<__config>` for `<compat/compiler/compiler.h>`, swaps `<__cstddef/size_t.h>` for `<cstddef>`, and drops the unused `<__type_traits/is_constant_evaluated.h>` include.

## Target split

- WebAssembly (`__CPP_WASM__`): `stdlib/string.h` implements all 22 functions as `inline` C++ functions in the global namespace. `memcpy` and `memmove` delegate to `__cppbolt_memory_copy` (`memory.copy`), and `memset` delegates to `__cppbolt_memory_fill` (`memory.fill`), keeping all three addressable. `stdlib/compat/runtime/runtime.h` includes `<string.h>` instead of duplicating `memcpy`, `memmove`, `memset`, `strlen`, and `strcmp`.
- Native (`g++` and `clang++` with `-nostdinc++ -I stdlib`): `stdlib/string.h` forwards to `#include_next <string.h>` so host libc symbols, `__CORRECT_ISO_CPP_STRING_H_PROTO` C++ overloads, and sanitizer interceptors remain active. When a host C library does not define `__CORRECT_ISO_CPP_STRING_H_PROTO`, `_LIBCPP_MSVCRT`, or `_STRING_H_CPLUSPLUS_98_CONFORMANCE_`, `stdlib/string.h` supplies `extern "C++"` fallback overloads using `__builtin_*` on Clang.

## Supported surface

All 22 C++17 functions are available in both the global namespace and `namespace std`:

- Memory: `memcpy`, `memmove`, `memset`, `memcmp`, `memchr` (`const void*` and `void*`).
- Copy and concatenation: `strcpy`, `strncpy`, `strcat`, `strncat`.
- Comparison and collation: `strcmp`, `strncmp`, `strcoll`, `strxfrm`.
- Search and tokenization: `strchr`, `strrchr`, `strpbrk`, `strstr` (each with `const char*` and `char*` overloads), `strcspn`, `strspn`, `strtok`.
- Length and error messages: `strlen`, `strerror`.

## Behavioral notes

- `memcmp`, `strcmp`, `strncmp`, `strcoll`, `memchr`, `strchr`, and `strrchr` compare byte values as `unsigned char`.
- `strchr` and `strrchr` match the terminating `'\0'` byte.
- `memmove` handles overlapping ranges in both directions.
- `strncpy` pads remaining bytes with `'\0'` when the source ends before `n`.
- `strcoll` and `strxfrm` implement the classic `"C"` locale only: `strcoll` delegates to `strcmp`, and `strxfrm` returns `strlen(src)` even when `n` is smaller or `0`.
- `strtok` stores its scan position in a function-local `static char*`. Because cppbolt links WebAssembly programs as a single translation unit, that static acts as process-wide state.
- `strerror` returns fixed messages for `0`, `EDOM`, `ERANGE`, and `EILSEQ`, and formats unknown codes as `"Unknown error <n>"` into a function-local static buffer without calling `std::snprintf`.
- On WebAssembly, `strlen(nullptr)` returns `0` and `strcmp` orders `nullptr` before non-null strings, matching the prior `runtime.h` behavior.
- `std::memchr`, `std::strchr`, `std::strpbrk`, `std::strrchr`, and `std::strstr` preserve both `const` and non-`const` overloads.

## Tests

- `tests/stdlib/cstring.rs`: runtime edge-case coverage for all 22 `<string.h>` functions, ported signature and `const`/non-`const` overload checks from `libcxx/test/std/strings/c.strings/cstring.pass.cpp`, `const_cast` array-to-pointer decay, invariant array reference binding (including `alignas` with `const`), and bulk-memory opcode verification and addressability for `memcpy`/`memmove`/`memset`. `<bits/stdc++.h>` inclusion is covered by `bits_stdcpp_includes_available_headers` in `tests/stdlib/main.rs`.
- `python3 tools/verify_mini_stl_gxx.py`: native `g++` and `clang++` sanitizer oracle gate with `-nostdinc++ -I stdlib`.
