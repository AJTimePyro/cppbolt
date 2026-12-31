# `<cstdint>` and `<stdint.h>`

## Supported functionality

- `<stdint.h>` provides exact-width, least-width, fast-width, pointer-width, and maximum-width integer types. It defines the exact-width limit and constant macros, plus pointer and size limits.
- `<cstdint>` re-exports the supported integer types into `std`.
- On Wasm, the typedefs follow cppbolt's ILP32 model: pointers and `long` are 32 bits, while `long long` is 64 bits. Native builds forward `<stdint.h>` to the host header.

## Tests

- `tests/cxx17/wide/cstdint_cwchar.cpp`
