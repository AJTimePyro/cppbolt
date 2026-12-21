# `<memory>`: Memory Utilities and PMR

cppbolt provides C++17 memory utilities adapted from LLVM libc++ 23.1.5
(`llvmorg-23.1.5`, Apache-2.0 WITH LLVM-exception). Headers are imported into
`stdlib/detail/memory/` and `stdlib/detail/memory_resource/`, with include
paths rewritten for cppbolt's embedded-header model.

## Supported facilities

### `<memory>`

- **`std::addressof`**: obtains the real address of an object, ignoring
  overloaded `operator&`. `addressof(const T&&)` is deleted.
- **`std::pointer_traits`**: raw-pointer and pointer-like specialization with
  `element_type`, `difference_type`, `rebind`, and `pointer_to`.
- **`std::allocator<T>` / `std::allocator<void>`**: C++17 allocator with
  `allocate`, `deallocate`, and `rebind`. `allocator<void>` keeps the
  deprecated C++17 typedefs.
- **`std::allocator_traits`**: supplies pointer types, `size_type`,
  `difference_type`, propagation traits, `is_always_equal`, `max_size`,
  `allocate`/`deallocate`, `construct`/`destroy`, and `select_on_container_copy_construction`.
- **`std::is_empty` / `std::is_empty_v`**: trait used by allocator
  infrastructure.
- **`std::align`**: alignment adjustment helper.
- **`std::unique_ptr<T, D>` / `std::unique_ptr<T[], D>` / `std::make_unique<T>`**:
  single-object and array owning pointers with move construction/assignment,
  `get`, `release`, `reset`, `operator*` (single), `operator[]` (array),
  `operator->` (returning the deleter's `pointer` type so a fancy pointer
  chains), `get_deleter`, and `operator bool`. `default_delete<T>` and
  `default_delete<T[]>` are provided, the deleter is constructed in place
  from the argument, and an empty deleter keeps the pointer-sized layout.
  `make_unique` forwards constructor arguments.

### `<memory_resource>` (C++17 PMR)

- **`std::pmr::memory_resource`**: abstract interface with `allocate`,
  `deallocate`, and `is_equal`.
- **Global resources**: `new_delete_resource()`, `null_memory_resource()`,
  `get_default_resource()`, `set_default_resource()`. Singletons are
  immortally constructed; null resource throws `std::bad_alloc`.
- **`std::pmr::polymorphic_allocator<T>`**: allocator that delegates to a
  `memory_resource`. Supports construction with allocator propagation
  (uses-allocator construction), `allocate`/`deallocate`, `resource()`,
  and cross-type equality. Uses-allocator construction checks the allocator
  as an lvalue, matching the argument passed to the constructor.
- **`std::pmr::monotonic_buffer_resource`**: bump allocator over an
  initial buffer and upstream chunks; `release()` resets allocations;
  `do_deallocate` is a no-op.
- **`std::pmr::pool_options`**: pool tuning options.
- **`std::pmr::unsynchronized_pool_resource`**: single-threaded pool
  resource with size-class pools and oversized/ad-hoc allocations.
- **`std::pmr::synchronized_pool_resource`**: synchronized wrapper over
  pool behavior. On WASM, cppbolt's single-threaded model omits mutex
  locking; native embedded-header builds use atomic spinlock serialization.
- Container aliases using `polymorphic_allocator` include `pmr::vector`,
  `pmr::deque`, `pmr::unordered_map`, and `pmr::unordered_multimap`. Include the
  corresponding container header.

## Examples

```cpp
#include <memory>
#include <cstdio>

struct Widget {
  int v;
  explicit Widget(int x) : v(x) {}
};

int main() {
  auto p = std::make_unique<Widget>(42);
  std::printf("%d\n", p->v);
  p.reset(new Widget(7));
  std::printf("%d\n", p->v);
  return 0;
}
```

```cpp
#include <memory_resource>
#include <vector>

int main() {
  char buf[1024];
  std::pmr::monotonic_buffer_resource mr(buf, sizeof(buf));
  std::pmr::vector<int> xs(&mr);
  xs.push_back(1);
  xs.push_back(2);
  return xs.size() == 2 ? 0 : 1;
}
```

## Known limitations

- **`unique_ptr`**: `make_unique<T[]>` is not provided; construct the array
  form from `new T[n]`. Move assignment still requires a move-assignable
  deleter.
- **No `shared_ptr`/`weak_ptr`**: reference-counted smart pointers are not
  implemented.
- **No `std::construct_at` / `std::destroy_at` public header surface** beyond
  internal allocator-traits use; allocator-aware construction is available
  through `allocator_traits`.
- **PMR scope**: `memory_resource`, global resources, `polymorphic_allocator`,
  `monotonic_buffer_resource`, pool resources, and the container aliases above
  are supported. `pmr::string`, `pmr::map` and C++20 PMR extensions are outside
  this subset.
- **Native embedded-header PMR**: supported for single translation units.
  Unrestricted multi-TU native linking is outside the embedded-header model.
- **WASM synchronization**: `synchronized_pool_resource` is functionally
  correct on WASM but uses no mutex because cppbolt WASM execution is
  single-threaded.

## Verification

```sh
npm ci --prefix npm
cargo build --release --bin cppbolt-cli --bin cppbolt-testrunner
target/release/cppbolt-testrunner target/release/cppbolt-cli cxx17
python3 tools/verify_mini_stl_gxx.py
```

Representative tests: `tests/cxx17/library/allocators/allocator_addressof_pointer_traits.cpp`,
`tests/cxx17/library/allocators/allocator_traits_conformance.cpp`,
`tests/cxx17/library/memory_resource/memory_resource_basic.cpp`,
`tests/cxx17/library/memory_resource/polymorphic_allocator_basic.cpp`,
`tests/cxx17/library/memory_resource/monotonic_buffer_resource_basic.cpp`,
`tests/cxx17/library/memory_resource/unsynchronized_pool_resource_basic.cpp`,
`tests/cxx17/library/memory_resource/synchronized_pool_resource_basic.cpp`,
and `tests/cxx17/library/vector/pmr_vector_basic.cpp`.
