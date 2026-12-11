# `<stack>`: C++17 Conformance and Upstream Test Accounting

## Upstream source

- Tag: `llvmorg-23.1.5` (LLVM libc++ 23.1.5)
- Implementation: `libcxx/include/stack`, `libcxx/include/__fwd/stack.h`
- License: Apache License v2.0 with LLVM Exceptions (`SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`)

## C++17 API and Semantic Coverage

### `std::stack<T, Container = deque<T>>`

- **Member types:** `container_type`, `value_type`, `reference`, `const_reference`, `size_type`, plus the `static_assert` tying `T` to `container_type::value_type`.
- **Constructors & assignment:** default (conditional `noexcept`), copy, move (conditional `noexcept`), copy/move assignment, `explicit stack(const Container&)`, `explicit stack(Container&&)`, and the five allocator-extended constructors (`(const Alloc&)`, `(const stack&, const Alloc&)`, `(const Container&, const Alloc&)`, `(Container&&, const Alloc&)`, `(stack&&, const Alloc&)`), each SFINAE-enabled on `uses_allocator<Container, Alloc>`.
- **Members:** `top` (mutable and `const`), `empty`, `size`, `push` (copy/move), `emplace` (`decltype(auto)`, so it returns `reference` for `deque`/`vector` and `void` for a container whose `emplace_back` returns `void`), `pop`, `swap` (conditional `noexcept`).
- **Non-member & CTAD:** all six C++17 relational operators, `std::swap`, `uses_allocator` specialization, and the two C++17 deduction guides `(Container)` and `(Container, Alloc)`; `(stack, Alloc)` and `(stack&&, Alloc)` resolve to the copy/move constructor guides.
- **Protected members:** `c` is accessible to subclasses, including unqualified use inside member functions.

## Upstream Test Coverage (`llvmorg-23.1.5`)

### `std::stack` (`libcxx/test/std/containers/container.adaptors/stack/`)

| Upstream test area | C++ std | Status | Local test(s) | Result | Notes |
|---|---|---|---|---|---|
| `stack/stack.cons/` (default, container, alloc, copy, move, CTAD) | C++17 | Adapted / Equivalent | `tests/cxx17/library/stack/stack_basic.cpp`, `tests/cxx17/library/stack/stack_allocator_ctad.cpp`, `tests/stdlib/stack/conformance.rs` | Passed | Both CTAD guides; five allocator-extended constructors; `(stack, Alloc)` and `(stack&&, Alloc)` deduce the underlying container |
| `stack/stack.defn/` (`top`, `push`, `emplace`, `pop`, `empty`, `size`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/stack/stack_basic.cpp`, `tests/cxx17/library/stack/stack_elements.cpp`, `tests/stdlib/stack/conformance.rs` | Passed | Includes the `decltype(auto)` `void` result for a custom container and multi-argument in-place emplace of a non-movable element |
| `stack/stack.ops/` relational operators | C++17 | Adapted / Equivalent | `tests/cxx17/library/stack/stack_relational.cpp`, `tests/cxx17/library/stack/stack_relational_longer.cpp` | Passed | Split into small translation units to stay within the compiler's per-test compile budget |
| `stack/stack.special/`, `swap` | C++17 | Equivalent | `tests/cxx17/library/stack/stack_exceptions_swap.cpp` | Passed | Member, ADL and `std::swap`; `noexcept` and `is_swappable` checks |
| `stack/uses_allocator.pass.cpp` | C++17 | Equivalent | `tests/cxx17/library/stack/stack_allocator_ctad.cpp` | Passed | |
| `stack/stack.cons.alloc/` (allocator, container, copy, rvalue container, rvalue stack) | C++17 | Adapted / Equivalent | `tests/cxx17/library/stack/stack_alloc_ctors.cpp`, `tests/cxx17/library/stack/stack_alloc_ctors_move.cpp` | Passed | Stateful allocator identity observed through allocation counts; `ctor_iterators` is C++23-only and excluded |
| Exception paths (`stack.cons.alloc`) | C++17 | Adapted / Equivalent | `tests/cxx17/library/stack/stack_exceptions_swap.cpp` | Partial | A throwing allocator's exception escapes `push`; adaptor-level countdown injection is not ported |
| `stack/cons/deduct_alloc` rejection | C++17 | Adapted / Equivalent | `tests/negative/library/stack_ctad_allocator_rejected.cpp` | Passed | A lone allocator does not deduce |
| C++23 range constructors and `push_range` | C++23 | Out of scope | — | Excluded | C++23 only |
