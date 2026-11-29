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
- **Stack Overflow Guard**: Frame allocation in function prologues verifies that the decremented stack pointer remains strictly greater than `65,536` (`GUARD_PAGE_END`). Entering the guard region causes an immediate WebAssembly `unreachable` trap (`tests/runtime_trap/stack_overflow.cpp`).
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
  - `operator new` checks the result of `malloc` and triggers an `unreachable` WebAssembly trap if null is returned. That trap is an implementation choice for the builtin allocation function, not an absence of exceptions: `try`/`catch` and `std::bad_alloc` are supported under [ADR 0016](../adr/0016-wasm-exception-handling.md), and user-defined allocators can throw `std::bad_alloc` normally.

Verified by `tests/memory_model/allocator_correctness.cpp`, `tests/memory_model/free_list_reuse.cpp`, and `tests/runtime_trap/malloc_beyond_max.cpp`.

---

## 3. Embedded Standard Library (`stdlib/`)

Headers under `stdlib/` are embedded into the compiler binary at compile time using Rust's `include_str!` macro ([ADR 0004](../adr/0004-embedded-stdlib.md)).

```text
stdlib/
├── algorithm         # C++17 sequence, sorting, heap, binary search, permutation, and set algorithms
├── array             # Upstream LLVM libc++ 23.1.5 std::array with aggregate brace elision and iterators
├── cmath             # sqrt, sin, cos, abs, etc.
├── cstddef           # size_t, ptrdiff_t, NULL
├── cstdio            # printf, sprintf, snprintf, puts, getchar, scanf
├── cstdlib           # malloc, free, abs, exit
├── functional        # std::less, std::greater, std::equal_to
├── initializer_list  # std::initializer_list
├── iomanip           # std::setprecision, std::fixed, std::setw
├── iostream          # std::cout, std::cin, streams
├── iterator          # Iterator tags, traits, distance/advance/next/prev, reverse_iterator
├── map               # std::map associative container
├── memory            # std::unique_ptr, std::make_unique
├── new               # operator new, placement new
├── set               # std::set associative container
├── stdio.h           # C stdio declarations
├── stdlib.h          # C stdlib declarations and memory functions
├── string            # std::string implementation
├── string.h          # C string declarations
├── tuple             # std::tuple, std::make_tuple, std::get
├── type_traits       # integral_constant, is_same, enable_if, void_t, type transformations
├── utility           # std::move, std::forward, std::pair, std::swap
├── vector            # std::vector with move operations and dynamic resizing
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
The embedded library includes:
- Streams (`<iostream>`), string manipulation (`<string>`), C stdio (`<cstdio>`, `<stdio.h>`), and manipulators (`<iomanip>`)
- Dynamic allocation (`<new>`, `<cstdlib>`, `<stdlib.h>`), smart pointers (`<memory>`), and initializer lists (`<initializer_list>`)
- Sequence and associative containers (`<vector>`, `<array>`, `<map>`, `<set>`) with iterators, element access, and move semantics, and heterogenous product types (`<tuple>`)
- Iterator utilities and adapters (`<iterator>`) and comparison function objects (`<functional>`)
- Move and forward primitives (`<utility>` including index sequences), variadic smart pointers (`<memory>` with `make_unique`), algorithms (`<algorithm>`), type traits (`<type_traits>`), C definitions (`<cstddef>`), and math intrinsics (`<cmath>`)

### Vector and allocators

`stdlib/vector` adapts the growth and relocation logic from libc++ 23.1.5. The primary template stores raw pointers, relocates elements using `move_if_noexcept`, and cleans up partially constructed ranges on exceptions. Insertion can reuse existing capacity. The `vector<bool>` specialization packs bits into bytes and uses proxy references and iterators. Its growth and reserve paths copy only initialized bits, range insertion materializes the source first, and the packed iterator family supports random-access arithmetic and mixed iterator/const comparisons.

`stdlib/detail/memory/allocator.h`, included by `<memory>` and `<vector>`, provides `allocator`; `detail/memory/allocator_traits.h` provides the traits. Vector reads the propagation traits and uses `select_on_container_copy_construction`. The default allocator handles over-alignment by retaining the original allocation address ahead of the aligned payload.

`detail/memory/allocator_traits.h` now supplies the C++17 fallback types, rebinding, hinted allocation, custom construct/destroy dispatch and propagation traits. Vector routes element construction and destruction through `allocator_traits::construct`/`destroy` and uses `value_type&` references. Copy assignment releases old storage with the old allocator before propagating the allocator; move assignment propagates with allocator move assignment and moves elements when allocators are unequal and do not propagate; swap uses ADL. The primary `vector` keeps the allocator pointer returned by `allocator_traits::allocate` for deallocation, buffer transfer and swap; element access still uses raw pointers obtained with an internal `to_address` helper. `vector<bool>` rebinds its allocator to `unsigned char` for packed storage and applies the same propagation traits as the primary template. A failed analysis of a lazily instantiated member method now leaves the method pending; a later retry can synthesize it instead of leaving callers with a missing method. Fill assignment and fill resize preserve an aliasing element value before releasing old storage.

`std::addressof`, `std::pointer_traits` and `std::is_empty` are adapted from upstream libc++ 23.1.5 and registered in the embedded header table. `pointer_traits` uses upstream's inherited `rebind` without a forwarding alias. `allocator` rejects a const `value_type` at compile time, throws `bad_array_new_length` when the element count exceeds `max_size`, and routes every allocation through the replaceable global functions. PMR remains pending; `vector<bool>` now retains the rebound allocator pointer for packed storage.

`stdlib/compat/compiler/compiler.h` keeps `_NOEXCEPT_(x)` dependent on `x`; vector's free `swap` uses the upstream nested spelling `noexcept(noexcept(...))` so native compilers accept the parameter-dependent specification. An isolated libc++ 23.1.5 rebind probe exercises the custom and fallback branches with the boolean argument omitted. The upstream helper still needs class-scope `static_assert` support. Inherited alias templates now resolve through base classes with template-argument substitution, hiding and access checks; ambiguous and private base declarations are rejected. Separate substitution failures still affect single-argument allocator templates with a custom `rebind` and non-template allocator types.

### Independent Native Header Verification

`tools/verify_mini_stl_gxx.py` runs the positive corpus against the embedded headers with GCC and Clang in C++17 mode, using `-nostdinc++` and address and undefined-behavior sanitizers. The gate disables exceptions and skips cases that depend on cppbolt-specific behavior, including vector exceptions, deduction, and compiler-backed traits. The WASM corpus exercises those cases.

### Standard I/O Contract
- **Shared Lookahead**: C stdio (`scanf`, `getchar`) and C++ streams (`cin >>`) share an internal character lookahead buffer to allow interleaved input.
- **Limitations**: Mixing C and C++ input after `std::ios::sync_with_stdio(false)` is outside the supported contract. Stream `unget()` is not supported.
