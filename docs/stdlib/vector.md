# `<vector>`: C++17 Conformance and Upstream Test Accounting

## Upstream source

- Tag: `llvmorg-23.1.5` (LLVM libc++ 23.1.5)
- Implementation: `libcxx/include/vector`, `libcxx/include/__vector/{vector.h,comparison.h,swap.h,pmr.h}`
- License: Apache License v2.0 with LLVM Exceptions (`SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`)

## C++17 API and Semantic Coverage

### Primary template `std::vector<T, Allocator>` and `std::pmr::vector<T>`

- **Member types:** `value_type`, `allocator_type`, `size_type`, `difference_type`, `reference`, `const_reference`, `pointer`, `const_pointer`, `iterator`, `const_iterator`, `reverse_iterator`, `const_reverse_iterator`.
- **Constructors & assignment:** default, `explicit vector(const Alloc&)`, `explicit vector(size_type, const Alloc&)`, `vector(size_type, const T&, const Alloc&)`, range `(InputIt, InputIt, const Alloc&)` (with `!is_integral` SFINAE and single-pass `input_iterator_tag` vs forward dispatch), copy (selects the allocator with `select_on_container_copy_construction`), copy with an explicit allocator, move (`noexcept`), move+alloc (equal vs unequal relocation), `initializer_list` (with/without alloc), `operator=(const vector&)`, `operator=(vector&&)` (conditional `noexcept`, POCMA), `operator=(initializer_list)`, `assign` (count, range, initializer_list), `get_allocator()`.
- **Iterators & access:** `begin`, `end`, `cbegin`, `cend`, `rbegin`, `rend`, `crbegin`, `crend`, `std::move_iterator` / `std::make_move_iterator` (`stdlib/detail/move_iterator.h`, adapted from `libcxx/include/__iterator/move_iterator.h`), `operator[]`, `at` (`out_of_range`), `front`, `back`, `data`.
- **Capacity:** `empty`, `size`, `max_size`, `reserve` (`length_error` on `> max_size()`), `capacity`, `shrink_to_fit`.
- **Modifiers:** `clear`, `insert` (single copy/move, count, range, initializer_list), `emplace`, `emplace_back` (returns `reference`), `push_back` (copy/move), `pop_back`, `erase` (single, range), `resize` (default/fill, aliasing-safe), `swap` (conditional `noexcept`, POCS).
- **Non-member & C++17 CTAD:** `operator==`, `operator!=`, `operator<`, `operator<=`, `operator>`, `operator>=`, `std::swap`, range deduction guides `(InputIt, InputIt)` and `(InputIt, InputIt, Alloc)`, `std::pmr::vector<T>` alias in `<vector>`.
- **Element & allocator requirements:** incomplete element types (`struct Node { std::vector<Node> children; };`), move-only, non-copyable, non-default-constructible, over-aligned elements, stateful non-default-constructible allocators, and fancy pointers (`allocator_traits` + `__cppbolt_to_address`).

### Specialization `std::vector<bool, Allocator>` and `std::pmr::vector<bool>`

- Rebinds allocator to `unsigned char` (`__allocator_traits_rebind_t<_Allocator, unsigned char>`).
- Proxy `reference` (`operator bool`, `operator=(bool)`, `operator=(const reference&)`, `flip()`, `swap(reference, reference)`), `const_reference = bool`, random-access `iterator`/`const_iterator`/`reverse_iterator`/`const_reverse_iterator` with cross-constness comparisons.
- All constructors, assignments, `assign`, `insert`, `emplace`, `emplace_back`, `erase`, `resize`, `reserve`, `shrink_to_fit`, `flip`, `swap`, `max_size`, `std::hash<vector<bool, Allocator>>`, and allocator-trait tag dispatch.

For range insertion, pass iterators from outside the destination vector, as required by C++17. Single-value and fill modifiers can take a value that refers to an element of the vector.

## Upstream Test Coverage (`llvmorg-23.1.5`)

### `std::vector` and `std::vector<bool>` (`libcxx/test/std/containers/sequences/vector/` and `vector.bool/`)

| Upstream test area | C++ std | Status | Local test(s) | Result | Notes |
|---|---|---|---|---|---|
| `vector.cons/` (default, size, fill, range, copy, move, alloc, ilist, explicit, CTAD) | C++17 | Adapted / Equivalent | `tests/cxx17/library/vector/vector_ctad_*.cpp`, `tests/cxx17/library/vector/vector_allocator_*.cpp`, `tests/stdlib/vector/conformance.rs` | Passed | Covers integral-vs-iterator SFINAE, single-pass input iterators, SOCCC, unequal move alloc, CTAD guides |
| `vector.capacity/` (`size`, `capacity`, `empty`, `max_size`, `reserve`, `resize`, `shrink_to_fit`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/vector/vector_capacity_conformance.cpp`, `tests/stdlib/vector/conformance.rs` | Passed | Covers `length_error` above `max_size()`, strong guarantee on failed `reserve` |
| `vector.data/` & `vector.access` (`operator[]`, `at`, `front`, `back`, `data`) | C++17 | Equivalent | `tests/stdlib/vector/conformance.rs`, `tests/stdlib/` | Passed | Covers `out_of_range` on `at()`, `data()` on empty/non-empty |
| `vector.modifiers/` (`push_back`, `emplace_back`, `emplace`, `insert`, `erase`, `assign`, `pop_back`, `clear`, `swap`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/vector/vector_aliasing_modifiers.cpp`, `tests/cxx17/library/vector/vector_invalidation.cpp`, `tests/stdlib/vector/conformance.rs` | Passed | Covers single-value aliasing in insert, resize and assign, `move_iterator`-style rvalue deref, throwing element cleanup |
| `vector.special/` & `vector.comparison` (`==`, `!=`, `<`, `<=`, `>`, `>=`, `swap`) | C++17 | Equivalent | `tests/stdlib/vector/conformance.rs`, `tests/cxx17/library/vector/vector_allocator_propagation*.cpp` | Passed | Covers POCS and conditional `noexcept` |
| `vector.erasure/` (`erase`, `erase_if`) | C++20 | Out of scope | — | Excluded | C++20 only |
| `vector.cons/exceptions.pass.cpp`, `push_back_exception_safety.pass.cpp`, `insert_exception_safety.pass.cpp` | C++17 | Adapted / Equivalent | `tests/cxx17/library/vector/vector_allocator_exceptions.cpp`, `tests/cxx17/library/vector/vector_exception_matrix.cpp`, `tests/stdlib/vector/conformance.rs` | Passed | Deterministic countdown fault injection and exact live object counts |
| `vector.bool/` (proxy reference, iterators, `flip`, `swap`, `hash`, `emplace`, `insert`, `erase`, allocator rebind, fancy pointer) | C++17 | Adapted / Equivalent | `tests/cxx17/library/vector/vector_bool_*.cpp`, `tests/stdlib/vector/conformance.rs`, `tests/stdlib/memory_resource/pmr_vector_wasm.rs`, `tests/stdlib/memory_resource/pmr_adversarial_audit.rs` | Passed | Covers bit boundaries `0..65`, stateful non-default alloc, exhaustion recovery |
| Incomplete element type (`types.pass.cpp`) | C++17 | Adapted | `tests/stdlib/vector/conformance.rs` | Passed | `struct Node { int val; std::vector<Node> children; };` |

### PMR Facilities (`libcxx/test/std/utilities/utility/mem.res/`)

| Upstream test area | C++ std | Status | Local test(s) | Result | Notes |
|---|---|---|---|---|---|
| `mem.res.class/`, `mem.res.eq/`, `mem.res.global/` | C++17 | Adapted / Equivalent | `tests/cxx17/library/memory_resource/memory_resource_*.cpp`, `tests/stdlib/memory_resource/memory_resource_wasm.rs`, `tests/stdlib/memory/allocation.rs`, `tests/stdlib/memory_resource/native_memory_resource_sync.rs` | Passed | Immortal singletons, atomic default resource on native, plain pointer on WASM |
| `mem.poly.allocator.*`, `allocator.uses.*`, `allocator.tag/` | C++17 | Adapted / Equivalent | `tests/cxx17/library/memory_resource/polymorphic_allocator_basic.cpp`, `tests/stdlib/memory_resource/polymorphic_allocator_wasm.rs`, `tests/stdlib/vector/conformance.rs` | Passed | Includes `explicit allocator_arg_t` copy-list-init rejection, deleted `operator=`, selector 3 rejection |
| `mem.res.monotonic.buffer.*`, `util.smartptr.align/` | C++17 | Adapted / Equivalent | `tests/cxx17/library/memory_resource/monotonic_buffer_resource_basic.cpp`, `tests/stdlib/memory_resource/monotonic_buffer_resource_wasm.rs` | Passed | All 6 ctors, `explicit` 1-arg ctors, `release()` reuse, overflow guards, `std::align` |
| `mem.res.pool.*` (`pool_options`, `unsynchronized_pool_resource`, `synchronized_pool_resource`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/memory_resource/*pool_resource_basic.cpp`, `tests/stdlib/memory_resource/*pool_resource_wasm.rs`, `tests/stdlib/memory_resource/native_synchronized_pool_sync.rs`, `tests/stdlib/memory_resource/pmr_adversarial_audit.rs` | Passed | Includes native TSAN/ASan/UBSan/`-fno-exceptions` concurrency and failure recovery |
| `pmr::vector` & `pmr::vector<bool>` | C++17 | Adapted / Equivalent | `tests/cxx17/library/vector/pmr_vector_basic.cpp`, `tests/stdlib/memory_resource/pmr_vector_wasm.rs`, `tests/stdlib/memory_resource/pmr_adversarial_audit.rs` | Passed | Nested `vector<vector<int>>`, `pair` propagation, unequal resources, partial-construction unwind |
| C++20 `polymorphic_allocator<byte>` & `make_obj_using_allocator`; other `pmr::` containers | C++17/20 | Out of scope | — | Excluded | C++20 extensions and non-vector PMR container aliases unimplemented |
