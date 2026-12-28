# `<bitset>`

`std::bitset<N>` adapted from LLVM libc++ 23.1.5 (`libcxx/include/bitset` and the trimmed `__bit_reference`/`__bit_iterator` core in `detail/bit/reference.h`), scoped to C++17.

| Area | Supported behavior |
| --- | --- |
| Constructors | Default (all zero), `unsigned long long` value (masked to `N` bits), C-string and `basic_string` forms with position/length and custom zero/one characters, for char-like types (`char`, `wchar_t`, `char16_t`, `char32_t`) gated by `_IsCharLikeType`. Sizes `0`, single-word, and multi-word all work. |
| Element access | `operator[]`: non-const returns the `reference` proxy (`operator=`, `flip()`, `operator~`, conversion to `bool`); const returns the const proxy. `test()` bounds-checks. |
| Modifiers | `set()`/`set(pos, value)`, `reset()`, `flip()`/`flip(pos)`, `operator~`, `&=`, `\|=`, `^=`, `<<=`, `>>=`, `<<`, `>>`. Positional forms throw `std::out_of_range`; `to_ulong`/`to_ullong` throw `std::overflow_error` when a set bit would be lost. |
| Observers | `size()`, `count()`, `all()`, `any()`, `none()`, `to_ulong()`, `to_ullong()`, `to_string()` (including wide char types and custom zero/one characters), `==`, `!=`, `std::hash`. |
| Streams | Insertion writes the `to_string` digits with locale-widened `0`/`1`; extraction collects up to `N` `0`/`1` characters and assigns through the string constructor, setting `eofbit`/`failbit` as upstream. |

Deviations from the upstream text, with identical observable behavior: `bitset` inherits publicly from `__bitset` and the storage typedefs are public (upstream uses protected/private with friends); the out-of-range sites throw `std::out_of_range` directly instead of via `std::__throw_out_of_range`; stream operators live at the end of this header (upstream puts them in `<istream>`/`<ostream>`). C++20/23/26 additions (spaceship comparisons, string-view constructors, iterator algorithms) and the C++23 `__builtin_popcountg` fast path are omitted. Hash values follow upstream's word-xor `__hash_code` and are not portable across libraries.
