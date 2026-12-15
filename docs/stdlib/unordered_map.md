# `<unordered_map>`

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Headers: `libcxx/include/unordered_map`, `libcxx/include/__hash_table`,
  `libcxx/include/__node_handle`, `libcxx/include/__unordered_map/pmr.h`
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
- `__try_key_extraction` is bypassed by a key-first insertion core
  (`__emplace_unique_key_args`) that hashes and searches before constructing
  the node.

Upstream's local `typedef`s, `[&]` scope guards, `if constexpr` and the
position of `__node_holder` are kept as written.

Buckets are upstream's singly linked list with a sentinel first node, and
bucket growth uses `std::__next_prime` through the shipped hash layer.
Allocator propagation and the node exception guards are upstream's code.

`stdlib/detail/containers/node_handle.h` is adapted from `__node_handle`
(the map shape only) and `stdlib/detail/unordered_map/pmr.h` from
`__unordered_map/pmr.h`. Both are embedded headers.

## Supported functionality

`std::unordered_map` and `std::unordered_multimap` with
`Key, T, Hash = hash<Key>, Pred = equal_to<Key>, Alloc`:

- Constructors: default, bucket-count with hasher/equality/allocator,
  allocator-only, iterator range and initializer list, including the
  allocator-extended range `(first, last, n, a)` / `(first, last, n, hf, a)`
  and initializer-list `(il, n, a)` / `(il, n, hf, a)` forms, and the
  allocator-extended copy and move constructors.
- Copy and move construction and assignment (with the C++17 conditional
  `noexcept` on move assignment), initializer-list assignment,
  `get_allocator`.
- `begin`/`end`/`cbegin`/`cend`, `begin(n)`/`end(n)`/`cbegin(n)`/`cend(n)`.
- `empty`, `size`, `max_size`.
- Map only: `operator[]` (both key forms), `at` (throws `std::out_of_range`),
  `try_emplace` (4), `insert_or_assign` (4).
- `insert` (value, `P&&`, hint, range, initializer list), `emplace`,
  `emplace_hint`, `erase` (iterator, const_iterator, key, range), `clear`.
- Node handles: `node_type`, `insert_return_type` (map), `extract(key)`,
  `extract(iterator)`, `insert(node_type&&)` with and without a hint, and
  `merge` from any container with the same key and mapped types. The node
  handle is `std::__map_node_handle` over the table's node, so a node
  extracted from a map inserts into a multimap and back.
- `find`, `count` (multi-correct), `equal_range` (multi-correct).
- `bucket_count`, `max_bucket_count`, `bucket_size`, `bucket`.
- `load_factor`, `max_load_factor` (get/set), `rehash`, `reserve`
  (multi-correct).
- `hash_function`, `key_eq`, `swap` (conditional `noexcept`), non-member
  `swap`, `operator==`, `operator!=`. Equality follows [unord.req]/12: whole
  elements for the map, equivalent-key groups compared with `is_permutation`
  for the multimap.
- C++17 deduction guides: all eight [unord.map] forms for each container
  (iterator range, initializer list, and their allocator-extended forms),
  with the [unord.req]/17 non-participation rules for non-iterators,
  non-allocators, and integral or allocator hash arguments.
- `std::pmr::unordered_map` and `std::pmr::unordered_multimap`.

The tests under `tests/stdlib/unordered_map/` exercise these operations:
`unordered_map_basic`, `unordered_map_try_emplace`, `unordered_map_node_handle`,
`unordered_multimap_basic`, `unordered_map_pmr`, `unordered_map_rehash_exception`,
`unordered_map_at_throws`, and `hash_table_smoke` (the adapted table directly).

## Known limitations

- The public `<optional>` is not provided. Node handles use the internal
  `std::__optional` in `detail/utility/optional.h`, which supports the
  allocator subset (nullopt, copy, destroy-and-construct assignment and
  swap). Its move construction falls back to copy.
- Initializer-list *constructors* of both containers currently produce
  invalid WebAssembly (a codegen defect in passing an `initializer_list`
  argument); `insert(initializer_list)` works.
- `std::pair`'s piecewise constructor takes `tuple` arguments by value and
  `std::tuple` of an array reference (`forward_as_tuple("literal")`) loses its
  value. Prefer `std::string` or explicit tuple types.
- `std::tuple`'s copy constructor for non-empty tuples is not supported;
  pass tuples by value or use `std::make_tuple`.
- `max_load_factor(float)` only rejects non-positive values; upstream also
  clamps to the current load factor. N4659 treats the argument as a hint, so
  both behaviours conform.
- Pointer hashing uses 32-bit murmur2 on all targets, so hash values differ
  from libc++ and the standard library of the host. Tests never print raw
  hash values or unordered iteration order.

## Upstream test accounting

- Adapted: `unord.map.cnstr/deduct.pass.cpp` shapes that cppbolt's tuple and
  initializer-list support can express
  (`tests/cxx17/library/unordered_map/unordered_map_ctad.cpp`), the
  `unord.map` operation tests in
  `tests/stdlib/unordered_map/unordered_map_basic.cpp`, node handle and
  merge round-trips (`unord.map.modifiers/*node*`, `merge.pass.cpp`), the
  `try_emplace*`/`insert_or_assign*`/`op_square` shapes
  (`unordered_map_try_emplace.cpp`), `unord.multimap` operations
  (`unordered_multimap_basic.cpp`) and the pmr variants
  (`unordered_map_pmr.cpp`).
- Equivalent: `unord.map.modifiers`, `...lookup`, `...observers` and
  `...swap` are covered by the local tests above rather than ported verbatim.
- Excluded: `std/containers/container.node/` compatibility tests that need a
  second container with a different allocator (the allocator equality
  precondition is not asserted), `unord.hash` (no public `<optional>`), and
  the initializer-list CTAD forms (converting an
  `initializer_list<pair<int, long>>` element to `pair<const int, long>` is
  not applied).
- The adapted table keeps upstream's fancy-pointer-aware node, bucket and
  iterator storage, but only the default allocator is covered by tests.
