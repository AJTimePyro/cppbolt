# `<deque>`: C++17 Conformance and Upstream Test Accounting

## Upstream source

- Tag: `llvmorg-23.1.5` (LLVM libc++ 23.1.5)
- Implementation: `libcxx/include/deque`, `libcxx/include/__split_buffer`, `libcxx/include/__deque/*`, plus the supporting helpers `__utility/exception_guard.h`, `__memory/{allocator_destructor,temp_value,swap_allocator}.h` and `__type_traits/is_allocator.h`
- License: Apache License v2.0 with LLVM Exceptions (`SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`)

## C++17 API and Semantic Coverage

### `std::deque<T, Allocator>` and `std::pmr::deque<T>`

- **Member types:** `value_type`, `allocator_type`, `size_type`, `difference_type`, `reference`, `const_reference`, `pointer`, `const_pointer`, `iterator`, `const_iterator`, `reverse_iterator`, `const_reverse_iterator`.
- **Constructors & assignment:** default, `explicit deque(const Alloc&)`, `explicit deque(size_type)`, `deque(size_type, const Alloc&)`, `deque(size_type, const T&)`, `deque(size_type, const T&, const Alloc&)`, range `(InputIt, InputIt)` and `(InputIt, InputIt, const Alloc&)` with integral-vs-iterator SFINAE, copy (SOCCC), copy with allocator, move (`noexcept`), move with allocator (equal vs unequal), `initializer_list` (with/without allocator), `operator=(const deque&)`, `operator=(deque&&)` (POCMA), `operator=(initializer_list)`, `assign` (count, range, initializer_list), `get_allocator()`.
- **Iterators & access:** `begin`, `end`, `cbegin`, `cend`, `rbegin`, `rend`, `crbegin`, `crend`, random-access `operator+`, `operator-`, `operator[]` and relational operators, `operator[]`, `at` (`out_of_range`), `front`, `back`.
- **Capacity:** `empty`, `size`, `max_size`, `resize` (default and fill), `shrink_to_fit`.
- **Modifiers:** `push_front`, `push_back`, `emplace_front`, `emplace_back` (return `reference`), `emplace`, `insert` (single copy/move, count, range, initializer_list), `pop_front`, `pop_back`, `erase` (single, range), `swap`, `clear`.
- **Non-member & C++17 CTAD:** all six relational operators, `std::swap`, deduction guides `(InputIt, InputIt)` and `(InputIt, InputIt, Alloc)`, and `std::pmr::deque<T>` from `<detail/deque/pmr.h>`.

Block size follows the upstream formula: `4096 / sizeof(T)` while `sizeof(T) < 256`, otherwise 16 elements per block. Iterators and element access cross block boundaries, and single-element modifiers are aliasing-safe through `__temp_value`.

### Known limitations

- The iterator stores raw element pointers; fancy-pointer allocators are not supported by `<deque>` (the allocator's `pointer` must be `T*`).
- `const_iterator::operator->` returns a mutable `T*`. This is an internal shortcut forced by cppbolt conflating `T* const` with `const T*`; dereferencing still yields `const T&`.
- Range insertion shifts one element at a time (`O(n^2)`); it is correct but not the upstream block-shift algorithm.

## Upstream Test Coverage (`llvmorg-23.1.5`)

### `std::deque` (`libcxx/test/std/containers/sequences/deque/`)

| Upstream test area | C++ std | Status | Local test(s) | Result | Notes |
|---|---|---|---|---|---|
| `deque.cons/` (default, size, fill, range, copy, move, alloc, ilist, CTAD) | C++17 | Adapted / Equivalent | `tests/cxx17/library/deque/deque_basic.cpp`, `tests/cxx17/library/deque/deque_ctad_pmr.cpp`, `tests/stdlib/deque/conformance.rs` | Passed | Covers integral-vs-iterator SFINAE, both CTAD guides, allocator-extended constructors |
| `deque.capacity/` (`empty`, `size`, `max_size`, `resize`, `shrink_to_fit`) | C++17 | Adapted / Equivalent | `tests/stdlib/deque/conformance.rs`, `tests/cxx17/library/deque/deque_blocks.cpp` | Passed | Block-boundary resize/shrink |
| `deque.access/` (`at`, `operator[]`, `front`, `back`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/deque/deque_basic.cpp`, `tests/stdlib/deque/conformance.rs` | Passed | `out_of_range` on `at()` |
| `deque.modifiers/` (`push_*`, `emplace_*`, `insert`, `erase`, `pop_*`, `clear`, `swap`, `assign`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/deque/deque_basic.cpp`, `tests/cxx17/library/deque/deque_blocks.cpp` | Passed | Differential 4000-step model check across block boundaries |
| `deque.special/` & comparison (`==`, `!=`, `<`, `<=`, `>`, `>=`, `swap`) | C++17 | Equivalent | `tests/cxx17/library/deque/deque_basic.cpp` | Passed | |
| `deque.alloc/` (SOCCC, POCCA, POCMA, POCS, propagate-on-swap) | C++17 | Adapted / Equivalent | `tests/cxx17/library/deque/deque_allocator.cpp` | Passed | Stateful allocator with all four propagation traits |
| `deque.cons/exceptions.pass.cpp`, `push_back_exception_safety.pass.cpp` | C++17 | Adapted / Equivalent | `tests/cxx17/library/deque/deque_exceptions.cpp` | Passed | Throwing element copy during range construction destroys the built elements and releases every block; the full countdown matrix is not ported |
| `deque.iterators/` (block crossing, const conversion, `reverse_iterator`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/deque/deque_blocks.cpp`, `tests/stdlib/deque/conformance.rs` | Passed | `sizeof(T) >= 256` (block size 16) and small-element blocks |
| `deque.erasure/` (`erase`, `erase_if`) | C++20 | Out of scope | — | Excluded | C++20 only |
| C++23 range members (`from_range`, `prepend_range`, `append_range`, `insert_range`) | C++23 | Out of scope | — | Excluded | C++23 only |

### PMR Facilities (`libcxx/test/std/utilities/utility/mem.res/`)

| Upstream test area | C++ std | Status | Local test(s) | Result | Notes |
|---|---|---|---|---|---|
| `pmr::deque` | C++17 | Adapted / Equivalent | `tests/cxx17/library/deque/deque_ctad_pmr.cpp` | Passed | Nested `push_front`/`push_back` through `polymorphic_allocator` |
| Other PMR containers | C++17/20 | Out of scope | — | Excluded | Only `pmr::deque` is added here |
