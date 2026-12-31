# Standard String (`<string>`, `<string_view>`)

`std::basic_string` adapted from LLVM libc++ 23.1.5 (`libcxx/include/string`) with the stored allocator and the full C++17 (N4659) overload set, instantiated for `char`, `wchar_t`, `char16_t`, and `char32_t` (`string`, `wstring`, `u16string`, `u32string`).

| Area | Supported behavior |
| --- | --- |
| Construction | Default, fill, C-string (with/without length), `basic_string_view`, iterator range, initializer list, allocator-extended forms, and `string(qty, ch, alloc)` — for all four character types, with allocator-aware allocation through `allocator_traits`. |
| Element access | `operator[]` (const and non-const), `at()` (throwing `std::out_of_range`; `<string>` includes `<stdexcept>` itself, and `<string_view>` includes `<stdexcept>` for its `at`/`copy`/`substr` throwing paths), `data()`, `c_str()`, `front()`/`back()`, iterators and reverse iterators. |
| Capacity | `empty()`, `size()`, `length()`, `max_size()`, `capacity()`, `reserve()`, `shrink_to_fit()`, `clear()`. Small strings use an inline buffer; storage layout is implementation-defined. |
| Modifiers | `operator=`, `assign` (all forms), `append`, `push_back`/`pop_back`, `insert`, `erase`, `replace`, `resize`, `swap`. |
| Operations | Comparisons, `compare` family, `starts_with`/`ends_with` are C++20 and omitted, `find`/`rfind`/`find_first_of`/`find_last_of` families, `substr` (throwing), `copy`, `append`/`compare` overloads for views and C-strings. |
| Conversion | `to_string`/`to_wstring` family for arithmetic types, `stoi`/`stol`/`stoll`/`stoul`/`stoull`/`stof`/`stod`/`stold` with position reporting, `hash`, stream insertion/extraction and `getline` helpers. |
| Views | `std::char_traits` for the character types, C++17 `basic_string_view` member surface (literal operators omitted), view→string construction/assignment and conversion, `hash<basic_string_view>`, stream insertion of views. |

Wide and `char16_t` literals participate fully: string literal arrays are emitted at element width, `char16_t` literals encode astral code points as surrogate pairs, and astral `char16_t` character literals are rejected.
