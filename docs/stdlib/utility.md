# `<utility>`

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Headers: `libcxx/include/utility`, `libcxx/include/__utility/exchange.h`
- License: Apache License v2.0 with LLVM Exceptions.

## Supported functionality

- `move`, `forward`, `swap` (single object and array), `move_if_noexcept`.
- `pair` construction, `make_pair`, equality and lexicographic ordering. See `tests/stdlib/utility/pair_relational.cpp`.
- `piecewise_construct`, `integer_sequence` and the index-sequence helpers.
  A function parameter spelled with an alias template such as
  `index_sequence<I...>` deduces like its underlying
  `integer_sequence<size_t, I...>` ([temp.alias]/2).
- `exchange(obj, new_val)`, which replaces `obj` and returns the old value.

The `exchange` test is `tests/stdlib/utility/exchange.cpp`.
