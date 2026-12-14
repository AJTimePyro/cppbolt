# `<unordered_map>`

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Headers: `libcxx/include/unordered_map`, `libcxx/include/__hash_table`
- License: Apache License v2.0 with LLVM Exceptions.

## Integration approach

`stdlib/detail/containers/hash_table.h` is adapted from upstream
`__hash_table` 23.1.5. The upstream table is kept as
`__hash_table_impl`, and a thin `__hash_table` adapter on top of it preserves
the interface that `stdlib/unordered_map` uses (key-based hasher and equality
wrappers over the node value type).

The adaptations are limited to constructs cppbolt does not compile yet:

- union node storage is replaced by an aligned buffer plus `std::launder`,
  mirroring upstream's own C++03 node storage;
- friend-class access is replaced by public internal members;
- `goto` and `void()` are rewritten as plain control flow;
- `__try_key_extraction` is bypassed with the equivalent fallback path.

Upstream's local `typedef`s, `[&]` scope guards, `if constexpr` and the
position of `__node_holder` are kept as written.

Buckets are upstream's singly linked list with a sentinel first node, and
bucket growth uses `std::__next_prime` through the shipped hash layer.
Allocator propagation and the node exception guards are upstream's code.

## Supported functionality

`std::unordered_map<Key, T, Hash = hash<Key>, Pred = equal_to<Key>, Alloc>`:

- Constructors: default, bucket-count with hasher/equality/allocator,
  allocator-only, iterator range and initializer list, including the
  allocator-extended range `(first, last, n, a)` / `(first, last, n, hf, a)`
  and initializer-list `(il, n, a)` / `(il, n, hf, a)` forms.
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
- C++17 deduction guides: all eight [unord.map] guides (iterator range,
  initializer list, and their allocator-extended forms), with the
  [unord.req]/17 non-participation rules for non-iterators, non-allocators,
  and integral or allocator hash arguments.

The test `tests/stdlib/unordered_map/unordered_map_basic.cpp` exercises
these operations, `tests/stdlib/unordered_map/unordered_map_at_throws.cpp`
covers the throwing `at`, and
`tests/stdlib/unordered_map/hash_table_smoke.cpp` exercises the adapted
table directly.

## Known limitations

- Not yet provided: `unordered_multimap`, node handles (`extract`, `insert(node_type&&)`,
  `merge`), `try_emplace`, `insert_or_assign`, `emplace_hint`, `insert(P&&)`,
  `erase(iterator)`, conditional `noexcept` on move assignment and `swap`, and the
  `std::pmr` aliases. These are later phases.
- Initializer-list CTAD (`unordered_map m({pair<int, long>{1, 2}});`) is not covered by
  tests: converting an `initializer_list<pair<int, long>>` element to the container's
  `pair<const int, long>` is not applied yet, so only iterator-range CTAD is exercised.
- `std::pmr::unordered_map` is not provided. The alias itself is trivial, but
  `polymorphic_allocator::construct` for `pair` currently produces corrupted element
  values, so the alias is withheld until that path is fixed.

## Upstream test accounting

- Adapted: `unord.map.cnstr/deduct.pass.cpp` shapes that cppbolt's tuple and
  initializer-list support can express (`tests/cxx17/library/unordered_map/unordered_map_ctad.cpp`),
  and the `unord.map` operation tests exercised by
  `tests/stdlib/unordered_map/unordered_map_basic.cpp`.
- Equivalent: `unord.map.modifiers`, `...lookup`, `...observers` and `...swap` are
  covered by the local tests above rather than ported verbatim.
- Excluded: `unord.multimap` (no multimap), `container.node` and `...modifiers/*node*`
  (no node handles), `...modifiers/try_emplace*`, `insert_or_assign*` and `op_square`
  (no `try_emplace`), `unord.hash` (no optional), and the pmr variants (blocked as
  described above).
- The adapted table keeps upstream's fancy-pointer-aware node, bucket and
  iterator storage, but only the default allocator is covered by tests.
- `max_load_factor(float)` only rejects non-positive values; upstream also
  clamps to the current load factor. N4659 treats the argument as a hint, so
  both behaviours conform.
- Pointer hashing uses 32-bit murmur2 on all targets, so hash values differ
  from libc++ and the standard library of the host. Tests never print raw
  hash values or unordered iteration order.
