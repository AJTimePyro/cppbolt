# Runtime & Embedded Standard Library

`cppbolt` provides a self-contained runtime environment comprising an ILP32 linear memory layout, an in-module WebAssembly free-list allocator, an embedded precompiled `printf` formatting engine, and compile-time embedded standard library headers.

---

## 1. Linear Memory Model & ABI

Programs compiled with `cppbolt` use 32-bit ILP32 addresses. Linear memory is partitioned into four distinct segments defined in `src/runtime/memory_layout.rs`:

```text
 +--------------------------+ 0x000000 (0)
 | Reserved Guard Region    | 64 KiB
 | - Address 0 is Null ptr  |
 +--------------------------+ 0x010000 (65,536)
 |                          |
 | Downward-Growing Stack   | 8 MiB
 |                          |
 |                          |
 +--------------------------+ 0x810000 (8,454,144 = STACK_TOP / DATA_BASE)
 | Static Data Segment      |
 | - String literals        | Variable size
 | - Global/static vars     |
 | - Vtables                |
 +--------------------------+
 |                          |
 | Upward-Growing Heap      | Expands via memory.grow
 | (Managed by allocator)   | up to max_memory_mb (default 256 MiB)
 |                          |
 +--------------------------+
```

### Safety & Invariants
- **Stack Overflow Guard**: Frame allocation in function prologues verifies that the decremented stack pointer remains at or above `65,536` (`LOCAL_FRAME_GUARD`). Entering the guard region causes an immediate WebAssembly `unreachable` trap (`tests/runtime_trap/stack_overflow.cpp`).
- **Function Table Slot 0**: Index 0 of the WebAssembly indirect call table (`funcref`) is explicitly reserved for a trapping stub. Indirect function calls through a null function pointer trap deterministically (`tests/runtime_trap/null_function_pointer.cpp`).
- **Virtual Method Dispatch**: Objects of polymorphic classes place their vtable pointer (`vptr`) at byte offset 0. Table slots strictly follow base-prefix order.

---

## 2. In-Module Free-List Memory Allocator

Dynamic memory allocation is managed by an in-module free-list allocator implemented directly in WebAssembly instructions (`src/runtime/allocator.rs`):

- **Block Structure**: Free and allocated memory chunks are prefixed with an 8-byte aligned header storing the block size and allocation flag.
- **Coalescing**: Adjacent free blocks are automatically merged on `free` to prevent heap fragmentation.
- **Heap Growth**: When existing free blocks cannot satisfy a request, the allocator issues `memory.grow` to expand linear memory up to the configured limit.
- **Allocation Failure Semantics**:
  - `malloc(size)` returns `0` (null pointer) on allocation failure.
  - Default throwing `operator new` calls the current new handler after allocation failure, then retries. If no handler is installed, it throws `std::bad_alloc`. See [allocation behavior](../user/supported-cpp.md#allocation-behavior) for nothrow and placement forms.

Verified by `tests/memory_model/allocator_correctness.cpp`, `tests/memory_model/free_list_reuse.cpp`, and `tests/runtime_trap/malloc_beyond_max.cpp`.

---

## 3. Embedded Standard Library (`stdlib/`)

Headers under `stdlib/` are embedded into the compiler binary at compile time using Rust's `include_str!` macro ([ADR 0004](../adr/0004-embedded-stdlib.md)).

```text
stdlib/
├── algorithm         # C++17 sequence, sorting, heap, binary search, permutation, and set algorithms
├── array             # Upstream LLVM libc++ 23.1.5 std::array with aggregate brace elision and iterators
├── assert.h          # assert macro over <cassert>
├── bitset            # std::bitset<N> with proxy references, hashing, and stream I/O
├── cassert           # assert macro, NDEBUG toggling, and __func__-aware failure reports
├── cfenv             # C++ <cfenv> rounding-mode and exception-flag wrappers
├── cfloat            # C++ <cfloat> wrapper
├── climits           # C++ <climits> wrapper
├── cmath             # C++ <cmath> overloads; see stdlib/cmath.md
├── cerrno            # C++ <cerrno> wrapper
├── cstdint           # Fixed-width and least/fast/pointer-sized integers over <stdint.h>
├── cwchar             # wint_t, mbstate_t, wcslen, and wmem* over <wchar.h>
├── errno.h           # errno, EDOM, ERANGE, EILSEQ
├── exception         # std::exception, std::bad_exception, terminate and uncaught tracking
├── execution         # C++17 execution policies and is_execution_policy
├── fenv.h            # Rounding modes and floating-point exception flags
├── float.h           # FLT_*, DBL_*, LDBL_* macros
├── limits            # std::numeric_limits
├── limits.h          # CHAR_*, SHRT_*, INT_*, LONG_*, LLONG_* macros
├── math.h            # Global C math names, classification and constants
├── cstdarg           # std::va_list over <stdarg.h>
├── cstddef           # size_t, ptrdiff_t, NULL
├── cstdio            # printf, snprintf, vsnprintf, puts, getchar, putchar, limited scanf
├── cstdlib           # malloc, free, abs, exit
├── cstring           # std::memcpy, memmove, memset, memcmp, strcmp, strlen, ...
├── functional        # std::less, std::greater, std::equal_to, hash and transparent function objects
├── initializer_list  # std::initializer_list
├── iomanip           # Classic formatting manipulators and narrow quoted strings
├── ios               # ios_base, basic_ios, locale and formatting state
├── iosfwd             # Forward declarations for stream templates and typedefs
├── iostream          # Narrow and wide standard stream objects
├── istream           # basic_istream and input sentry
├── locale            # Classic locale, facets, ctype, numpunct, and collate
├── numeric           # C++17 numeric algorithms and sequential execution-policy overloads
├── ostream           # basic_ostream and output sentry
├── sstream            # basic_stringbuf and string-stream classes
├── stdexcept         # Standard exception hierarchy over a refcounted message buffer
├── typeinfo          # std::type_info, bad_cast, and bad_typeid
├── iterator          # Iterator tags, traits, distance/advance/next/prev, reverse_iterator
├── map               # std::map associative container
├── memory            # Allocators, pointer traits, alignment, and unique_ptr
├── memory_resource   # Polymorphic allocators and memory resources
├── new               # Allocation overloads, new handlers, and allocation exceptions
├── set               # std::set associative container
├── stdint.h          # Fixed-width integer typedefs and limit macros
├── stdio.h           # C stdio declarations
├── stdlib.h          # C stdlib declarations
├── string            # std::basic_string implementation (char, wchar_t, char16_t, char32_t)
├── string.h          # C string and memory functions (WASM) or #include_next (native)
├── string_view       # std::basic_string_view and standalone throw helpers
├── tuple             # std::tuple, std::make_tuple, std::get
├── type_traits       # Upstream libc++ trait subset plus cppbolt trait queries
├── unordered_map     # std::unordered_map, std::unordered_multimap, pmr aliases
├── unordered_set     # std::unordered_set, std::unordered_multiset, pmr aliases
├── utility           # std::move, std::forward, std::pair, std::swap
├── vector            # std::vector with move operations and dynamic resizing
├── wchar.h           # Wide C string helpers: wcslen and wmem*
├── detail/           # Internal headers
│   ├── algorithms/   # <algorithm> family implementations
│   │   ├── binary_search.h
│   │   ├── comp.h
│   │   ├── heap.h
│   │   ├── merge.h
│   │   ├── min_max.h
│   │   ├── modifying.h
│   │   ├── non_modifying.h
│   │   ├── partition.h
│   │   ├── permutation.h
│   │   ├── random.h
│   │   ├── selection.h
│   │   └── set_ops.h
│   ├── containers/
│   │   └── avl_tree.h # std::detail::AVLTree backing map and set
│   ├── iterator.h    # Iterator tags, traits, and pointer operations
│   ├── math/         # <cmath> family implementations
│   │   ├── bits.h    # copysign, fmod, modf, ilogb, scalbn, nextafter, nan
│   │   ├── libm.h    # fma, remainder/remquo, erf/erfc, tgamma/lgamma
│   │   ├── special_functions.h # C++17 [sf.cmath] special functions
│   │   └── transcendental.h    # trig, hyperbolic, exp/log/root families
│   ├── reverse_iterator.h # std::reverse_iterator adapter
│   └── type_traits/  # Internal type trait components
│       ├── builtins.h # Shims for type-query and transform builtins
│       └── ...       # Individual trait headers
└── compat/           # Compiler and platform shims
    ├── compiler/
    │   └── compiler.h # libc++ compatibility macros and warning controls
    ├── runtime/
    │   └── runtime.h  # Runtime hooks, libc shims, std::__throw_out_of_range
    └── config/
        └── platform.h # Platform target configuration
```

### Directory Layout

Public headers live directly under `stdlib/` (`<iostream>`, `<string>`, `<vector>`, `<map>`, `<stdlib.h>`).

Internal components split across two subdirectories:

- `stdlib/detail/`: Shared data structures, iterator primitives, and algorithm family implementations. `detail/containers/avl_tree.h` provides the balanced tree for `map` and `set`. `detail/iterator.h` defines iterator tags, traits, and pointer operations. `detail/reverse_iterator.h` implements `std::reverse_iterator`. `detail/algorithms/` holds the implementations included by `<algorithm>`.
- `stdlib/compat/`: Platform and toolchain shims. `compiler/compiler.h` provides libc++ macro definitions and compiler controls. `runtime/runtime.h` provides runtime hooks, libc declarations, and `std::__throw_out_of_range`. `config/platform.h` defines target platform macros.

### Supported Embedded Headers

The embedded header table in `src/preprocessor/include.rs` lists what the
compiler can include. The public headers cover generic narrow and wide streams
(`<iosfwd>`, `<ios>`, `<istream>`, `<ostream>`, `<iostream>`, `<sstream>`,
`<locale>`, `<iomanip>`), C I/O and string helpers (`<cstdio>`, `<cstring>`,
`<cwchar>`, `<cstdint>`, `<cassert>`), `<string>` and `<string_view>`, C
character and variadic facilities (`<cctype>`, `<cstdarg>`), RTTI (`<typeinfo>`,
`<exception>`, `<stdexcept>`), and memory management (`<memory>`, `<new>`,
`<memory_resource>`). Global C headers (`<string.h>`, `<wchar.h>`,
`<stdint.h>`, `<assert.h>`) forward to host libc natively or implement the
surface inline on Wasm.

The library includes `<array>`, `<vector>`, `<deque>`, `<queue>`, `<stack>`,
`<map>`, `<set>`, `<unordered_map>`, `<unordered_set>` and `<bitset>`, plus
algorithms, numeric algorithms with sequential execution policies, iterators,
hash specializations, `<utility>`, `<tuple>` and type traits. Headers are
independent where the standard requires it: `<string_view>` includes
`<stdexcept>` directly for its throwing paths, and `<stdexcept>` stores messages
in a refcounted buffer without depending on `<string>`. See the
[feature matrix](../user/supported-cpp.md) for the operations each header provides.

`<cmath>` imports `sin`, `cos`, `tan`, `pow`, `exp` and `log` through the
host when needed. The remaining families use Wasm instructions or library
code. The library also embeds numeric limits and errno and rounding state.

### Vector and allocators

Vector retains the allocator pointer for storage ownership and derives a raw address for element access. The internal address helper uses `pointer_traits::to_address` when available and follows `operator->()` otherwise. It does not dereference the pointee. Allocator traits dispatch element construction and destruction, and determine how copy assignment, move assignment, and swap propagate the allocator. The default allocator calls the replaceable global allocation functions, including their aligned forms.

The packed `vector<bool>` specialization rebinds its allocator to `unsigned char` and exposes proxy references and random-access iterators. See the [vector chapter](../stdlib/vector.md) and [memory chapter](../stdlib/memory.md) for supported operations and PMR resources.

### Native header verification

`tools/verify_mini_stl_gxx.py` runs selected cases against the embedded headers with GCC and Clang, using `-nostdinc++`, `-fno-exceptions`, and address and undefined-behavior sanitizers. The [native oracle](testing.md#native-oracle-gate---oracle) uses the host standard library.

### Standard I/O contract

C stdio and narrow C++ streams share an input cursor. Wasm holds one byte of
lookahead and can replay one matching byte ahead of it. Native embedded headers
use libc's `ungetc` to peek without advancing `stdin`. Both settings of
`std::ios_base::sync_with_stdio` use that same cursor, and the call returns the
previous setting. The Wasm host captures narrow `cout` on stdout and narrow `cerr`
and `clog` on stderr; wide streams transcode UTF-8 at the buffer boundary. See
the [streams chapter](../stdlib/iostream.md) for the supported operations.

## 4. Explicit process exit

When the compiler emits the process-exit wrapper, it uses separate private WebAssembly tags for normal and abrupt exit. Generated catch-all handlers rethrow the original exit reference before running C++ handlers or automatic destructors. The wrapper around `main` also covers calls to `std::exit` from dynamic global initializers. For normal exit, it keeps the shadow stack in place and destroys completed static objects in reverse construction order. If a static destructor throws, the wrapper calls `std::terminate`. The abrupt path skips static cleanup. The wrapper calls `env.exit` outside the guest catch regions.

A program that only uses an abrupt path can miss the wrapper and call the host from inside a guest catch region. In that case, `std::abort()` can run automatic destructors and notify the host twice with status 134. An out-of-bounds `std::array::at()` can notify with status 1 and then terminate with status 134.
