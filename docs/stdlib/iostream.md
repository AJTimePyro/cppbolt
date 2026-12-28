# C++17 streams

cppbolt provides the generic stream hierarchy adapted from LLVM libc++ 23.1.5: `basic_ios`, `basic_streambuf`, `basic_istream`, `basic_ostream`, and `basic_iostream` templates over `basic_stringbuf` and the string-stream classes in `<sstream>`, split across `<iosfwd>`, `<ios>`, `<istream>`, `<ostream>`, and `<iostream>` as upstream. The narrow and wide standard objects (`cin`, `cout`, `cerr`, `clog`, `wcin`, `wcout`, `wcerr`, `wlog`) are instances of these templates. The hierarchy uses virtual inheritance, so `basic_iostream` shares one `basic_ios` subobject between its istream and ostream bases. Locale support is the classic subset described below.

| Area | Supported behavior |
| --- | --- |
| Input | Formatted extraction of signed and unsigned integers, booleans, `float`, `double`, `void*`, narrow characters, character buffers, and `std::string`. Integer input supports decimal, octal, hexadecimal, and base detection with `setbase(0)`. Floating input accepts decimal exponents. Use `setw` to bound extraction into a character buffer, including its terminator. |
| Unformatted input | `peek`, `get`, `ignore`, `read`, `readsome`, `putback`, `unget`, and `sync`. Array `get` leaves the delimiter pending. Member `getline` consumes it. Free `getline` reads into `std::string`. |
| Unformatted output | `put`, `write`, `flush`, `endl`, and `ends`. `write` takes an explicit byte count and preserves embedded NUL bytes. |
| State and counts | `ios_base::iostate` has `goodbit`, `eofbit`, `failbit`, and `badbit`. `rdstate` reads the flags, `setstate` adds flags, and `clear` replaces them. `gcount()` reports the last unformatted input count, including a delimiter consumed by member `getline`. `peek`, `putback`, and `unget` reset the count. Input `sync`, formatted extraction, free `getline`, and `ws` preserve it. |
| Output | Narrow C strings and characters, length-aware `std::string`, booleans, signed and unsigned integers, `float`, `double`, pointers, and `nullptr`. Floating modes include `defaultfloat`, `fixed`, `scientific`, and `hexfloat`. |
| Formatting | `boolalpha`, integer bases and prefixes, `showpoint`, `showpos`, `uppercase`, left, right and internal alignment, `setfill`, and `setprecision`. `setw` applies to the next width-sensitive operation. `endl` leaves width pending. Input honors `skipws`, `noskipws`, and `ws`. Use `flags`, `setf`, `unsetf`, `setiosflags`, or `resetiosflags` to change flags directly. |
| Quoted strings | Narrow `quoted` inserts escaped strings and extracts into a mutable `std::string`. Without an opening delimiter, extraction reads an ordinary string token. |
| Ties and flushing | `cin` and `cerr` are initially tied to `cout`. `cerr` starts in unit-buffered mode. `clog` shares stderr and has its own formatting state. `flush`, `unitbuf`, and `nounitbuf` also work on the narrow output objects. |
| C stdio | C++ extraction, `getchar`, and the supported `scanf` overloads share the input cursor. `sync_with_stdio` returns the previous setting. Both settings continue to use the shared byte transport. |

`good()` requires clear state, and `fail()` checks for `failbit` or `badbit`. With only `eofbit` set, `good()` is false and the stream still converts to true. A short `read` sets both `eofbit` and `failbit`. An exact-length `read` leaves EOF detection to the next input operation.

The Wasm host receives writes as they occur and captures `cout` on stdout and `cerr` and `clog` on stderr. Wasm byte writes have no guest-visible error status. Output `flush()` leaves UTF-8 decoding and worker batching to the host. The npm worker batches stdout and forwards pending stdout before decoded stderr. Native embedded headers use libc for byte I/O and flushing.

Decimal extraction rounds to the nearest representable `float` or `double`, breaking ties toward the even significand. Overflow clamps to the largest finite magnitude and sets fail state.

Native floating output follows libc. GNU libc can print `1.e+06` for `999999.5` in default format with precision 6 and `showpoint`, while the Wasm host prints `1.00000e+06`.

On Wasm, `unget` replays the last consumed byte ahead of pending lookahead. `putback` can replay that same byte. `readsome` uses only bytes already buffered by the adapter and returns the count recorded in `gcount()`. Native putback uses libc and can accept a replacement byte. Native `unget` replays the last byte read through the C++ stream, and native `readsome` returns zero because libc owns the buffer.

Both putback operations clear `eofbit` before checking the stream state. If the stream is ready but the adapter rejects the replay, the operation sets `badbit`. Input `sync()` returns zero and preserves the cursor and count. Its stream-state check can add `failbit` if the state was already non-good.

The standard objects are available to user global constructors and destructors. Returning from `main` or calling `std::exit` runs registered static destructors. Explicit exit bypasses C++ catch handlers and skips destruction of live automatic objects. The native embedded headers flush the standard streams after user static destruction. The Wasm host finalizes each channel's UTF-8 decoder when the runner collects output.

The stream buffer API is public and `rdbuf` is replaceable, including user-derived buffers and the `<sstream>` string buffers; wide default buffers transcode UTF-8 at the buffer boundary. `ios_base` includes the exceptions mask with `setstate`/`clear` throwing the registered `failure` type, `xalloc`/`iword`/`pword` storage, and registered callbacks. Locale support is classic-only: the `ctype` facet exists for `char`, `wchar_t`, `char16_t`, and `char32_t`, plus a classic `numpunct` for `char` and `wchar_t`; user-derived `ctype` facets compile and dispatch through `use_facet`/`imbue`, other facet families are unsupported (using one throws `std::runtime_error`), facets are never destroyed, and named locales accept only `"C"`/`"POSIX"` (`""` maps to the classic locale; anything else throws), and `locale::name()` reports the construction name (`"*"` for synthesized locales such as `combine` results). Formatted `long double` I/O and the string-view and wide overloads of `quoted` remain outside the supported subset.

## Upstream reference

C++17 and libc++ 23.1.5 are the references for stream state, formatting, and standard stream lifetime. cppbolt implements the supported subset with the templated classes over shared byte I/O, and the compiler's static destructor list. [C++17 input/output](https://timsong-cpp.github.io/cppwp/n4659/input.output) · [Input operations](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/include/istream) · [Output operations](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/include/__ostream/basic_ostream.h) · [Standard-object startup](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/src/iostream.cpp)
