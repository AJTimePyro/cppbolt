# Narrow C++17 streams

cppbolt provides concrete `std::istream` and `std::ostream` types with the standard objects `cin`, `cout`, `cerr`, and `clog`. They support custom insertion and extraction operators, narrow string I/O, and the classic locale subset described below.

| Area | Supported behavior |
| --- | --- |
| Input | Formatted `int`, `long long`, `double`, `char`, and `std::string` extraction. Decimal overflow sets fail state and clamps to the destination range. The `double` parser accepts decimal exponents. |
| State and counts | Formatted operations and free `getline` preserve `gcount()`. `get` and `ignore` record consumed characters, and `peek` resets the count. `good`, `eof`, `fail`, and `clear` handle the supported stream states. |
| Output | C strings, length-aware `std::string`, characters, booleans, supported integer types, `float`, and `double`. `setw` applies to the next formatted insertion. `setfill`, `setprecision`, and `fixed` persist. `endl` writes and flushes without consuming width. |
| Ties and flushing | `cin` and `cerr` are initially tied to `cout`. `cerr` starts in unit-buffered mode. `clog` shares stderr and has its own formatting state. `flush`, `unitbuf`, and `nounitbuf` also work on the narrow output objects. |
| C stdio | C++ extraction, `getchar`, and the supported `scanf` overloads share input lookahead. `sync_with_stdio` returns the previous setting. Both settings continue to use the shared byte transport. |

The Wasm host captures `cout` on stdout and `cerr` and `clog` on stderr. Writes are immediate and `print_char` has no error return. The native embedded-header build uses libc for the byte reads, writes, and flush. Wasm decimal conversion and custom floating fill use bounded arithmetic and can differ from native libc++ at extreme precision or rounding boundaries.

The standard objects are available to user global constructors and destructors. Normal return and `std::exit` run registered static destructors. The native embedded headers then flush the buffered standard streams. The Wasm runner finalizes any partial UTF-8 sequence when collecting output. Explicit exit skips C++ catch handlers and automatic objects that are still live.

## Upstream reference

The stream state, sentry checks, formatting behavior, and lifetime rules follow the C++17 input/output clauses and the corresponding libc++ 23.1.5 code paths. The embedded implementation uses cppbolt's concrete string and stream types, guest byte transport, and static destructor list. [C++17 input/output](https://timsong-cpp.github.io/cppwp/n4659/input.output) · [Input operations](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/include/istream) · [Output operations](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/include/__ostream/basic_ostream.h) · [Standard-object startup](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libcxx/src/iostream.cpp)

The feature remains partial. Generic stream buffers and classes, wide streams, locale facets, and exception masks remain outside this implementation.
