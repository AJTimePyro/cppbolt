# `<unordered_set>`

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Headers: `libcxx/include/unordered_set`, `libcxx/include/__hash_table`,
  `libcxx/include/__node_handle`
- License: Apache License v2.0 with LLVM Exceptions (retained in
  `stdlib/unordered_set`, `stdlib/detail/containers/hash_table.h`, and
  `stdlib/detail/containers/node_handle.h`).

## Integration approach

`stdlib/unordered_set` adapts upstream `libcxx/include/unordered_set` for C++17
directly over `std::__hash_table_impl` in `stdlib/detail/containers/hash_table.h`
(without the pair-wrapping adapter used by `<unordered_map>`). Both
`unordered_set` and `unordered_multiset` share the CRTP `__basic_node_handle`
base in `stdlib/detail/containers/node_handle.h` through `__set_node_handle`,
which exposes mutable `value_type& value() const` and omits `key()`/`mapped()`.

Adaptations required for cppbolt:

- Member typedefs `hasher`, `key_equal`, and `allocator_type` alias `_Hash`,
  `_Pred`, and `_Alloc` directly rather than wrapping them in
  `type_identity_t` (which breaks `enable_if_t<is_same<...>>` inside member
  template constraints). `type_identity_t` is used only on `initializer_list`
  constructor parameters so implicit deduction guides do not compete with the
  explicit C++17 guides.
- `merge` uses `_Source`-templated lvalue and rvalue overloads guarded by
  `__is_unordered_set_family<_Source>`, matching `key_type`, and matching
  `allocator_type` (with `!is_lvalue_reference<_Source>::value` on the rvalue
  overload), because member function template deduction rejects
  `unordered_set<key_type, H2, P2, allocator_type>&`.
- `insert(node_type&&)` calls the existing two-argument out-parameter
  `__node_handle_insert_unique` overload on `__hash_table_impl`.
- C++20 and C++23 additions (transparent lookup, `contains`, `erase_if`,
  `<compare>`, `from_range_t`, `insert_range`) are omitted.

## Supported functionality

`std::unordered_set` and `std::unordered_multiset` with
`Value, Hash = hash<Value>, Pred = equal_to<Value>, Alloc = allocator<Value>`:

- Constructors: default, bucket-count with hasher/equality/allocator,
  allocator-only, `(n, a)`, `(n, hf, a)`, iterator range and
  `initializer_list` (including allocator-extended forms), copy, move,
  allocator-extended copy, and allocator-extended move.
- Assignment: copy, conditionally `noexcept` move, and `initializer_list`
  (via `__assign_unique` and `__assign_multi`).
- `static_assert` checking `is_same<value_type, typename allocator_type::value_type>::value`.
- Iterators: `iterator` and `const_iterator` both alias `const_iterator`;
  `local_iterator` and `const_local_iterator` both alias
  `const_local_iterator`. Includes `[iterator.range]` free functions
  (`size`, `empty`, `data`, `crbegin`, `crend`) via `<detail/iterator.h>`.
- Capacity and observers: `empty`, `size`, `max_size`, `get_allocator`,
  `hash_function`, `key_eq`.
- Modifiers: `insert` (lvalue, rvalue, hint, range, `initializer_list`),
  `emplace`, `emplace_hint`, `erase` (`const_iterator`, key, range), `clear`,
  `swap` (conditional `noexcept` member and non-member).
- Node handles: `node_type`, `insert_return_type` (`unordered_set` only),
  `extract(key)`, `extract(const_iterator)`, `insert(node_type&&)` with and
  without hint, and `merge` across `unordered_set` and `unordered_multiset`
  with different hashers or predicates (both lvalue and rvalue).
- Lookup, buckets, and hash policy: `find`, `count`, `equal_range` (const and
  non-const), `bucket_count`, `max_bucket_count`, `bucket_size`, `bucket`,
  `load_factor`, `max_load_factor` (get/set), `rehash`, `reserve`.
  `unordered_multiset::rehash` caches equivalence runs before replacing the
  bucket array so a throwing predicate leaves the container unchanged.
- Equality: `operator==` and `operator!=` across different bucket counts and
  hashers; `unordered_multiset::operator==` compares duplicate groups with
  `std::is_permutation`.
- C++17 deduction guides: all six guides per container (12 total) with
  `[unord.req]/17` non-participation rules for non-iterators, non-allocators,
  and integral or allocator hash arguments.
- `std::pmr::unordered_set` and `std::pmr::unordered_multiset` (defined
  directly in `stdlib/unordered_set`, matching upstream).
- Deferred `alignas(Type)` resolution ensures over-aligned element types (such
  as `alignas(32)`) and 8-byte scalars (`double`, `long long`) preserve their
  alignment inside `__hash_node`.
- Fancy-pointer allocators and custom allocator `construct`/`destroy` hooks.

Tests live in `tests/stdlib/unordered_set.rs` and `tests/stdlib/unordered_set/`:
`unordered_set_basic`, `unordered_set_keys`, `unordered_multiset_basic`,
`unordered_set_node_handle`, `unordered_set_allocators`,
`unordered_set_fancy_pmr`, `unordered_set_alignment`, `unordered_set_ctad`,
`unordered_multiset_rehash_exception_safety`,
`unordered_set_copy_exception_safety`, and `unordered_set_compile_fail_checks`.

## Known limitations

- Hashing uses 32-bit murmur2 on both Wasm and native targets, so raw hash
  values and iteration order differ from host standard libraries.
- `max_load_factor(float)` clamps to the current load factor; passing `z <= 0`
  violates `[unord.req]` Table 91 and can trap on a subsequent insert.
- Node handles use the internal `std::__optional` in
  `detail/utility/optional.h` because no public `<optional>` header exists.
- Compiler limitations kept out of scope for this integration:
  - `type_identity_t` in member typedefs breaks `enable_if_t<is_same<...>>`
    inside member template constraints.
  - Member template deduction rejects `unordered_set<key_type, H2, P2, allocator_type>&`.
  - Self-referential incomplete types (`struct S { unordered_set<S> children; };`)
    with an implicitly synthesized move constructor trap on destruction;
    declaring a user-provided destructor or copy constructor avoids the trap.
  - Qualified CTAD in non-`std` user namespaces fails (`ns::Box b(42);`);
    `std::`, `using namespace ns;`, and `using ns::Box;` work.
  - `decltype(expr)::member` does not parse inside template argument lists
    (bind `typedef decltype(expr) Name;` first).
- `std::hash` specializations for unshipped C++17 headers (`<bitset>`,
  `<system_error>`, `<typeindex>`, `<thread>`, `<optional>`, `<variant>`,
  `std::shared_ptr`, and wide strings) are unavailable until those headers ship.

## Upstream test accounting

- Adapted: `unord.set` and `unord.multiset` constructors, modifiers, lookup,
  observers, bucket interface, node handles, `merge`, equality, swap, CTAD
  guides (and `[unord.req]/17` rejection cases), allocator mismatch
  `static_assert`, immutable iterator compile-fail checks, exception safety,
  and `pmr` variants.
- Equivalent: `unord.set/incomplete.pass.cpp` is not enabled because of the
  synthesized move-constructor recursion bug noted above.
- Excluded: C++20/C++23 tests (`contains`, transparent lookup, `erase_if`,
  `from_range_t`, `insert_range`, `<compare>`) and `unord.hash` (no public
  `<optional>`).
