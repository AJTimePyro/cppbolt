# `<queue>`: C++17 Conformance and Upstream Test Accounting

## Upstream source

- Tag: `llvmorg-23.1.5` (LLVM libc++ 23.1.5)
- Implementation: `libcxx/include/queue`, `libcxx/include/__fwd/queue.h`
- License: Apache License v2.0 with LLVM Exceptions (`SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`)

## C++17 API and Semantic Coverage

### `std::queue<T, Container = deque<T>>`

- **Member types:** `container_type`, `value_type`, `reference`, `const_reference`, `size_type`.
- **Constructors & assignment:** default, copy, move (conditional `noexcept`), copy/move assignment, `explicit queue(const Container&)`, `explicit queue(Container&&)`, and the five allocator-extended constructors (`(const Alloc&)`, `(const queue&, const Alloc&)`, `(const Container&, const Alloc&)`, `(Container&&, const Alloc&)`, `(queue&&, const Alloc&)`), each SFINAE-enabled on `uses_allocator<Container, Alloc>`.
- **Members:** `front`, `back`, `empty`, `size`, `push` (copy/move), `emplace` (`decltype(auto)`, so it returns `reference` for `deque`/`vector` and `void` for a container whose `emplace_back` returns `void`), `pop`, `swap`.
- **Non-member & CTAD:** all six relational operators, `std::swap`, `uses_allocator` specialization, and the two C++17 deduction guides `(Container)` and `(Container, Alloc)`.
- **Protected members:** `c` is accessible to subclasses.

### `std::priority_queue<T, Container = vector<T>, Compare = less<T>>`

- **Member types:** `container_type`, `value_compare`, `value_type`, `reference`, `const_reference`, `size_type`.
- **Constructors & assignment:** default, copy, move, copy/move assignment, `explicit priority_queue(const Compare&)`, `(const Compare&, const Container&)`, `(const Compare&, Container&&)`, three iterator-range forms with compare and optional container, and all allocator-extended constructors including the iterator-range ones, SFINAE-enabled on `uses_allocator<Container, Alloc>`.
- **Members:** `top`, `empty`, `size`, `push` (copy/move), `emplace`, `pop`, `swap`.
- **Non-member & CTAD:** `std::swap` with SFINAE on swappability, `uses_allocator` specialization, and the C++17 deduction guides `(Compare, Container)`, `(InputIt, InputIt, Compare = ..., Container = ...)`, `(Compare, Container, Alloc)`, `(InputIt, InputIt, Allocator)`, `(InputIt, InputIt, Compare, Allocator)` and `(InputIt, InputIt, Compare, Container, Allocator)`.
- **Protected members:** `c` and `comp` are accessible to subclasses.

### Known limitations

- The two iterator-plus-allocator deduction guides for `priority_queue` (`(InputIt, InputIt, Allocator)` and `(InputIt, InputIt, Compare, Allocator)`) are declared but do not resolve: the compiler registers the constructor under a name the codegen lookup cannot match. The other four guides work, and the explicit forms `priority_queue<T, Container, Compare>(...)` work.
- Base-class member lookup only finds members when the base template-id is spelled with all default arguments (e.g. `std::queue<int, std::deque<int, std::allocator<int>>>`). Unqualified `this->c` in a subclass of `std::queue<int>` is not supported by the compiler.
- `priority_queue` members are defined inline in the class body because out-of-line member function templates are unsupported.

## Upstream Test Coverage (`llvmorg-23.1.5`)

### `std::queue` and `std::priority_queue` (`libcxx/test/std/containers/container.adaptors/`)

| Upstream test area | C++ std | Status | Local test(s) | Result | Notes |
|---|---|---|---|---|---|
| `queue/queue.cons/` (default, container, alloc, copy, move, CTAD) | C++17 | Adapted / Equivalent | `tests/cxx17/library/queue/queue_basic.cpp`, `tests/stdlib/queue/conformance.rs` | Passed | Both CTAD guides; five allocator-extended constructors declared |
| `queue/queue.access/`, `queue.defn/` (`front`, `back`, `push`, `emplace`, `pop`, `empty`, `size`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/queue/queue_basic.cpp`, `tests/stdlib/queue/conformance.rs` | Passed | Includes the `decltype(auto)` `void` result for a custom container |
| `queue/queue.special/`, `queue.cons/deduct` comparisons and `swap` | C++17 | Equivalent | `tests/cxx17/library/queue/queue_basic.cpp` | Passed | |
| `queue/uses_allocator.pass.cpp` | C++17 | Equivalent | `tests/cxx17/library/queue/queue_basic.cpp` | Passed | |
| `priority_queue/priority_queue.cons/` (compare, container, range, alloc, copy, move, CTAD) | C++17 | Adapted / Equivalent | `tests/cxx17/library/queue/priority_queue_basic.cpp`, `tests/stdlib/queue/conformance.rs` | Partial | 4 of the 6 C++17 CTAD guides resolve; the two iterator-plus-allocator guides do not |
| `priority_queue/priority_queue.access/`, `priority_queue.defn/` (`top`, `push`, `emplace`, `pop`, `empty`, `size`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/queue/priority_queue_basic.cpp`, `tests/stdlib/queue/conformance.rs` | Passed | Includes stateful and lambda comparators over move-only elements |
| `priority_queue/priority_queue.special/`, `swap` | C++17 | Equivalent | `tests/cxx17/library/queue/priority_queue_basic.cpp` | Passed | |
| `priority_queue/uses_allocator.pass.cpp` | C++17 | Equivalent | `tests/cxx17/library/queue/priority_queue_basic.cpp` | Passed | |
| `queue/queue.cons.alloc/`, `priority_queue/priority_queue.cons.alloc/` exception paths | C++17 | Adapted / Equivalent | `tests/cxx17/library/deque/deque_exceptions.cpp` | Partial | Exercised indirectly through the `deque` container; adaptor-level countdown injection is not ported |
| C++23 range constructors and `push_range` | C++23 | Out of scope | — | Excluded | C++23 only |
