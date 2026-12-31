# `<cwchar>` and `<wchar.h>`

## Supported functionality

- `<wchar.h>` provides `wint_t`, `mbstate_t`, `WEOF`, `wcslen`, and the `wmemcpy`, `wmemmove`, `wmemset`, `wmemcmp`, and `wmemchr` functions.
- `<cwchar>` re-exports those supported names into `std`.
- On Wasm, `wchar_t` is 32 bits and the functions operate on `wchar_t` code units. Native builds forward `<wchar.h>` to the host header.
- Wide character conversion and the other C wide-I/O functions are not implemented.

## Tests

- `tests/cxx17/wide/cstdint_cwchar.cpp`
- `tests/cxx17/wide/wide_types.cpp`
