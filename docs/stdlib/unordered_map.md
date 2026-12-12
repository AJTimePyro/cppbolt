# `<unordered_map>`

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Headers: `libcxx/include/unordered_map`, `libcxx/include/__hash_table`
- License: Apache License v2.0 with LLVM Exceptions.

## Integration approach

cppbolt implements the P0 subset of `std::unordered_map` over a node-based
chained hash table in `stdlib/detail/containers/hash_table.h`. Upstream's
`__hash_table` is the reference for the interface and algorithms, but its
header could not be compiled by cppbolt yet: rebinding pointers through
dependent aliases, injected-class-names, and class-scope lookup in out-of-line
member templates each failed. The table therefore keeps upstream's design
(bucket chains, a node list, prime bucket growth, allocator-aware nodes) and
is written in the subset cppbolt compiles. See
`playground/2026-12-12-unordered-map-p0-research.md`.

The table stores `pair<const Key, T>` in an aligned buffer and begins the
value's lifetime with `std::launder`, mirroring upstream's C++03 node storage.
Buckets are per-bucket singly linked chains, while a separate doubly linked
list provides iteration. Bucket counts grow through `std::__next_prime`.

## Supported functionality

`std::unordered_map<Key, T, Hash = hash<Key>, Pred = equal_to<Key>, Alloc>`:

- Constructors: default, bucket-count with hasher/equality/allocator,
  allocator-only, iterator range and initializer list.
- Copy and move construction, copy and move assignment, initializer-list
  assignment, `get_allocator`.
- `begin`/`end`/`cbegin`/`cend`, `begin(n)`/`end(n)`/`cbegin(n)`/`cend(n)`.
- `empty`, `size`, `max_size`.
- `operator[]` (both key forms), `at` (throws `std::out_of_range`).
- `insert` (value, hint, range, initializer list), `emplace`.
- `erase` (iterator, key, range), `clear`.
- `find`, `count`, `equal_range`.
- `bucket_count`, `max_bucket_count`, `bucket_size`, `bucket`.
- `load_factor`, `max_load_factor` (get/set), `rehash`, `reserve`.
- `hash_function`, `key_eq`, `swap`, non-member `swap`, `operator==`,
  `operator!=`.

The test `tests/stdlib/unordered_map/unordered_map_basic.cpp` exercises
these operations, and `tests/stdlib/unordered_map/unordered_map_at_throws.cpp`
covers the throwing `at`.

## Known limitations

- Not yet provided: `unordered_multimap`, node handles (`extract`, `insert(node_type&&)`,
  `merge`), `try_emplace`, `insert_or_assign`, deduction guides and the
  `std::pmr` aliases. These are later phases.
- The local iterator types use raw node pointers rather than the allocator's
  fancy pointer; bucket arrays and node storage are still allocated through
  the allocator.
- Allocator propagation on assignment and swap, and strong exception
  guarantees during node construction, are incomplete.
- `max_load_factor(float)` only rejects non-positive values; upstream also
  clamps to the current load factor.
- Pointer hashing uses 32-bit murmur2 on all targets, so hash values differ
  from libc++ and the standard library of the host. Tests never print raw
  hash values or unordered iteration order.
