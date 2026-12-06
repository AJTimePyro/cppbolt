# Narrow C++17 streams

cppbolt provides concrete `std::istream` and `std::ostream` types with the standard objects `cin`, `cout`, `cerr`, and `clog`. They support custom insertion and extraction operators, narrow string I/O, and the classic locale subset described below.

| Area | Supported behavior |
| --- | --- |
| Input | Formatted extraction of signed and unsigned integers, booleans, `float`, `double`, `void*`, narrow characters, character buffers, and `std::string`. Integer input supports decimal, octal, hexadecimal, and base detection with `setbase(0)`. Floating input accepts decimal exponents. Use `setw` to bound extraction into a character buffer, including its terminator. |
| Unformatted operations | `peek()`, `get()`, `get(char&)`, `ignore()`, and free `getline` into `std::string`. Output supports `put`, `flush`, `endl`, and `ends`. |
| State and counts | `get` and `ignore` record consumed characters in `gcount()`. `peek` resets the count. Formatted extraction, free `getline`, and `ws` preserve it. Input tracks EOF and failure. Output tracks bad state. `clear()` resets the state on either stream. |
| Output | Narrow C strings and characters, length-aware `std::string`, booleans, signed and unsigned integers, `float`, `double`, pointers, and `nullptr`. Floating modes include `defaultfloat`, `fixed`, `scientific`, and `hexfloat`. |
| Formatting | `boolalpha`, integer bases and prefixes, `showpoint`, `showpos`, `uppercase`, left, right and internal alignment, `setfill`, and `setprecision`. `setw` applies to the next width-sensitive operation. `endl` leaves width pending. Input honors `skipws`, `noskipws`, and `ws`. Use `flags`, `setf`, `unsetf`, `setiosflags`, or `resetiosflags` to change flags directly. |
| Ties and flushing | `cin` and `cerr` are initially tied to `cout`. `cerr` starts in unit-buffered mode. `clog` shares stderr and has its own formatting state. `flush`, `unitbuf`, and `nounitbuf` also work on the narrow output objects. |
| C stdio | C++ extraction, `getchar`, and the supported `scanf` overloads share input lookahead. `sync_with_stdio` returns the previous setting. Both settings continue to use the shared byte transport. |

The Wasm host receives writes as they occur. It captures `cout` on stdout and `cerr` and `clog` on stderr. The npm worker batches stdout and forwards any pending stdout before stderr. The native embedded headers use libc for byte I/O and flushing.

Decimal extraction rounds to the nearest representable `float` or `double`, breaking ties toward the even significand. Overflow clamps to the largest finite magnitude and sets fail state.

The standard objects are available to user global constructors and destructors. Returning from `main` or calling `std::exit` runs registered static destructors. Explicit exit bypasses C++ catch handlers and skips destruction of live automatic objects. The native embedded headers flush the standard streams after user static destruction. The Wasm host finalizes each channel's UTF-8 decoder when the runner collects output.

This subset omits stream buffers and generic stream classes, wide streams, `long double` I/O, locale facets, exception masks, `quoted`, and unformatted operations such as `read`, `write`, and `putback`.

## Upstream reference

C++17 and libc++ 23.1.5 are the references for stream state, formatting, and standard stream lifetime. cppbolt implements the supported subset with concrete streams, shared byte I/O, and the compiler's static destructor list. [C++17 input/output](https://timsong-cpp.github.io/cppwp/n4659/input.output) · [Input operations](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/include/istream) · [Output operations](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/include/__ostream/basic_ostream.h) · [Standard-object startup](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/src/iostream.cpp)
