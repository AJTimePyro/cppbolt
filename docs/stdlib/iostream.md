# Narrow C++17 streams

cppbolt provides concrete `std::istream` and `std::ostream` types with the standard objects `cin`, `cout`, `cerr`, and `clog`. They support custom insertion and extraction operators, narrow string I/O, and the classic locale subset described below.

| Area | Supported behavior |
| --- | --- |
| Input | Formatted extraction of signed and unsigned integers, booleans, `float`, `double`, `void*`, narrow characters, character buffers, and `std::string`. Integer input supports decimal, octal, hexadecimal, and base detection with `setbase(0)`. Floating input accepts decimal exponents. Use `setw` to bound extraction into a character buffer, including its terminator. |
| Unformatted I/O | `read` and `write` transfer a specified number of bytes, including NUL. Array `get` leaves the delimiter pending. Member `getline` consumes it. `putback` and `unget` restore the most recently consumed byte. |
| State and counts | `rdstate` reads the state bits, `setstate` adds bits, and `clear` replaces them. `gcount()` records bytes extracted by unformatted input, including a delimiter consumed by member `getline`. `peek` and putback reset the count. Input `sync`, formatted operations, and free string `getline` preserve it. |
| Output | Narrow C strings and characters, length-aware `std::string`, booleans, signed and unsigned integers, `float`, `double`, pointers, and `nullptr`. Floating modes include `defaultfloat`, `fixed`, `scientific`, and `hexfloat`. |
| Formatting | `boolalpha`, integer bases and prefixes, `showpoint`, `showpos`, `uppercase`, left, right and internal alignment, `setfill`, and `setprecision`. `setw` applies to the next width-sensitive operation. `endl` leaves width pending. Input honors `skipws`, `noskipws`, and `ws`. Use `flags`, `setf`, `unsetf`, `setiosflags`, or `resetiosflags` to change flags directly. |
| Quoted strings | Narrow `quoted` inserts escaped strings and extracts into a mutable `std::string`. Without an opening delimiter, extraction reads an ordinary string token. |
| Ties and flushing | `cin` and `cerr` are initially tied to `cout`. `cerr` starts in unit-buffered mode. `clog` shares stderr and has its own formatting state. `flush`, `unitbuf`, and `nounitbuf` also work on the narrow output objects. |
| C stdio | C++ extraction, `getchar`, and the supported `scanf` overloads share the input cursor. `sync_with_stdio` returns the previous setting. Both settings continue to use the shared byte transport. |

The Wasm host captures `cout` on stdout and `cerr` and `clog` on stderr. Writes are immediate. The native embedded-header build uses libc for byte reads, writes, and flushes. Decimal extraction rounds to the nearest representable `float` or `double`, breaking ties toward the even significand. Overflow clamps to the largest finite magnitude and sets fail state.

On Wasm, the input cursor can replay one matching byte ahead of any pending lookahead. Native putback uses libc and can fail. Native `scanf` hands pending lookahead back to libc and clears the recorded last byte because `vscanf` does not report it. `readsome` consumes only bytes already buffered in the guest and returns zero when readiness is unknown. Input `sync()` leaves the cursor and count in place.

The standard objects are available to user global constructors and destructors. Normal return and `std::exit` run registered static destructors. The native embedded headers then flush the buffered standard streams. The Wasm runner finalizes any partial UTF-8 sequence when collecting output. Explicit exit skips C++ catch handlers and automatic objects that are still live.

## Upstream reference

The stream state, sentry checks, formatting behavior, and lifetime rules follow the C++17 input/output clauses and the corresponding libc++ 23.1.5 code paths. The embedded implementation uses cppbolt's concrete string and stream types, guest byte transport, and static destructor list. [C++17 input/output](https://timsong-cpp.github.io/cppwp/n4659/input.output) · [Input operations](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/include/istream) · [Output operations](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/include/__ostream/basic_ostream.h) · [Standard-object startup](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/src/iostream.cpp)

The feature remains partial. Generic stream buffers and classes, wide streams, long double, locale facets, exception masks, and the string-view and wide overloads of `quoted` remain outside this implementation.
