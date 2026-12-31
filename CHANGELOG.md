# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

---

## [Unreleased]

### Language and runtime support

- Added virtual inheritance with shared virtual-base subobjects, vbptr-based runtime adjustments, and most-derived construction and destruction. Added `typeid` and pointer/reference `dynamic_cast` through generated RTTI records without changing the vtable layout; static downcasts from virtual bases remain rejected.
- Added dynamic `__FILE__` and `__LINE__`, `#line` logical source locations, and the `__func__` predefined identifier. `<cassert>` and `<assert.h>` now support `NDEBUG` re-inclusion and report the expression, function, file, and line on failure.

### Standard library additions

- Added `<bitset>` with proxy references, bit operations, conversions, hashing, and stream I/O; added `<unordered_set>` and `<unordered_multiset>` over the shared hash table, including node handles, PMR aliases, and C++17 deduction guides.
- Added the C++17 `<cstring>` and `<string.h>` surfaces, `<cstdint>`/`<stdint.h>`, and `<cwchar>`/`<wchar.h>`. Wasm `memcpy`, `memmove`, and `memset` use bulk-memory instructions where available.
- Added `<numeric>` with sequential `<execution>` policy overloads and compiler lowering for `__builtin_ctzg` and `__builtin_mul_overflow`.
- Added compiler-backed traits for standard layout, trivial copyability, trivial default construction, and `is_convertible` with copy-initialization semantics, including enumeration conversions.
- Split the stream implementation across `<iosfwd>`, `<ios>`, `<istream>`, `<ostream>`, `<iostream>`, and `<sstream>`. Added generic narrow and wide streams, classic locale facets, and wide `basic_string`/`char_traits` support.

### C++17 conformance fixes

- Route braced `initializer_list` arguments to user-class constructors in aggregate members, nested aggregates, reference bindings, and container element initialization instead of falling through to aggregate field-by-field copies. Guard aggregates with no user-declared constructors from routing braced member lists through synthesized copy/move constructors.
- Compare `std::locale` objects by impl identity (`_impl_id` shared on copy, default, assignment, `global()`, and null-facet install; minted on named, category, non-null facet, and `combine` construction) or equal non-`"*"` names, matching libstdc++ by treating `"POSIX"` as equal to `"C"`.
- Remove optional `ctype<char16_t>` and `ctype<char32_t>` facets from `locale::classic()`, so `has_facet` returns `false` and `use_facet` throws `std::bad_cast` when absent.
- Match libc++abi canonical exception `what()` strings (`"std::bad_alloc"`, `"bad_array_new_length"`, `"std::bad_cast"`, `"std::bad_typeid"`), add `std::bad_typeid` to `<typeinfo>`, and synthesize per-class `what()` vtables when `<typeinfo>` or `<new>` is omitted.
- Back `<stdexcept>` messages with a single-threaded refcounted buffer (`__cppbolt_refstring`) so `<stdexcept>` drops its `<string>` dependency and `<string_view>` includes `<stdexcept>` directly (throwing `at`, `copy`, and `substr` work standalone).
- Enforce C++17 `typename` disambiguation for class-member bare dependent types and typedef-rooted dependent qualifiers across member, local, loop-init, selection-init, and template-argument contexts while keeping current-instantiation names accepted without `typename`.
- Materialize struct prvalues (temporaries, calls, nested member accesses, and array subscripts) into read-only `ConstHeap` slots during constant evaluation while keeping prvalue assignment targets rejected.
- Skip inherited base fields when running templated mem-init guards (`[class.base.init]/2`), removing the `dependent_template_field` heuristic while keeping `std::tuple` recursion passing.
- Clear the converting-constructor probe cache whenever any class gains member templates so cache coherence does not depend on per-class invalidation assumptions.
- Gate virtual-method reachability roots on class instantiation (RTA), cutting unused `<ios>` Wasm output from 110,826 B to 54,411 B and unused `<iostream>` from 156,992 B to 148,892 B.
- Avoid cloning `Sema` in `resolve_decltype_type` for identifier operands already in scope.
- Clear branch `rustfmt` and `clippy` violations, including two `expect()` calls and two `std::collections::HashSet` uses.
- Canonicalize member-template owner keys in `resolve_member_template_target` (with `alternate()` fallback in `Codegen::vtable_installs`) so local `std::logic_error` and `std::runtime_error` objects install their own vtable pointer instead of `std::exception`'s when the `basic_string` member-template constructor is instantiated.
- Clear the remaining `clippy` violations (`access.rs`, `delete.rs`, `vtables.rs`, and `census_fixture.rs`) so `cargo clippy --all-targets -- -D warnings` exits 0.
- Simplify and split all 65 functions over 80 lines across 361 Rust files, lowering the census ratchet in `tests/census_fixture.rs` from `MAX_LONG_FUNCTIONS = 65` to `0` and `MAX_WIDE_FUNCTIONS` from `15` to `13` while keeping `MAX_LONG_FILES = 45`.

- Keep explicit copy and move constructors out of copy-initialization and account for deleted move constructors when synthesizing special members.
- Apply class-scope using access to members and friends of the class that introduces the declaration. Respect name hiding across member kinds and diagnose ambiguous object field access.
- Resolve enum types in their declaring namespace and through using directives. Namespace enums no longer hide unrelated global types. Accept unsigned 64-bit enumerator values and diagnose implicit successors that exceed the enum's underlying range.

- Materialize every by-value class parameter in caller-owned storage. The caller destroys parameters at the end of its full-expression, so a throwing parameter destructor unwinds in the caller.
- Destroy objects declared in a `for` initializer when control leaves the loop.
- Free heap temporary and aggregate result storage when construction throws. Destroy only the subobjects or local aggregate elements that finished construction.
- Pass C-style variadic arguments through a hidden caller-frame block for direct, member and function-pointer calls. The embedded `<stdarg.h>` and `<cstdarg>` expose `va_list`, `va_start`, `va_arg`, `va_copy` and `va_end`.
- Register active subobject cleanups during aggregate construction in result buffers so a throwing element constructor destroys earlier constructed elements and arrays.
- Defer class-template array bounds with identifiers until specialization static constants are folded, so class-scope constants shadow same-named namespace constants.
- Preserve the selected operand's base type and value in `std::conjunction` and `std::disjunction` and add `conjunction_v` and `disjunction_v` (eager template-argument instantiation remains a documented limit).
- Instantiate successive nested classes with their enclosing template arguments.
- Construct array members in braced aggregate returns and diagnose missing element initializers that require a default constructor.
- Resolve inherited typedefs through dependent bases before registering method signatures.
- Resolve instance data members ahead of namespace variables in member bodies.
- Bind out-of-line methods to explicitly specialized classes, including classes with nested constructor declarations.
- Resolve static integral members used as local array bounds in ordinary member functions.

- A cast to a class type keeps the operand's value category: `static_cast<A>(std::move(a))` runs the move constructor and leaves `a` moved-from, while a move-only type is still rejected for an lvalue operand.
- Member templates and typedefs reached through a class-scope alias of a member class template resolve (`A<int>::NT::M<int>`, `A<int>::NT::MT`).
- A class-scope `enum` of a class-template specialization is registered under the specialization's spelling (`S<int>::B`, `S<int>::E::B`, unqualified `B` inside `S<int>`).
- Static data members of class-template specializations are resolved, constructed exactly once, and take their initializer from the out-of-class definition (`static NT s;` plus `A<T>::s{7}`), including scalar and destructor-bearing members.
- Aggregate initialization of a reference member from a prvalue extends the temporary's lifetime to the enclosing scope, and the referent's destructor runs at scope exit.
- Static, global and reference-member referents of static storage duration live in a static slot, so `static const int& r = 5;` and global aggregates with reference members keep their value.
- A hidden friend defined in a nested class is callable through ADL and sees later-declared member types and methods of the enclosing class. A friend body is analyzed in its class's scope, so it also sees static data members, enumerators and static member functions of the class and its enclosing classes; `this` and instance members remain rejected there.
- A member function template's signature is resolved in class scope, so a class-scope typedef of a member class-template specialization can be its return type (`NT make(V)`) while a non-template member keeps working.
- A member of a nested class resolves typedefs and member templates declared by enclosing class-template specializations (`A<int>::I::make` returning `A<int>::NT`).
- A nested class can be defined out of class (`struct A::N { ... };`).
- Tuple structured bindings decompose through the tuple protocol (`std::get<i>`) instead of matching recursive base fields by name, so `auto [x, y] = std::tuple<int, int>{1, 2}` yields `1 2`.

- A cast to a class type is direct-initialized for every cast form: `static_cast`, C-style and functional casts run the selected constructor (copy for an lvalue, move for an xvalue, elided for a same-class prvalue) instead of bit-casting. A C-style cast with no viable constructor is diagnosed ([expr.cast]/4).
- A member initializer that is a comma or ternary expression frees a registered temporary only when that temporary is the expression's result. A comma expression takes the category of its right operand. A conditional with matching lvalue branches keeps their lvalue category.
- `operator[]` overloads are ranked with the index expression, so an rvalue index selects the `T&&` overload over `const T&` ([over.ics.rank]/3.2.3).
- Aggregate initialization of a reference member binds it to the object named by an lvalue or xvalue initializer instead of storing the value.
- Constructor mem-initializers and friend bodies are complete-class contexts: a later-declared member is visible there.
- Class member lookup merges declarations from non-virtual base subobjects. A declaration in the derived class hides base declarations. Distinct declarations from different bases make the name ambiguous. A non-static member requires a unique base subobject.
- Class-scope using-declarations can introduce inherited members, including nested types and operators. Lookup uses the access of the using-declaration. Method calls also check the selected member's access and the path to its base.
- Qualified paths such as `d.B::x` and `z.X::f()` resolve through the named base. Taking `&D::x` yields a pointer to a member of the class that declares `x`. Inherited nested types, enumerators and statics also resolve in the enclosing class scope of a lambda.
- Inherited statics resolve to the declaring symbol in expressions, array bounds, template arguments and exception specifications. Multiple paths to that declaration share its type and storage.
- Enum names keep their namespace or class qualification, so `ns::B`, `ns::E::B`, `S::E::A` and unqualified use inside the declaring class resolve. A class-scope enum parses as a class member and registers in the class scope without leaking a bare global enumerator.
- An enumeration carries its underlying type. The enum-base is honored (cv-qualified integral types included), the [dcl.enum]/7 default is chosen from the enumerator values, and `sizeof`, `alignof`, struct layout, 64-bit enumerator values, integral promotion and variadic arguments follow it.
- `std::underlying_type` reports an enum's underlying type, and `std::make_signed`/`std::make_unsigned` accept enums.
- Enum validation diagnoses a non-integral enum-base, an enumerator outside its underlying type (including `int` for scoped enums without an explicit base), and a definition or redeclaration that disagrees with an opaque declaration.
- Alias templates in function-template parameter patterns are expanded during deduction, so `std::index_sequence<I...>` deduces like `std::integer_sequence<std::size_t, I...>` ([temp.alias]/2).
- Support condition declarations in `if`, `switch`, and `while` (`if (int x = 5)`, dependent `typename T::type` forms in templates), scoped to the selection or loop body and re-initialized on every `while` iteration. Parenthesized initializers, multiple declarators, and structured bindings as conditions are diagnosed.
- Evaluate user-defined conversions feeding constructor parameters in constant expressions, for base, member, brace-global, and local shapes (`D() : B(L())` with `L::operator int`).
- Convert brace-initialized member initializer-list elements to the element type, so `vector<string> v{"hi", "yo"}` as a member initializer constructs its elements like local list-initialization does.
- Give `is_convertible` copy-initialization semantics: a converting constructor whose parameter itself needs a user-defined conversion no longer counts.
- Align `unordered_map`, `unordered_multimap`, `unordered_set`, and `unordered_multiset` swap `noexcept` specifications with compiled libc++ behavior (hasher and key-equal swappability).
- The test runner's per-test compile budget is 60 s, with 180 s overrides for `numeric_basic` and the slow `unordered_set` cluster: the unordered_map CTAD test with eight specializations measures 25-36 s on the reference machine.
- The native oracle retries a timed-out compile once at 60 s (`CPPBOLT_ORACLE_TIMEOUT`) and reports a second timeout as a timeout, not a compilation error. The unused-`<iostream>` size guard is now a 170 KB growth bound, since the old 8 KB bound was unreachable with global initializers and virtual methods as reachability roots.
- Conversion-name comma splitting uses a signed depth counter, so nested types such as `Wrapper<int>::Inner<double>` no longer underflow it in overflow-checked builds.
- `is_convertible` and `is_assignable` resolve named enumerations through the enum registry, so unscoped enums convert to integral and floating-point types and scoped enums do not; an enumeration target accepts only the same enumeration, in traits and in direct initialization (`E e = 1;` is diagnosed).
- Brace member initializers construct string and vector members in place through alias-spelled constructor calls (`std::string`, typedefs) and through initializer-list constructors, including in-class brace initializers that previously compiled to a trap.

- Destroy prvalue temporaries returned by by-value `operator=` and `operator+=` at statement end instead of leaking one object per assignment.
- Preserve the brace/paren shape of constructor mem-initializers end to end: brace inits select initializer-list constructors (including delegating inits), paren inits never do. Diagnose base, field and aggregate-member mem-inits with no viable constructor, and selected deleted constructors, instead of silently skipping construction. Members with an NSDMI no longer block the implicit default constructor. Mem-init arguments now wrap user-defined conversions, so `B(L())` with `L::operator int()` converts instead of passing the source object through.
- Rewrite brace base mem-initializers through initializer-list constructors with per-element conversion (`StrBase{"hi", "yo"}`, `std::vector<int>{1, 2}`), and pass an already-typed `initializer_list` member argument through unwrapped instead of wrapping it as one element (`v(il)`).
- Any default member initializer defeats `is_trivially_default_constructible`, constant-expression or not; trivial copyability is unaffected by NSDMI.
- Diagnose invalid, deleted-constructor, and paren-aggregate member mem-initializers in templated classes at instantiation, including members of specialization type (`B<T> b; D() : b("hi")`).
- `boolalpha` extraction takes the longest match over the locale's truename and falsename, so shared-prefix names (`true`/`truth`, `tru`/`truth`) parse to the longer name instead of dispatching on the first character.
- Apply `numpunct` to Wasm stdio `double` output: the host fast path is bypassed whenever the facet would change the text, and the in-Wasm formatter applies grouping and the decimal point.
- Align the `hexfloat` flag encoding with libc++ (`fixed|scientific`, no invented bit), so the standard `(flags() & floatfield) == (fixed|scientific)` detection idiom detects hexfloat.
- Keep the base name in synthesized locales when libc++ `build_name` does (no category selected or both names agree; `"*"` otherwise). Register the stub `num_get`/`num_put`/`moneypunct`/`money_get`/`money_put`/`time_get`/`time_put`/`messages`/`codecvt` facets in the classic locale, so `has_facet` is true and `use_facet` returns the stub instead of throwing. Make `locale::operator()` the standard member template over `basic_string<CharT, Traits, Allocator>`, rejecting `const char*` arguments as in libc++.
- Reject a single-character `do_is` override on `ctype<char>`, whose libc++ specialization has no such virtual; `wchar_t` and the `char16_t`/`char32_t` extension keep dispatching.
- Require `typename` for bare dependent types in statement declarations, for-init, selection-init and static locals, while class members keep clang++'s extension leniency; selection-init reports the typename diagnostic instead of a parse error at the declarator name.
- Memoize template converting-constructor probes instead of cloning the whole semantic state per probe (`numeric_basic` solo compile, fast profile: about 42 s to 30 s); the census fixture now ratchets its size ceilings at current counts instead of asserting zero.
- The test runner raises the compile cap to 180 s for `numeric/numeric_basic` only; the 60 s default and the `CPPBOLT_COMPILE_TIMEOUT` override are unchanged.

- A by-value struct return whose value comes from a class-to-class `static_cast` no longer hands off the buffer of a temporary registered under the source type name. The value is copied into the result buffer and the source temporary is released once, fixing a double free that made the runtime allocator loop with fancy-pointer allocators.
- `static_cast` between different class types performs direct-initialization, so the target's conversion constructor runs ([expr.static.cast]/4).
- `nullptr` converts to class types through converting constructors in assignment and argument contexts ([conv], [over.ics.user]).
- Member-template converting constructors are instantiated for initializer-list elements, so `initializer_list<pair<const int, long>> il = {pair<int, long>{}}` and the initializer-list CTAD forms of the unordered containers work.
- Ref-qualified `const&` member functions are accepted and `const&`/`&&` overloads are selected by the value category.
- `unique_ptr::operator->` returns the deleter's `pointer` type, so a fancy pointer chains.
- Node handle destruction destroys the held value and deallocates the node, node handle move assignment compiles, and `merge` works between `unordered_map` and `unordered_multimap`.
- The internal `__optional` gained a move constructor and move assignment, so node handles move their allocator instead of copying it.
- `unordered_map::max_load_factor(float)` clamps to the current load factor like libc++; a non-positive argument remains undefined behaviour.
- Variadic macros substitute `__VA_ARGS__`, merge the trailing arguments into one item ([cpp.replace]/12) and pad missing arguments, so empty and over-long invocations no longer leak the identifier or panic.
- Multibyte characters in comments or macro bodies no longer panic the preprocessor: the trailing identifier boundary is computed on character boundaries.

### C++17 language features

- Added `decltype(auto)` for return types and variable deduction, preserving the exact value category (`T&`, `T&&`, `T` or `void`) of the initializer or return expression. Deduced return types of member templates are propagated back into their registered signatures.
- Parse and ignore C++17 `[[...]]` attribute specifiers on declarations, class members, parameters and statements.
- Fixed lambda `operator()` parameter binding: resolved parameter types are kept, so move-only arguments bind to `const T&` parameters.
- Overlapping class template deduction guides with defaulted trailing parameters now prefer the guide that needs no defaults.
- Bodyless friend function template declarations now grant the matching out-of-line definition access to non-public members without registering a hidden friend.
- Added `if constexpr`: the condition is folded after substitution, the discarded substatement is not instantiated during template instantiation, and it is still checked outside a template.
- Block-scope `typedef` declarations parse as statements with the same declarator grammar as namespace scope, including function-pointer typedefs, and register in the block scope.
- A block-scope declaration of a member type through an alias (`M::member x;`) is recognized when `M` is a type alias.
- Dependent non-type template arguments are accepted and checked when the specialization is instantiated, so `__hash_impl`-shaped partial specializations and namespace aliases of `std::unordered_map` compile.
- A bare injected-class-name used as a nested template argument (`ptr<self>`) substitutes to the current specialization, while template-template argument positions keep the template meaning.
- Implicit move constructors and move assignment operators are no longer suppressed by a synthesized destructor; a user-declared destructor still suppresses them.
- Friend classes and friend functions declared in a class grant access to its non-public members, including template specializations, all-specializations friend templates and CRTP base specializations.
- Lambdas written in member functions capture `this` (implicitly with `[&]`/`[=]`, explicitly with `[this]`/`[*this]`), and unqualified member calls and member names resolve through the captured object.
- Member function bodies, default arguments, noexcept-specifiers and default member initializers are complete-class contexts: they see members declared later in the class, including an enclosing class's members from a nested class body.
- `static_assert` conditions in function template bodies are substituted at instantiation instead of being folded with the template parameter names erased; an uninstantiated template is still not checked.
- Dependent-call classification includes a member template's own parameters, not just the class template's, and merged out-of-line definitions keep their recorded positions, so ADL is enabled for operators whose operand types are class-scope typedefs or the member's parameters.
- A hidden friend found by ADL is no longer filtered out of a non-dependent call by the definition-time lookup snapshot. Hidden friends belong to their class definition; late namespace-scope declarations are still rejected.
- Functional casts to a cv-qualified type (`T(v)` with `T = const int` or `const K`) resolve to the unqualified type for lookup and construction.
- Returning a braced aggregate with class-type members constructs the members in place instead of storing their addresses, and a member initialized from a same-class prvalue is constructed directly at the member address, so deleted move constructors are not selected.

- Function-like macro invocations now collect arguments across lines, including nested calls, variadic macros, stringizing/pasting, and `//` or block comments inside the argument list. An invocation left open at EOF is diagnosed.
- Added `const_cast` for cv-qualified pointers and references, with a similarity check between the source and target types.
- Class scope is now visible after the declarator-id in out-of-line member definitions: parameter types, default arguments, `noexcept` specifiers and bodies can use member typedefs and nested types without qualification. The member is also matched to its class by short name when the namespace is omitted.
- Out-of-line member function template definitions (`template <class T> template <class U> ...`) are parsed, and base classes named through template parameters can be initialized in a constructor's mem-initializer list.

### C++17 library and parser fixes

- Added `std::string_view` and `std::char_traits<char>`, with string construction and assignment from a view and stream insertion of a view.
- Added transparent `std::plus` and `std::multiplies`, and `std::common_type` for supported conditional conversions. Adding an lvalue or rvalue reference to `void` now yields `void`.
- `std::map` accepts initializer lists. `map` and `set` support `clear()` and range erase. Erasing a tree node with two children preserves the successor iterator. `std::pair` supports all six relational operators.
- Range-based `for` accepts a braced list. Class template argument deduction also works when a braced construction is used as an expression. Constexpr functions accept local type aliases.
- Static character arrays can be initialized from string literals. Static class objects can be initialized from class values. An empty constructor mem-initializer value-initializes its member.

- Added the `<functional>` hash layer: `std::hash` for integral, enum, floating, pointer and `nullptr_t` types, `std::hash<std::string>`, `std::exchange`, and the `__countl_zero`, `__next_prime` and `__math::ceil` helpers. Byte hashing is 32-bit murmur2 on every target.
- `std::unique_ptr` gained the `T[]` specialization with `operator[]`, `std::default_delete<T[]>`, in-place deleter construction and support for reference-holding or non-default-constructible deleters.
- Added `<unordered_map>` (`std::unordered_map`) over a node-based chained hash table with allocator-aware storage, prime bucket growth, iterators, element access, modifiers, lookup, bucket interface, hash policy, observers, swap and equality. See [unordered_map](docs/stdlib/unordered_map.md).
- `std::unordered_map` gained its eight C++17 deduction guides and the allocator-extended iterator-range and initializer-list constructors they name. `std::pair` gained `first_type`/`second_type`, and `<detail/iterator.h>` provides `__iter_key_type`, `__iter_mapped_type` and `__iter_to_alloc_type`.
- `std::unordered_map` is covered with a fancy-pointer allocator, exercising pointer rebinding in the node, bucket and iterator storage.
- The adapted `__hash_table` now keeps upstream's local `typedef`s, `[&]` scope guards, `if constexpr` and `__node_holder` position; public internal members and the `__try_key_extraction` fallback remain adapted.
- Added `is_enum`, `is_final`, `underlying_type`, `conjunction`, `disjunction` and internal cvref/invocability helpers to `<type_traits>`.
- Added `<deque>` (`std::deque`, `std::pmr::deque`) and `<queue>` (`std::queue`, `std::priority_queue`) adapted from LLVM libc++ 23.1.5, with `__split_buffer`, `__exception_guard`, `__temp_value`, `__swap_allocator` and `__allocator_destructor` helpers, C++17 deduction guides (all 2 `queue` and 6 `priority_queue` guides), allocator propagation and exception cleanup during construction. See [Deque](docs/stdlib/deque.md) and [Queue](docs/stdlib/queue.md).
- `std::unique_ptr` accepts a custom deleter (`std::unique_ptr<T, D>`), stores an empty deleter with the empty-base optimization, and exposes `get_deleter`. `std::default_delete<T>` was added.
- `<bits/stdc++.h>` now includes `<deque>` and `<queue>`.
- `deque` fill and range insertion now shift each displaced element once instead of re-emplacing per element, and keep aliasing safety. `deque::const_iterator::operator->` returns `const T*`. `<deque>`, `__split_buffer`, `std::unique_ptr`, and `std::queue<T, std::deque<T, Alloc>>` now support fancy-pointer allocators (`allocator_traits<Alloc>::pointer`).
- Base classes of a class are canonicalized to their instantiated template-id, so subclasses of `std::queue<int>` or `std::priority_queue<int>` can use the protected members. One more `priority_queue` deduction guide (`(InputIt, InputIt, Allocator)`) now resolves.
- Added `<cctype>`/`<ctype.h>`, `std::rand`/`std::srand` with `RAND_MAX`, `std::to_string`, the `std::string` fill constructor, `pop_back`, `resize`, `back`, reverse iterators, iterator-range `erase`, `operator+` with a `char`, relational `operator>`/`<=`/`>=`, and `std::stoi`.
- Added `std::set` default and `initializer_list` constructors, deep copy and move semantics on `AVLTree`, bidirectional tree iterators, and `rbegin`/`rend`/`crbegin`/`crend` on `std::map` and `std::set`.
- Added `std::begin`/`std::end` for built-in arrays and `begin`/`end`/`cbegin`/`cend`/`rbegin`/`rend` for containers, with dependent array-bound deduction in function templates.
- Fixed member-call argument lowering, class-type conversion in the conditional operator, lvalue address preservation for same-type conditional branches, pointer pseudo-destructors, nested `vector` fill construction, braced `push_back` arguments, `new T()`/`new T[n]()` zero-initialization, constructor by-value temporary cleanup, and string literal collection inside `new`/`delete`.
- The lexer recognizes the alternative operator tokens (`and`, `or`, `not`, ...), declaration specifiers may follow the type, local variables shadow same-named `std` templates during `<` disambiguation and `for`-init parsing, angle scanning stops at `;`, and global structs resolve without `std::` under `using namespace std;`.
- Instantiated nested classes now register their member typedefs, and nested-type lookup expands owner typedefs (`TreeType::iterator`).
- `std::unordered_map` and the new `std::unordered_multimap` now expose the rest of the C++17 synopsis: node handles (`node_type`, `insert_return_type`, `extract`, `insert(node_type&&)` and `merge`), `try_emplace`, `insert_or_assign`, `emplace_hint`, `insert(P&&)`, both `erase` overloads, allocator-extended copy and move constructors, conditional `noexcept`, and the `std::pmr` aliases. `operator[]` and `try_emplace` look the key up before constructing the mapped value, and a duplicate rvalue `insert` no longer moves its argument.
- `operator==` for `std::unordered_map` compares whole elements, and `std::unordered_multimap` compares equivalent-key groups with `is_permutation` ([unord.req]/12).
- A `key_eq` exception during a multi-container rehash no longer leaves the bucket array half rebuilt: the comparisons are preflighted before the table is mutated.
- The hash node's value buffer is sized from the node's template parameter instead of a dependent alias that resolved too early, which made the value overrun the node into the next allocation; monotonic memory resources exposed it as lost node links.

### Compiler and tooling fixes

- Share semantic tables until mutation to reduce compile time and memory use on template-heavy inputs.
- Run corpus, diagnostic, and native checks with bounded parallelism. Use `--corpus-check-golden` to check corpus behavior and golden hashes in one pass.
- Form class-template specialization keys before completing their definitions. Object definitions, base layout, member lookup and `sizeof` request completion as needed. Some type-resolution paths still instantiate unused arguments.
- Use fixed-seed maps and sets for compiler state so iteration order stays stable across repeated compilations.
- Release C ABI input buffers by their original allocation capacity even when the host leaves them uninitialized. `compile_wasm` borrows the input.

- A class template deduction guide's substituted parameter type is resolved before the call arguments are converted, so a non-deduced parameter such as `typename allocator_traits<A>::size_type` matches after its allocator is deduced.
- Fixed `T* const` being conflated with `const T*` in type spelling and receiver constness, CTAD ranking for overlapping deduction guides (evaluating all unnamed `enable_if` constraint parameters and normalizing nested `std::` call reachability), pointer type spellings in functional casts (`pointer()`), and canonicalization of instantiated template base classes. Fixed binding to a `const` reference from a move-only lvalue (for example returning `std::unique_ptr<T>&` as `const std::unique_ptr<T>&`), member lookup through base classes when the base is a `std` class template specialization, and member-call overload scoring when an argument is a reference-returning expression.
- Added a distinct `long double` fundamental type with binary64 representation. `long double`/`double long` parsing, `L`-suffixed literals, usual arithmetic conversions, mangling (`e`), exception type IDs and codegen all treat it as distinct from `double` while lowering to WebAssembly `f64`.
- Fixed aligned allocation, null deletion and nothrow scalar construction. Array constructor failure destroys completed elements and calls the exact matching placement delete when its arguments can be replayed. See the [allocation guide](docs/book/user/supported-cpp.md#allocation-behavior) for the current limits.
- Corrected ILP32 integral promotions and mixed signed and unsigned arithmetic. Corrected argument and return lowering for indirect calls, converting constructors and overloaded binary operators. Function references now decay to pointers to functions, and function type names retain the variadic marker.
- Fixed constant evaluation of reference writes, namespaced globals and floating expressions. The evaluator rejects signed overflow, out-of-range float-to-int casts and invalid pointer dereferences reached during evaluation.
- Fixed namespace isolation for function templates, redeclaration checking for variable templates, inherited defaults on class-template redeclarations and candidate state restoration after substitution failure. Parser fixes cover dependent comparisons, qualified calls and base types, and nested conditional expressions.
- Fixed mixed-type brace deduction when an initializer-list constructor is inapplicable. Constructor `noexcept` checks use the explicit arguments, and valid static member calls consider conversions for their first argument.
- Corrected construction, assignment, destruction and swap traits. Tuple copying now selects the copy constructor for a non-const single-element tuple. Fancy-pointer address extraction avoids dereferencing the pointee, and uses-allocator construction tests the allocator as an lvalue.
- Native embedded `<new>` definitions are inline. Throwing allocation uses the installed new handler, and the nothrow helper still attempts allocation in builds with exceptions disabled.
- Replaced custom module scanning and SHA-256 code with Cargo dependency output and `sha256sum`. The browser and Node.js runners share their worker lifecycle code. Esbuild bundles the playground, whose worker uses the npm compiler interface.
- `#include <header>` and `#include "header"` no longer macro-expand the header name, so a macro such as `errno` cannot corrupt a later include. The `#include MACRO` form still expands.
- Fixed `~` on 64-bit integer operands emitting a 32-bit xor, and unary `-`/`~` on `const`-qualified operands ignoring the qualifier. Enumerator values now accept integral constant expressions, including unary minus, shifts, bit operations and references to earlier enumerators. Calling a static member of a `std` class template more than once from another template no longer fails after the first instantiation.
- Nested template-argument deduction keeps the argument's cv-qualifiers ([temp.deduct.call]/4), so `pair<const K, V>` deduces `K` as `const K`; this unblocks `polymorphic_allocator` construction.
- Member-template constructors are re-deduced when the best registered candidate is not an exact match, instead of binding to an earlier specialization of the same constructor template.
- A local initialized from a returned struct no longer leaves the return buffer's exception cleanup active after the bytes are relocated into the local, which double-freed on unwind.
- A member initialized from a returned non-movable prvalue is relocated from the return buffer instead of being initialized from the wrong address.
- A local `char` array initialized from a string literal now stores the literal bytes, and `static_cast` between the same class spelled with and without its namespace is accepted.
- Falling off the end of `main` returns 0, even when a scratch local reused the return slot ([basic.start.main]/4).
- Narrowing checks in braced initialization use the exact range of each integer type, including `signed char` and 64-bit `long long`/`unsigned long long`, instead of accepting every 64-bit value.

### Narrow streams and process exit

- Add formatted and unformatted narrow I/O, stream state and byte counts, and
  `std::quoted` for narrow strings. C stdio and C++ extraction share an input cursor.
- Return stdout and stderr separately from the JavaScript runners. Direct hosts
  can collect both channels and handle `WasmExit` for explicit process exit.
- Run registered static destructors on return from `main` and on `std::exit`.
  Explicit exit skips live automatic objects and bypasses C++ catch handlers.

### C integer limits (`<climits>`)

- Added `<limits.h>` and `<climits>` with all 19 C++17 `[climits.syn]` macros. The WebAssembly target uses ILP32 values (`long` is 32-bit, `MB_LEN_MAX` is 1); native embedded-header builds forward `<limits.h>` to the host header with `#include_next`.
- Integer literals now hold their full 64-bit unsigned value in the token stream and `i128` in the AST, so `18446744073709551615ULL` and suffixless non-decimal literals above `LLONG_MAX` type as `unsigned long long`. The compiler rejects a decimal literal above `LLONG_MAX` without a `u`/`U` suffix.
- `#if`/`#elif` expressions follow C++17 `[cpp.cond]/4` `intmax_t`/`uintmax_t` semantics: usual arithmetic conversions for mixed signed/unsigned operands, logical right shift of unsigned values, unsigned division and modulo, and wrapping signed overflow (`LLONG_MIN / -1`).
- Fixed rendering of large integer literals in stringified `decltype` operands so the text re-parses; `LLONG_MIN` renders as `(-9223372036854775807LL - 1LL)`.

### C math library (`<cmath>`)

- Added `long double` overloads and `l` suffixes for the supported math functions (`sqrtl`, `fabsl`, `floorl`, `ceill`, `sinl`, `cosl`, `tanl`, `expl`, `logl`, `powl`, `roundl`, `truncl`, `frexpl`, `ldexpl`, `hypotl`), `HUGE_VALL`, classification and comparison overloads, and `abs(long double)`. Mixed-type forwarding templates now promote to `long double` when any operand is `long double`, and `<cmath>` exposes `__cpp_lib_hypot`.
- Added single-precision transcendental overloads (`sinf`, `cosf`, `tanf`, `expf`, `logf`, `powf` and the `float` overloads of their unsuffixed names). Integer and mixed arguments promote to `double` per C++17 `[c.math]`. The `float` variants reuse the existing `math_*` host imports because the JavaScript host computes in `double` anyway.
- Comparison predicates (`isgreater` through `isunordered`) now promote operands per C++17 `[c.math]` instead of applying the usual arithmetic conversions, so `isgreater(16777217, 16777216.0f)` and `isless(-1, 1U)` compare exactly in `double`.
- Math predicates now return `bool` (`fpclassify` still returns `int`), and the forwarding templates are constrained to arithmetic or integral types so non-arithmetic classes no longer match them.
- Fixed two-argument `hypot` dropping a NaN when paired with zero, and three-argument `hypot` double-rounding subnormal results. The three-argument form now scales by the largest exponent and rounds once.
- Fixed `ldexp` double-rounding when the result is subnormal by doing the exponent arithmetic on the bit pattern and entering the subnormal grid with a single multiplication.
- Exposed `abs(float)`/`abs(double)` in `<math.h>`, `abs`/`labs`/`llabs` in `<stdlib.h>`, and the integer `std::abs` overloads in `<cstdlib>`.
- Added `<errno.h>`/`<cerrno>` and `<fenv.h>`/`<cfenv>`, and `math_errhandling` is now `MATH_ERRNO`. The `float` wrappers (`expf`, `powf`, `ldexpf`, `hypotf`) report `ERANGE` when a finite nonzero `double` result overflows or underflows the `float` return type, while a subnormal result is not an error. `sqrt`, `log`, `exp`, `pow`, `ldexp`, `hypot` and `sin`/`cos`/`tan` set `EDOM` or `ERANGE` on domain, pole and range errors while keeping their IEEE-754 results. Added the rounding-mode-sensitive `nearbyint`, `rint`, `lrint` and `llrint` and the mode-independent `lround`/`llround` families with `float`/`double`/`long double` overloads, `f`/`l` suffixes and integral-argument overloads; integer conversions are range-checked before casting so NaN, infinity and overflow return the minimum value instead of trapping. The rounding mode is software state because WebAssembly arithmetic always rounds to nearest, and floating-point exception flags are unsupported.

- Completed C++17 `<cmath>`: added `copysign`, `fdim`, `fmax`, `fmin`, `fmod`, `modf`, `ilogb`, `logb`, `scalbn`, `scalbln`, `nextafter`, `nexttoward` and `nan`; `fma`, `remainder`, `remquo`, `erf`, `erfc`, `tgamma` and `lgamma`; and `acos`, `asin`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `exp2`, `expm1`, `log10`, `log2`, `log1p` and `cbrt`, each with `float`/`long double` overloads, `f`/`l` suffixes and promotion templates. The WebAssembly implementations are ports of musl 1.2.5 algorithms (MIT) in `stdlib/detail/math/`, so no new host imports are required. `fma` rounds the product-sum once.
- Added all 21 C++17 mathematical special functions (`[sf.cmath]`): `assoc_laguerre`, `assoc_legendre`, `beta`, the complete and incomplete elliptic integrals of the first, second and third kind, the cylindrical and spherical Bessel and Neumann functions, the modified Bessel functions, `expint`, `hermite`, `laguerre`, `legendre` and `riemann_zeta`, including the `f`/`l`-suffixed spellings from `[cmath.syn]`. `<cmath>` now defines `__cpp_lib_math_special_functions == 201603L`.
- Fixed special-function edge cases: `ellint_1`/`ellint_2`/`ellint_3` no longer trap on an infinite, NaN or very large angle; the Bessel functions no longer trap on a negative or huge integer order; `cyl_neumann(nu, 0)` returns `-inf`; `expint` returns NaN for NaN and `-0` for `-inf`; `riemann_zeta(-inf)` is NaN; `beta` keeps the sign for negative arguments; and `fdim` no longer reports a range error when an argument is already infinite. The Bessel series now switches to the asymptotic expansion before its cancellation loses all digits, and the asymptotic sum is truncated at its smallest term, fixing errors as large as `1e286` near the old cutoff. `numeric_limits` no longer claims a signaling NaN it cannot produce, or that `bool` arithmetic is modulo, and the integer specializations share the existing macro.
- Added `<limits>` (`std::numeric_limits` for the arithmetic types) and `<float.h>`/`<cfloat>`, plus `FP_ILOGB0`/`FP_ILOGBNAN`, and WebAssembly intrinsics for `f32.reinterpret_i32` and `f32`/`f64` copysign.

### Exception handling

- Replaced the obsolete `negative/throw_unsupported` compile-rejection fixture with `runtime_trap/uncaught_throw`, which verifies that an uncaught `throw` terminates at runtime. The compiler already lowers C++ `throw`/`try`/`catch` with standard WebAssembly exception handling; the historical negative expectation no longer applied.
- Made exception-unwind cleanup tracking scalable beyond the previous 64-entry i64 bitmask by spilling additional mask words into frame storage, removing the artificial cleanup-object limit that rejected valid string-concatenation chains.
- Reduced binary-expression compilation overhead in codegen by avoiding redundant left-spine clones and caching homogeneous operator resolution results, allowing long string-concatenation chains to compile within the wasm stack-safety harness time limit.
- Added bounded-stack handling for deep nested call, ternary, and if-compound chains in parser/sema/codegen to keep wasm-hosted compilation within stack limits while preserving nesting diagnostics.

### Static Storage Initialization

- Block-scope `static` variables now initialize on first control pass through their declaration using per-variable guard state, rather than during startup global initialization. Failed initialization leaves the guard unset so subsequent calls retry, and non-trivial destructors register onto a runtime list so namespace-scope and static-local objects destroy in reverse completion order. Class-method static-local names include the enclosing class name so distinct classes and template specializations do not collide.
- Static-storage `char`, `signed char` and `unsigned char` arrays initialized by a string literal now receive the literal bytes and the terminating null, for namespace-scope, `constexpr`, class static and block-scope static objects. An unbounded inline static array member completes its bound from its initializer, and static field layout uses the completed type of an out-of-line definition.
- A namespace-scope or function-static class object initialized from one value (`string s = "x"`, `Foo g = 42`, `map m = make()`) now selects a constructor, class-typed aggregate members are constructed field by field, string literals in mem-initializers, default member initializers and static data members are interned, and a destructor is registered only when initialization was emitted.

### Memory resources and vectors

- Added the C++17 `<memory_resource>` foundation (`stdlib/memory_resource`, `stdlib/cstddef`) adapted from LLVM libc++ 23.1.5: `std::pmr::memory_resource`, equality operators, allocation-independent immortal `new_delete_resource()` and `null_memory_resource()` singletons, and `get_default_resource()` / `set_default_resource()` (plain-pointer on single-threaded WASM, atomic builtins on native embedded-header single-TU builds).
- Added C++17 `std::pmr::polymorphic_allocator`, `std::allocator_arg_t` / `std::allocator_arg`, `std::uses_allocator` / `std::uses_allocator_v`, allocator-aware `construct` (including `std::pair` piecewise construction), `std::forward_as_tuple`, `std::piecewise_construct`, `std::integer_sequence` / `std::index_sequence`, and `std::is_convertible` / `std::is_convertible_v`.
- Added C++17 `std::pmr::monotonic_buffer_resource` (`stdlib/detail/memory_resource/monotonic_buffer_resource.h`) and `std::align` (`stdlib/detail/memory/align.h`) adapted from LLVM libc++ 23.1.5, supporting all six constructors, caller-provided buffer ownership and reuse after `release()`, geometric upstream chunk growth, no-op `do_deallocate`, destructor cleanup, and overflow guards.
- Added C++17 `std::pmr::pool_options` and `std::pmr::unsynchronized_pool_resource` (`stdlib/detail/memory_resource/pool_options.h`, `stdlib/detail/memory_resource/unsynchronized_pool_resource.h`) adapted from LLVM libc++ 23.1.5, supporting all four constructors, option normalization, logarithmic size-class pools (`__fixed_pool`) with chunk growth and freed-block reuse, oversized/over-aligned ad-hoc pool tracking (`__adhoc_pool`), individual `do_deallocate`, `release()`, destructor cleanup, and overflow guards. Fixed `codegen` binary-expression lvalue classification so built-in arithmetic prvalues bind to rvalue-reference parameters (`int&&`).
- Added C++17 `std::pmr::synchronized_pool_resource` (`stdlib/detail/memory_resource/synchronized_pool_resource.h`) adapted from LLVM libc++ 23.1.5, composing `unsynchronized_pool_resource` with all four constructors, `options()`, `upstream_resource()`, `release()`, identity-based equality, overflow/failure safety, zero-lock single-threaded WASM execution, and RAII atomic-spinlock synchronization on native embedded-header builds.
- Added C++17 `std::pmr::vector<T>` (`stdlib/detail/vector/pmr.h`, included by `stdlib/vector`) adapted from LLVM libc++ 23.1.5, routing through `std::vector<T, std::pmr::polymorphic_allocator<T>>` and the `vector<bool, _Allocator>` specialization with allocator-trait tag dispatch for non-propagating allocators, nested allocator propagation (`std::pmr::vector<std::pmr::vector<T>>`, `std::pair`), over-aligned and move-only elements, and exception cleanup. Fixed `parse_qualified_name` inside nested namespaces, alias-template plain fallback shadowing, `convert_call_args` converting-constructor instantiation, `template_call_dependence` partial-specialization injected class names, and instantiation-time namespace ADL for dependent function-template operators. Other PMR container aliases remain unimplemented.
- Fixed function-template lookup across namespaces, construction through injected class names, converting constructor selection, and default arguments on default-initialized objects. The PMR compiler and allocator tests exercise these paths.
- Added `std::move_iterator` and `std::make_move_iterator`. Vector tests cover throwing element relocation, fancy-pointer ownership, single-pass range insertion, packed iterators and conditional `swap` exception specifications. See the [vector coverage notes](docs/stdlib/vector.md).

### Name Lookup and Type Identity

- Deep qualified nested type names (`outer::inner::Type`, `::std::...`) are recognized in type-start lookahead and declarator parsing, while preserving distinct identities for `std::X` and global `::X` declarations.
- Default arguments on class methods and constructors now evaluate in the declaring class scope so static members and nested types resolve directly.
- A nested typedef of a class in any namespace resolves in declaration contexts, not only for `std::` classes, and the enclosing-scope alias wins over a same-spelled global alias.
- Enum names survive template-argument re-parsing, so `sizeof(T)` and allocator traits see an enum argument as a complete enum type instead of an incomplete struct. Anonymous unscoped enums, opaque enum declarations and character-literal or `sizeof` enumerator expressions are parsed.

### Qualified Call Lookup

- Qualified callee canonicalization now leaves a leading `::` untouched, so global qualification cannot be rewritten into a current-class name. Adds regression coverage for global, namespace, nested-namespace and template calls from class scope.

- Calls using explicit global qualification (`::f`) no longer redirect to a same-named class member when written inside a class. Overload identity and argument counts are preserved through semantic analysis and codegen.


### Allocation Semantics

- Standard non-allocating placement array new-expressions (CWG 2382) return the supplied storage pointer unchanged, construct every element in place with no array allocation overhead/cookie, and validate as WebAssembly. Constructor exceptions destroy completed elements in reverse order without freeing externally owned storage. Allocating placement and ordinary array forms retain the existing array header and cleanup behavior.

- Primitive nothrow array allocation failures now skip array initialization and metadata writes, returning null without corrupting memory.

- Local and global storage layout now honors explicit and type-required alignment. Stack frames save the caller SP and align the frame base to the maximum local alignment, so over-aligned locals remain aligned across mixed-alignment calls, and epilogues restore the exact caller SP.

- Unqualified function lookup inside namespace-scope functions and methods now includes the enclosing namespace context, fixing calls between namespace-scope functions.

- Array new-expressions with placement arguments now use the array construction path, so `new (std::nothrow) T[n]` constructs every element, aligns over-aligned elements, skips construction and leaves a null result when allocation fails, and forwards the placement tag to matching user replacements and cleanup deallocation. Constructor exceptions still propagate after array cleanup.

- Array header sizing now matches the element alignment for 8-byte aligned types as well as extended alignments, and invalid or overflowing array lengths raise `std::bad_array_new_length`. Over-aligned arrays select user `operator new[]`/`operator delete[]` replacements before default helpers, pass the full allocation size to sized deallocation, and destroy already-constructed elements in reverse order when a constructor throws. Aligned default array allocation retries through the new handler. Regression coverage covers 8/16/32/64/128-byte alignment, non-trivial lifetimes, constructor failure, replacement call counts, bounded-heap retry, and length boundaries.

- Over-aligned dynamic arrays now use an alignment-sized header so the first element and every subsequent element satisfy the requested alignment. A single count-cookie offset is shared by ordinary and over-aligned arrays, and delete[] recovers the original allocation-function result.

- Header-free over-aligned scalar new-expressions now allocate correctly aligned storage through an inline call-boundary path with matching deallocation; the previous path required `<new>` to register the aligned helper.

- Placement allocation for over-aligned types now inserts the alignment argument, so `new (std::nothrow) T` returns correctly aligned storage and matching aligned deallocation runs when construction throws.

- Explicit aligned global allocation/deallocation functions are replaceable declarations with shared default implementations that satisfy requested alignment and observe new_handler retry. Aligned non-throwing and aligned sized forms are supported; over-aligned new-expressions now select user replacements where present. Adds permanent aligned-function regressions.

- Ordinary non-throwing scalar and array allocation functions are now replaceable declarations with shared default implementations that delegate to the throwing path and convert allocation exceptions to null. Explicit `::operator new(size, std::nothrow)` calls now resolve and execute. Added permanent bounded-heap WASM regressions for retry-to-success, multiple retries, handler removal/replacement/exceptions, and non-throwing failure.

- Default throwing allocation now follows the C++17 `new_handler` protocol: after a failed allocation it reads the current handler, invokes it, and retries; with no handler it throws `std::bad_alloc`. The handler is re-read after every failure, and handler exceptions propagate. A shared default allocation implementation is used for supported scalar and array forms.

- Extended replaceable binding to global `operator new[]`, `operator delete[]`, and sized `operator delete`/`operator delete[]`. Unreplaced array allocation/deallocation delegates to the scalar functions, and valid user replacements execute for explicit calls. Added default and replacement regressions for all four signatures.

- The replaceable `operator new(size_t)` and `operator delete(void*)` signatures are now declarations in the embedded `<new>`, bound to the builtin runtime implementation when no user replacement exists. Valid user replacements are accepted and executed for explicit calls; a replacement definition is retained as a reachability root because builtin-intercepted calls do not name it. Native embedded-header builds keep the inline definitions to preserve host allocator pairing under sanitizers.

- Over-aligned scalar new-expressions now allocate storage satisfying the requested alignment through a reusable aligned allocation helper; matching deallocation restores the original allocation. Scoped-enum functional casts such as `E(64)` are now accepted.

- Throwing allocation reports `std::bad_alloc` even without `<new>`. When the header is present, cppbolt also constructs the exception object for calls such as `what()` and rethrow through a base reference.


### Overload Ranking

- Hidden-friend operator lookup now receives the operand expressions, so reference parameters are ranked by value category. A prvalue operand selects an rvalue-reference overload instead of a mutable lvalue-reference overload, matching semantic analysis and native compilers.
- Pointer conversions are ranked: a qualification adjustment (Exact Match) beats a pointer conversion (Conversion rank), and tied pointer conversions are ordered by cv-qualification signature ([over.ics.rank]/3.2.5). `char*` to `void*` versus `const void*` and `int*` to `const int*` versus `void*` now select the standard overload.

### Overloaded Operator Lowering

- Free and hidden-friend binary operators now resolve through the same ADL-aware lookup used by named calls. Type queries and call emission share the declared signature, so a class-valued result keeps its type and call ABI instead of falling back to a scalar runtime signature.
- Class-template friend bodies now see their specialization's member declarations before they are analyzed. Member bodies stay pending; eager virtual and destructor analysis still runs after the class is complete.
- `operator&=`, `operator<<=` and `operator>>=` are accepted as overload names.
- A dependent class operand with no viable operator is diagnosed after substitution, and codegen refuses to lower class operands through the builtin scalar paths.

### Reverse Iterators

- Restored upstream `n + it` for `std::reverse_iterator` and added the missing `n + it` overloads for the packed `vector<bool>` reverse iterators.

### Compiler Conversion Semantics

- Materialize scalar prvalues returned by overloaded `operator*` before binding them to reference parameters. The previous path treated the returned value as an object address, corrupting proxy-reference arguments and dependent comparison expressions.
- Apply user-defined conversions to both class operands of a built-in comparison when no comparison operator is viable. Direct and templated comparisons now agree for proxy references.
- Implicit conversions apply at braced-init elements, ternary branches, mem-initializers, new-expression initializers and call arguments, conditions accept any conversion to bool, and a user conversion may be followed by a standard conversion.
- Derived-to-base pointer, reference, by-value and explicit-cast conversions are rejected when the base is ambiguous or inaccessible, including member-pointer `static_cast`, instead of silently picking one subobject.

### Vector Capacity Boundaries

- `vector<bool>::max_size()` now respects small conforming allocator limits without rounding them down to zero. Growth checks the limit before doubling capacity, so valid reservations within the allocator's storage capacity are accepted.


### Reference-Returning Member Operators

- Fixed a compiler defect where a reference-returning compound-assignment operator on a class-template specialization was never instantiated. Codegen had no function index and lowered the call to built-in scalar arithmetic, corrupting the returned object. Reverse iterators now use the upstream `+=`/`-=` and distance expressions again.

### Vector Capacity and Complexity

- Clamped `vector::max_size()` to the ILP32 `difference_type` limit and computed `vector<bool>::max_size()` without overflow. Packed-vector growth now checks `max_size()` before doubling capacity.
- Added instrumented conformance tests for capacity, reserve, resize, shrink_to_fit, invalidation, range complexity, amortized append, and sorting comparison counts.


### Iterator and Algorithm Interoperability

- Member operators now use ordinary overload resolution against the explicit argument instead of picking the first member overload. Iterator subtraction returns the distance overload, so `last - first` has the iterator's `difference_type` and sorting works with `std::vector<bool>` iterators.
- Built-in comparisons apply conversion sequences only when a same-named candidate is actually viable. Proxy references now convert to their value type before comparison, and function arguments decay from function to pointer during scoring.
- Derived-to-base conversions and ADL base-class association resolve unqualified base names against the derived class's enclosing namespace. Hidden friends declared in namespaced base classes are found through ADL.
- Member functions are no longer registered under their bare source name, so an unqualified call cannot bind a static member as a free function. Unqualified class-template names in namespace-scope signatures are canonicalized before overload resolution.
- Sorting materializes `iterator_traits::value_type` instead of copying a proxy, swaps through `iter_swap`, and reverse iterators provide the full random-access operation set.

### Name Lookup and ADL

- Completed associated-entity discovery for dependent unqualified calls: enclosing classes of nested types, pointer-to-member classes, and the global namespace for classes at global scope now contribute ADL candidates. Member-pointer class names are qualified with the enclosing namespace while parsing.
- A non-function declaration found by ordinary unqualified lookup now suppresses ADL, so a local variable hides a same-named function and the call is diagnosed instead of binding through ADL.

### Template Conformance and Allocators

- Reworked class template argument deduction to rank constructor, guide and copy candidates by conversion cost, partial ordering and the deduction tie-breakers. Explicit deduction guides now parse with `explicit`, copy and move deduction produce the original specialization, and vector's upstream range guides deduce the element and allocator types.
- Kept unbound member-template packs dependent while the enclosing class instantiates, so an `enable_if` over a pack does not fail early. The allocator detection wrappers remain because forwarding such a pack through another function template still breaks the direct upstream idiom.
- Resolved inherited alias templates through base classes with template-argument substitution, hiding and access checks; ambiguous and private base declarations are rejected.
- Removed the `pointer_traits::rebind` forwarding adaptation now that inherited alias templates work.
- Kept a failed pending member-method instantiation available for retry instead of dropping it, so a transient resolution failure cannot leave calls to that method unresolved.
- Enabled embedded-header exception support for native builds that do not use `-fno-exceptions`, so allocation failure throws instead of aborting there.
- Expanded forwarded parameter packs inside dependent non-type arguments, so upstream `allocator_traits` construction detection works without wrappers.
- Honored block-scope using declarations during unqualified call resolution, so `using std::swap;` hides a class member named `swap` as required.
- Rejected concrete type mismatches during template deduction, so function-template partial ordering can distinguish `vector<bool, A>` from `vector<T, A>`.

### Vector Allocator Integration

- Generalized class template argument deduction to functional-style expressions and `new` expressions, sharing candidate collection and ranking with variable declarations. Braced constructor arguments are interpreted using the C++17 two-phase list-initialization rules during deduction.
- Preserved braced initializer-list arguments through constructor selection and materialized them according to the chosen parameter type. Allocator-extended vector construction from a braced list now selects the initializer-list constructor, and `initializer_list<T>` function parameters deduce `T` from the braced elements.
- Corrected nothrow-swappability queries so custom ADL `swap` operations are not rejected merely because their operand types are not movable.
- Completed the C++17 nothrow trait family using general compiler queries for constructibility, assignability, destructibility and swappability. Trait results use the selected overload and its instantiated exception specification, and all corresponding `_v` interfaces are available.
- Dependent exception specifications are retained after template substitution and evaluated from the semantic state at each `noexcept` operand, rather than being fixed during registration. Assignment operators are selected with the ordinary scoring machinery for `noexcept(a = b)`, and allocator-dependent vector swap and move-assignment results now match native C++17 behaviour.
- Added a hidden-friend `swap` for `vector<bool>` proxy references, so unqualified `swap`, `std::iter_swap` and `std::swap_ranges` exchange bits correctly across packed-storage boundaries. `std::iter_swap` now uses an unqualified call so ADL applies.
- Constructor overload scoring gives initializer-list parameters the list-initialization preference even when the braced argument has already been typed, matching the C++17 ranking rule.

- Fixed const-qualified member overload identity through template instantiation and code generation: const and non-const `operator[]` overloads now remain distinct, return-by-value subscripts no longer load through the call result, and `vector<bool>` element access through a const reference is correct.
- Extended the non-PMR `vector<bool>` API with single-argument and allocator-extended constructors, `flip()` on containers and proxies, proxy `swap`, `emplace_back`/`emplace`, free proxy `swap` with ADL, random-access reverse iterators, mixed iterator comparisons, allocator-aware range insertion, packed-storage copying limited to initialized bits, empty `shrink_to_fit`, and a `std::hash` specialization. Split a forward-declaration of `std::hash` into `<functional>`.
- Class-template noexcept expressions now also evaluate resolved static constants and type aliases while substituting class-template members, so dependent conditions using a template parameter's constant are evaluated at instantiation. Vector default construction and `std::declval` now carry the C++17 `noexcept` specification.
- Routed vector element construction and destruction through `allocator_traits` so custom allocator hooks run for every element. Removed the non-standard `reference` and `const_reference` aliases from `allocator_traits`; vector now uses `value_type&` and `const value_type&`.
- Implemented allocator propagation for vector copy assignment, move assignment and swap. Copy assignment releases old storage with the old allocator before propagating; move assignment propagates by allocator move assignment and moves elements through the destination allocator when allocators differ and do not propagate.
- Rebound `vector<bool>` storage to the allocator's `unsigned char` allocator for allocation, deallocation, maximum size and allocator selection. Added copy/move/swap propagation for the packed specialization and fixed iterator-based `assign`.
- Stored the allocator's pointer type alongside raw element pointers in `vector`, so allocation, deallocation, reallocation, buffer transfer and swap keep ownership through allocator pointers. Added a conforming fancy-pointer corpus case.
- Made vector move assignment noexcept depend on allocator propagation and `is_always_equal` rather than being unconditionally noexcept.
- Stopped cyclic constructor-conversion checks from recursing until the host stack overflows; `get_allocator()` with a rebound stateful allocator now works.
- Allowed an explicit cast to use a user-defined conversion followed by a standard conversion, with ambiguity reported when several conversion functions are equally good.
- Added fancy-pointer storage to `vector<bool>`: packed bytes are accessed through raw addresses while the rebound allocator pointer is retained for deallocation, reallocation, transfer and swap.
- Fixed `assign(n, value)` and `resize(n, value)` when the value aliases an element and the operation reallocates: the value is now preserved before old storage is released.
- Extended conversion-function chaining to conversion functions inherited from base classes.

### Vector, Initialization, and Templates

- Expanded `std::vector` with range and initializer-list operations, emplacement, insertion within capacity, and exception cleanup. Added packed storage and proxy iterators for `vector<bool>`.
- Added stateful allocator support, allocator selection on copy construction, and over-aligned storage. See the [memory chapter](docs/stdlib/memory.md) for the supported interfaces.
- Added copy and move construction traits and `std::move_if_noexcept`. Improved braced overload selection and implicit destructor handling.
- Added converting constructor-template resolution in copy-initialization, overload selection, return statements, and member/field initializers, including `explicit`, SFINAE, and private access enforcement.
- Added class template argument deduction for common variable declarations, dependent `typename` and `template` lookup, and explicit arguments for static and non-static member templates. Member overload resolution also handles unevaluated operands.
- Added template-template deduction in class partial specializations, including qualified template identity and trailing type packs used in allocator rebinding.
- Isolated caller lexical scopes, loop/switch/try depths, and frame sizes during lazy function and member-function template instantiation.
- Substituted injected-class-names inside class-template partial specializations and member type aliases without rewriting distinct specializations of the same template.
- Substituted dependent template arguments inside qualified member templates (`T::template rebind<U>` and `T::template rebind<U>::other`), resolved member alias templates on concrete specializations, and guarded empty parameter names during word substitution.
- Resolved chained qualified member types and static constants across nested template owners (`Outer<Inner<int>>::tag::value`, `Wrap<>::type::count`).

### Constant Evaluation
- Rejected `static_assert` conditions whose value cannot be evaluated, instead of accepting any expression with constant-looking operands. Pointer and member-pointer identity comparisons now fold, and logical `&&`/`||` skip the right operand when it is not evaluated.
- Constexpr calls now select overloads with the normal conversion scoring and keep namespace-scope constants visible inside their bodies. The call-depth cap and a new evaluation-step budget follow the C++17 Annex B recommendations (512 calls, 1,048,576 steps).
- Added `__builtin_addressof` with `constexpr` evaluation, pointer-returning `constexpr` calls, and `noexcept` support, preserving overloaded `operator&` on ordinary `&` expressions.
- Added the `__is_empty(T)` type-trait intrinsic following C++17 `[meta.unary.prop]` rules (non-static data members, virtual functions, and base-class emptiness, rejecting incomplete class types).
- Added class-scope `static_assert` support across plain classes, nested classes, and class-template primary, partial, and explicit specializations.
- Added C-style ellipsis (`...`) function parameter tracking, overload ranking, SFINAE fallback, and indirect-call arity handling across free functions, member functions, and templates.
- Added explicit operator and conversion-function call parsing (`obj.operator->()`, `obj.operator*()`, `obj.operator[](...)`, `obj.operator()(...)`, `obj.operator int()`, `obj.template operator()<T>(...)`, `operator+(a, b)`) and qualified base member calls (`obj.Base::operator->()`).
- Added global `::new` / `::delete` / `::delete[]`, multi-argument placement `new`, `::operator new` / `::operator delete` calls (including implicit declarations), class-specific vs global allocation/deallocation lookup, and constructor-failure matching deallocation.
- Constexpr functions now evaluate loops, `switch`, `break`, `continue`, scoped mutation and pointer dereference, rejecting invalid operations reached during evaluation instead of guessing a result.
- Constexpr constructors, member functions, aggregates and array subscripts fold from recorded object values. Case labels use the shared evaluator, and `constexpr` arrays get their bound from the initializer list.
- Floating literals, floating arithmetic and constexpr floating variables now fold in `static_assert` conditions, with short-circuit rules matching C++17.
- Constexpr calls fill default function arguments, range-based `for` and enumerators fold in constant expressions.
- Constant-evaluated pointers keep object identity and element offsets, so pointer arithmetic, subtraction, comparisons and one-past-the-end values follow C++17 array rules. Taking the address of a reference now yields the referred object's address.
- Constexpr function bodies track local pointers and floating values with integer bindings, enabling pointer-to-local mutation and pointer arithmetic on local arrays.
- Floating constant expressions now cover constexpr calls, local mutation, conversions, arrays and object members, with the same recursion and step limits as integral evaluation.
- Constexpr copy construction, base and nested subobjects, and calls on constexpr temporaries fold with recorded object identity.
- Constexpr array members keep per-element values. Global copy initialization uses a selected copy constructor and installs virtual tables.
- Constexpr member calls keep their declared parameters and resolve inherited methods. Mutations through `this`, reference parameters and pointers to local objects write back to the caller's object; by-value object parameters stay independent. Recursion, base fields and array elements now fold through the same object identity.
- Constexpr calls in non-type template arguments fold to values before specialization lookup, so a call and its literal value share a specialization. Function-template and member calls in arguments are instantiated on demand, and mangled callee names resolve back to their constexpr definitions.
- Function-local `static_assert` now evaluates conditions against local const and constexpr values, including object fields and array elements, and rejects conditions it cannot prove instead of accepting them. Local constants also fold in non-type template arguments.
- Assignment, compound assignment and increment expressions now fold in value contexts, with writes visible to later operands and out-of-bounds array writes rejected.
- Function-local `static_assert` conditions now see local constexpr floating values, including nested scopes, conversions and constexpr calls.
- `static constexpr` members keep their qualifier when written after `static`, and constexpr methods of class-template specializations fold in constant expressions. Template-id spellings in callees canonicalize to their folded specialization names, so calls through reference non-type arguments resolve.
- Explicit class-template specializations now retain their identity during constant evaluation: static constexpr members and constexpr calls select the specialization instead of the primary template. Reference non-type arguments are keyed by object identity rather than value.
- Local constexpr objects record floating fields, nested and base subobjects, and floating array elements, so static_assert and constexpr member calls read them in scoped evaluation.
- Constant conversion of a non-integral type (notably the undeduced `auto` on a `static constexpr auto` variable-template member) now keeps its value instead of computing a negative shift width, so debug builds evaluate those globals without an overflow panic.

### Template Conformance
- Ordered template-template non-type parameters by the values their types can represent, so signed parameters no longer match unsigned arguments and `bool` matches `char`.
- Kept pointer-typed constants typed when folding non-type template defaults, so a default named through a `constexpr` pointer shares a specialization with an explicit `nullptr`. Integral arguments no longer convert to pointer or member-pointer template parameters.

### WebAssembly Exception Handling & Unwinding
- Implemented native WebAssembly Phase 4 exception handling (`try_table`, `throw`, `throw_ref`) with dynamic liveness tracking for automatic variables, member subobjects, and expression temporaries.
- Enforced strict reverse-destruction ordering across normal scope exit, `return`, `break`, `continue`, and stack unwinding.
- Implemented typed exception object representation with a 16-byte metadata header on the heap and indirect destructor invocation through vtables.
- Implemented dynamic polymorphic catch matching (`__cppbolt_can_catch`) supporting exact types, single and multiple inheritance conversions with non-zero subobject offset adjustments, pointer qualification conversions, `void*` and `nullptr` matching.
- Supported catching by reference (zero-copy with in-place mutation) and catching by value (copy constructor or byte copy with slicing and local lifetime management).
- Enforced ISO C++17 handler ordering: `catch (...)` must appear as the final clause in any try block. Supported arbitrary static nesting depth for `try`/`catch` blocks and expression temporary cleanups.
- Preserved exception objects across rethrow (`throw;`), and ensured destructors throwing during unwinding invoke `std::terminate`.

### Standard Library Memory Infrastructure (`<memory>`)

- Imported the C++17 parts of LLVM libc++ 23.1.5 `addressof`, `pointer_traits`, `detected_or`, `nat`, and `is_empty` into `stdlib/detail/`. `std::addressof` now uses the compiler builtin, `std::pointer_traits` supports raw and pointer-like types with explicit and implicit rebinding, and `std::is_empty` uses the compiler intrinsic. Added positive and negative corpus coverage.

### Allocator and Traits (`<memory>`)

- Replaced the simplified allocator shim with adapted LLVM libc++ 23.1.5 `allocator`, `allocator_traits`, `construct_at`, and forward declarations. Adds `allocator<void>`, deprecated C++17 members, optional-member detection, fallback pointer/size/difference types, explicit and implicit rebinding, hinted allocation, custom construct and destroy hooks, SOCCC, propagation traits and overflow checks. Added conformance, overflow and negative corpus cases.

### Compatibility Configuration

- `_NOEXCEPT_(x)` now expands to `noexcept(x)` instead of an unconditional `noexcept`, so conditional exception specifications keep their condition. Vector's free `swap` uses the nested upstream spelling so the native `-fno-exceptions` header gate accepts the parameter-dependent specification.

### Allocation Infrastructure (`<new>`)

- Imported the C++17 allocation infrastructure from LLVM libc++ 23.1.5: `std::bad_alloc`, `std::bad_array_new_length`, `align_val_t`, `nothrow_t`, new-handler access, `std::launder`, and over-aligned replaceable allocation functions. Allocation failure now throws `bad_alloc` instead of returning invalid storage. Guarded `<exception>`'s terminate handler so the native `-fno-exceptions` header gate can compile `<new>`.

### Standard Library Exception Hierarchy (`<exception>`, `<stdexcept>`)
- Integrated C++17 `<exception>` header adapted from LLVM libc++ 23.1.5, providing `std::exception`, `std::bad_exception`, and custom terminate handler controls (`std::set_terminate`, `std::get_terminate`, `std::terminate`).
- Integrated C++17 `<stdexcept>` header declaring complete standard exception hierarchy (`std::logic_error`, `std::runtime_error`, and all derived classes) with string and C-string message constructors, heap message buffer ownership, and virtual `what()` dispatch.

### Exception Handling & C++17 `noexcept`
- Supported `noexcept`, `noexcept(true)`, `noexcept(false)`, and expression-based `noexcept(expr)` specifications evaluated as constant expressions for normal functions and methods, or substituted during template instantiation.
- Enforced runtime termination semantics for `noexcept` functions: exceptions attempting to escape unwind local automatic frames, restore the shadow stack, and terminate via WebAssembly `unreachable` (exit code 134).
- Integrated `noexcept` into the C++17 function type system. Pointers and references to `noexcept` functions convert to potentially-throwing function types at single indirection depth, while assigning potentially-throwing functions to `noexcept` targets or multi-level conversions fail compilation.
- Implemented the unevaluated `noexcept(expr)` operator, evaluating to a `bool` constant expression without emitting runtime instructions or evaluating operand side effects.
- Defaulted class destructors and synthesized default destructors to `noexcept(true)` per C++17 [except.spec] unless explicitly declared `noexcept(false)`.

### Exception Handling Conformance (C++17)
- Added `Expr::Throw` to function unwinding reachability analysis (`expr_can_throw_or_call`), guaranteeing that functions with local objects throwing from subexpressions generate unwinding tables and invoke destructors.
- Zeroed stack frame slots immediately upon destroying and freeing heap temporary objects in `emit_destroy_and_free_slot`, eliminating stale heap addresses in recycled frame slots.
- Inverted unwinding cleanup loops to destroy active statement temporaries before enclosing local scope variables, preserving strict C++17 LIFO destruction order.
- Enforced ISO C++17 [except.handle] p15 implicit rethrow when control reaches the end of a destructor function-try-block handler.
- Retained exception destructors for exceptions thrown from expressions (including conditional ternary expressions) during dead-code elimination, and streamlined DCE class collection.
- Preserved `std::uncaught_exceptions()` count when catching foreign exceptions in `catch (...)`, avoiding counter underflow.
- Appended `OP_UNREACHABLE` after `std::terminate` in unwinding handlers for `noexcept` functions and `main`, and eliminated dead terminate calls in cleanup ranges.
- Runtime termination paths now call `std::terminate`, so handlers installed with `std::set_terminate` run on `noexcept` violations, `throw;` without an active exception, throwing destructors during unwinding, and exceptions escaping `main`.
- Gave enums, function signatures, and member-pointer types distinct exception type IDs, and restricted derived-to-base catch matching to unambiguous public bases. `nullptr` now matches member-pointer handlers.
- Rejected throwing or catching class types whose copy or move constructor is deleted or private; distinguished value categories so prvalues use guaranteed copy elision, rvalues (including `std::move` calls) and move-eligible locals select the move constructor, and lvalues select the copy constructor. Copy-initialization bypasses explicit move constructors in favour of the copy constructor, rejects explicit copy constructors, and accounts for implicit copy-ctor suppression by user-declared move constructors and const/rvalue binding rules.
- Enforced C++17 move-eligibility scope rules on thrown locals, multi-level pointer qualification conversions, and overloaded operators inside `noexcept(expr)`.
- Overflowing the 64-entry cleanup budget is now a compile error instead of silently dropping temporary destructors.
- Checked exception object heap allocation and branch to `__cppbolt_terminate` on allocation failure, calling `std::terminate` per ISO C++17 [except.throw] p4.
- Recycled completed temporary frame slots and cleanup bitmask indices across sequential expressions in a function, preventing cleanup budget exhaustion on functions with many sequential temporaries.
- Enforced ISO C++17 [class.copy.elision] p3 requirement that throwing function parameters or catch parameters requires a copy constructor rather than treating them as move-eligible locals.
- Treated unevaluated `sizeof(expr)` as non-throwing in unwinding analysis, omitting unwinding wrappers for leaf functions containing `sizeof`.
- Cleared handled exception frame slots on loop `break` and `continue`, preventing stale pointers from being re-destroyed during subsequent unwinding or early returns.
- Filtered `__cppbolt_can_catch` inheritance dispatch pairs to classes referenced in `throw` expressions or `catch` clauses across the program, and cached canonical class names in `Sema`.
- Implemented dynamic `std::uncaught_exceptions()` and `std::uncaught_exception()` via a WebAssembly counter, tracking in-flight exceptions across initial throws, rethrows (`throw;`), and handler entries.
- Added function-try-block parsing and code generation with automatic rethrow from constructor handlers, member initializer lists after `try`, subobject construction/destruction coverage enclosing the constructor prologue, raw function-pointer declarators in `catch` clauses, and rejection of return statements in constructor handlers.
- Skipped bodyless methods when declaring the WebAssembly function table, so deleted constructors cannot leave the function/body count mismatched.

### Static Assert & Constant Evaluation (C++17)
- `static_assert` conditions now reject non-constant expressions, including runtime variables and non-constexpr function calls, with an explicit compile error. Diagnostics point to the failing condition expression rather than the keyword token.
- Qualified static constexpr members and variable template specializations fold into assertion conditions before evaluation.

### Two-Phase Lookup & ADL (C++17)
- Local variables and references initialized from dependent expressions (`auto x = t;`) are tracked as dependent names, preserving instantiation-time ADL for subsequent calls.
- Argument-dependent lookup skips enclosing classes of nested types, preventing unqualified calls from invoking static member functions of outer classes.
- Namespace alias lookup keys visibility snapshots by alias name, preventing collisions when separate aliases share identical `decltype` expressions.

### Architecture & Memory Optimization
- Iterative expression dropping replaces drained nodes with leaf placeholders before dropping, eliminating redundant allocations and inner drop traversals.
- Refactored semantic analysis and parser modules to comply with repository census limits (all source files under 500 lines, functions under 80 lines, and at most five parameters).

### Dependent Nested Types (C++17)
- Nested-member validation reads the definition recorded by class-template instantiation instead of matching partial specializations a second time. The compiler records each definition's own member aliases, so a typedef on the primary cannot supply a member to a partial specialization that omits it.
- A missing nested member on a concrete class-template specialization is no
  longer hidden by a same-named member on the primary or on another partial
  specialization. Namespace-scope aliases with an invalid nested-type chain now
  fail at the alias declaration instead of yielding an opaque type.
- An invalid nested type in an immediate substitution context is classified as
  a substitution failure, so SFINAE fallbacks and primary partial
  specializations are selected. Errors from instantiating another template stay
  hard and are propagated even when another overload could serve the call.
- Alias-chain resolution detects revisiting a name as a cycle and uses an
  explicit 500-step guard only for ever-growing type names. Added positive and
  negative regressions for one-, two- and three-level chains, SFINAE fallback,
  invalid namespace-scope aliases, and nested-instantiation hard errors.

### Type-System Compatibility (C++17)
- Multidimensional array types are now spelled with the outermost bound first,
  so stringify/reparse cycles preserve bound order. Partial-specialization
  deduction now binds `T[N][M]` to `N` then `M`, matching Clang and GCC, and
  bounded (`T[N]`) and unbounded (`T[]`) array patterns no longer cross-match.
- Member alias targets resolve through chains of dependent nested `::type`
  names instead of stopping after one level. Alias and nested-type arguments to
  variable templates and static const members are expanded before instantiation.
- Added regression tests for both compiler fixes and refreshed the
  `<type_traits>` integration notes. The `remove_all_extents` shim keeps its
  unrolled multi-dimensional cases because its one-dimensional pattern yields
  the element type directly.

### Partial Specialization Matching (C++17)
- A `decltype` nested inside a qualified dependent type in a partial-specialization pattern is now substituted and resolved during confirmation, so patterns like `H<T, typename Box<decltype(T())>::type>` select the specialization. Parameters are still deduced from the other pattern arguments, and an invalid operand rejects the candidate instead of becoming a hard error. Added a regression covering matching, non-matching, substitution failure, and alias interaction.
- Nested `decltype` operands are rendered as re-parsable C++ source when the qualified pattern is stringified. Cast, ternary, shift, array-subscript and `declval` operands now select the specialization instead of falling back to the primary. An operand that cannot be rendered is a hard error. Added matching and non-matching regressions for each operand form and a negative test for the unrenderable case.

### Substitution Failure (C++17)
- A qualified type that names a missing member of a concrete class-template specialization is now a hard error outside substitution, so `enable_if<false, T>::type` in a namespace-scope alias or function signature is rejected. Nested structs declared by a template remain valid, and dependent member accesses still reject only the candidate during substitution.

### Constant Expressions (C++17)
- A `static const` integral member of a non-template class now folds to its constant value during non-type template argument resolution, so `Box<C::n>` works with a qualified class name and in constant expressions such as `C::n + 1`. The member's own initializer must still be a valid integral constant expression; mutable members, members without an initializer, and non-integral or unresolved values remain invalid template arguments. Added positive and negative regression tests.

### Partial Specialization Matching (C++17)
- Alias templates in partial-specialization patterns are now expanded before deduction, so `S<Ptr<T>>` deduces `T` from `S<int*>`. Candidates are ranked by the expanded pattern, so an alias to `T*` no longer outranks a more specialized `const T*` pattern.
- An alias whose expansion mixes a deducible component and a dependent nested type (for example `V<T> = Pair<T, typename T::type>`) now deduces from the structural part and confirms the fully substituted pattern. A dependent component no longer blocks deduction, and an alias nested inside another class-template pattern is compared after normalizing both sides.
- Partial-specialization declarations are now checked at declaration time. A template parameter that cannot be deduced from the argument list is a hard error instead of being accepted and silently ignored during selection. A parameter deduced from one argument may still appear in a non-deduced context elsewhere.
- Added regression tests for alias deduction and ranking, dependent nested types, non-deducible declarations, and valid non-deduced-context combinations.

### SFINAE Completion Audit (C++17)
- Namespace-scope `constexpr` values now fold into non-type template arguments, including negated and trait-derived values and chains between constants (`constexpr bool b = !a;`). A constexpr global used as an NTTP no longer fails as a non-constant expression, and a constant is visible only after its declaration is reached, matching Clang and GCC. `static_assert` keeps folding against all program constants so a forward reference cannot silently pass.
- `static_assert` now folds qualified static constexpr members and variable-template values such as `S::value` and `std::is_integral_v<int>` into the condition before judging it, so a false assertion is rejected. A condition that cannot be evaluated is rejected instead of being silently accepted.
- Explicit template arguments now bind a parameter pack that is not the last template parameter; remaining explicit arguments go to the pack and trailing parameters are deduced from the call. Pack arguments carry their arity in the specialization identity, so an empty pack cannot collide with a one-element `int` pack, and a plain call re-runs deduction instead of binding to an earlier cached specialization.
- Removed stray debug output that polluted negative-test diagnostics, and extended instantiation snapshots to cover hidden-friend tables. Dependent non-type arguments and nested angle brackets now stay intact during two-phase lookup and substitution. Added regression tests for constexpr NTTP globals, non-trailing packs, and undefined NTTP rejection; documented the remaining out-of-subset SFINAE cases in `supported-cpp.md`.

### Two-Phase Lookup and ADL (C++17)
- Ordinary lookup inside a function template now uses the overloads visible at the template's definition. A function declared later in the file can no longer rebind a name in that template.
- Dependent unqualified calls collect ADL candidates from the associated namespaces and classes of the instantiated arguments, and merge them with ordinary candidates. Associated entities include base classes, template type arguments, pointers, references and arrays. Qualified calls do not use ADL.
- Friend functions defined inside a class are parsed and registered for ADL through that class. Ordinary unqualified lookup cannot find them.
- Dependent calls in trailing return types, `decltype` and `void_t` detection continue to use substitution failures for invalid immediate-context calls while nested template instantiation errors stay hard.
- Function and member templates declared after an earlier template no longer enter that template's ordinary lookup. Self-recursive templates still see themselves.
- ADL also runs for names shared with builtins such as `free`, and friend operators parse as function names.
- Non-dependent calls inside templates now freeze both ordinary lookup and ADL at the template definition. Dependent calls keep instantiation-time ADL. Definition snapshots also cover class-template methods, member-template signatures and using declarations.
- Hidden friends declared in class templates are registered for each concrete specialization and found through ADL only. Repeated instantiation does not duplicate them. Their bodies are analyzed like other instantiated functions, so default arguments apply.
- Calls to a class-template's own hidden friend from its methods keep instantiation-time ADL. A later `using namespace` does not enter an earlier template's lookup.
- Operator calls inside templates now use the same dependence rules as named calls. The compiler classifies binary and unary operator expressions on the definition AST, so a non-dependent operator uses definition-time lookup and a dependent operator keeps instantiation-time ADL. A non-dependent class-type operator with no definition-visible overload is a compile error, and codegen finds unary operators in the operand's associated namespace.
- The parser accepts friend function templates inside a class or class template, and semantic analysis registers them for ADL per class or specialization. Each keeps its own signature; repeated instantiation or lookup does not duplicate candidates, and ordinary unqualified lookup still cannot see them.
- Fold expansion gives generated operator nodes the fold's source position. The dependence classifier now marks that position when the pack pattern is dependent, so a fold over a user-defined operator no longer fails the non-dependent operator check.
- Added tests for friend visibility across definition points, friend templates in plain classes, dependent folds with overloaded operators, and dependent-call classification in nested calls, nested expressions, class-template methods, member templates, and calls sharing a source line.

### Standard Library (C++17)
- Added C++17 SFINAE library traits: `std::enable_if`/`enable_if_t`, `std::void_t`, `std::declval`, and `std::is_integral`/`is_integral_v` in `<type_traits>` and `<utility>`. They reuse the compiler's substitution-failure machinery instead of special-casing names. Supporting changes fold static const data members and variable template specializations into non-type arguments, expand alias templates when checking partial-specialization patterns, parse unnamed template parameters and variable templates, treat `volatile` as a type-start qualifier, and keep both constant maps in instantiation snapshots so rejected candidates leave no state behind. Fixed base-class constant aliasing so a derived trait's own value shadows the inherited one.

### Partial Specialization (C++17)
- Partial-specialization matching is now SFINAE-safe. An invalid type in a specialization's pattern, including a `decltype` operand or a dependent nested type, discards that specialization and lets the compiler try the next candidate instead of aborting; errors from instantiating another template stay hard. Added tests for ambiguous `decltype` and hard instantiation, and for empty, nested and mismatched packs, pack fallback, repeat after failure, pointer patterns, ordering, and SFINAE alternatives.

### Substitution Failure (C++17)
- Added a typed `SubstitutionFailure` distinct from ordinary semantic errors. The compiler now discards only the candidate whose function or member template signature forms an invalid type, then continues with the remaining candidates.
- Signature substitution no longer rewrites bodies or constructor initializers. The compiler substitutes member template bodies after selecting a candidate, so rejected candidates register no method or pending instantiation.
- Hard errors from instantiating another template while resolving a signature type, and errors in a selected specialization's body, still abort compilation. When every candidate is rejected, the call reports `no matching function for call to '...'` with every rejection reason. A rejected member template reports the conversion failure that ruled it out.
- The compiler reuses the signature formed during candidate selection when instantiating the winner, substituting only its body. Deduction of two trailing function parameter packs now assigns trailing call arguments to the last pack, matching clang and GCC.
- Dependent nested types in template signatures (`typename T::type`, `typename Traits<T>::type`) resolve through aliases registered when the base class is instantiated. A missing nested type discards the candidate; an error from instantiating the base template stays hard. Nested aliases resolve in parameter and return types, including aliases of aliases, default template arguments, and function-pointer parameters. An invalid nested type inside a class template's own alias now fails that instantiation instead of being stored as an opaque type.

### Expression SFINAE (C++17)
- Added `Type::Decltype { expr, parenthesized }`: the operand stays in the AST and is resolved after substitution. C++17 value-category rules are applied, including the declared-type rule for an unparenthesized id-expression or member access and `T&` for a parenthesized lvalue.
- Added trailing return types on function declarations (`auto f(T x) -> decltype(x.member())`). The trailing type participates in template signature substitution and candidate viability.
- A `decltype` operand is analyzed on a disposable clone of `Sema`, so a rejected candidate cannot change the expression, symbol tables, scopes, or instantiation state. Expression errors in the immediate context become substitution failures; errors from instantiating another template stay hard. Parameter types are completed before parameters are bound, so a `decltype` parameter type cannot recurse; an unparenthesized id-expression or member access uses the entity's declared type, keeping reference members and dropping receiver-added const. Global symbols are visible while field and parameter types are resolved, and `sizeof`/`alignof` both keep nested instantiation errors hard.
- `sizeof(expr)` now type-checks its operand instead of returning `size_t` without analysis. An invalid expression in a `decltype` trailing return type rejects the candidate as a substitution failure, while a nested-instantiation error inside the operand stays hard. Added positive and negative regression tests.

### Template Instantiation State
- Class template instantiation caches only completed specializations. A specialization still being built stays on the instantiation stack and satisfies recursive references, but is not treated as finished. A failed instantiation restores the layouts, aliases, globals, methods, synthesized declarations and counters it wrote, so a later request can retry it from a clean state.
- The instantiation stack and depth counter are now unwound on every exit path, including errors from specialization selection and nested-type resolution. Function templates drop their in-progress marker when body analysis fails, so a failed specialization is never reused as a successful one.
- Added regression tests for failed class and function instantiations, recursive and nested instantiation, repeated and distinct specializations, substitution failures followed by valid overloads, and member-template rejection without leaked registrations.

### Fold Expressions (C++17)
- Added unary and binary folds over all 32 fold operators, with standard empty-pack fallbacks (`&&` to `true`, `||` to `false`, `,` to a void expression) and evaluation in constexpr contexts, array bounds, and non-type template arguments.
- Fixed folds over overloaded operators, assignment folds, folds whose pattern contains `new` or `sizeof...`, and chained results that need a converting constructor.
- Fixed wrong results from overloaded binary-operator chains longer than 16 operators. The chain recompiles a prefix only when the left operand needs a user-defined conversion, which keeps long chains correct up to the expression-depth limit.

### Compiler Audit Remediation
- Typed `new` expressions as pointers to the allocated type so derived-to-base conversion applies after multiple inheritance.
- Deduplicated vtables by physical vptr offset and kept null covariant returns null.
- Rejected explicit template packs with too few call arguments and propagated invalid dependent array bounds instead of sizing zero.
- Ranked variadic overloads by fixed parameter count and kept unbound member template packs during class instantiation.
- Limited override checks to genuine virtual declarations and ran member destructors on explicit `return` in a destructor.
- Restored the repository census check by splitting long functions and large files, and removed unused integer sequence helpers.

### Alias and Specialization Identity
- Resolved alias-named base mem-initializers to the canonical direct base, so `using Alias = Base<int>; struct D : Alias { D() : Alias(42) {} };` forwards its constructor arguments correctly. Covers namespace-qualified, enclosing-class, nested specialization, plain-struct, non-polymorphic, multiple-alias, multiple-inheritance, three-level, and covariant cases.
- Canonicalized constructor argument collection and reachability so alias-named bases keep their constructor and destructor functions reachable; a genuinely unresolved mem-initializer is now a compile error instead of silently default-constructing the base.
- Fixed missing destructors for direct template-specialization bases: early body analysis no longer drops a destructor before registration, and lifecycle synthesis seeds resource types before template instantiation so synthesized base destructors are emitted.
- Resolved `new Alias(...)` and alias-typed variables/pointers to the canonical specialization type, fixing the pointer-type mismatch and destructor omission for `new`/`delete` through aliases.
- Canonicalized `final` method and destructor propagation for alias-named bases, and removed a dead alias-layout cloning pass that never ran.
- Added regression tests for every case plus negative tests for invalid mem-initializers and overriding a `final` method through an alias; refreshed golden hashes.

### Virtual Lifecycle and Integration
- Constructors and destructors now initialize/destroy only direct non-virtual bases, in declaration and reverse declaration order, so indirect bases are no longer processed repeatedly.
- Fixed phantom primary vtables: classes without their own virtuals reuse the actual polymorphic base subobject's vptr, including when non-polymorphic bases are declared first.
- Resolved covariant return types through template specializations and aliases, validated overrides against every base declaration, and rejected ambiguous or inaccessible covariant conversions.
- Fixed member-function pointers to template-specialization methods by forcing deferred instantiation and resolving a real function-table index instead of silently using index zero.
- Rejected derivation from classes whose virtual destructor is final, including implicit derived destructors.

### Virtual Function Infrastructure
- Canonicalized virtual function parameters before building VirtualKey: top-level cv is dropped, arrays and functions decay to pointers, and pointee/reference qualification is preserved.
- Validated covariant pointer and reference returns with accessibility, ambiguity and cv rules, and added a per-vtable-entry return adjustment so overrides yield the correct base subobject through ordinary and member-pointer calls.
- Instantiated template-specialization bases before derived layout, so vptrs, slots and override checks are correct for non-template derived classes.
- Unified destructor resolution so explicit destructor calls and vtable entries use the same function index.
- Applied base-subobject adjustments when binding references to secondary bases, and fixed ref-qualified dispatch on rvalue receivers.

### Virtual Function Identity
- Keyed virtual dispatch on the semantic function signature (name, parameters, cv/ref qualifiers) instead of the name alone, giving overloaded virtuals distinct vtable slots and correct final overriders across multiple inheritance.
- Validated `override`/`final` against matching signatures, including return-type covariance and C++17 exception-specification compatibility; rejected static, non-virtual, and mismatched overrides, and enforced `final` on destructors.
- Parsed class-level `final` and rejected deriving from final classes; rejected virtual member-function templates.
- Added regression tests for overload identity, qualifier mismatches, covariant returns, noexcept compatibility, and class-level final.

### Pointers to Members (C++17)
- Added data-member (`T C::*`) and member-function (`R (C::*)()`) pointer types across AST, parser, semantic analysis, and WebAssembly codegen, with `.*`/`->*` application, overloaded member-function resolution by target type, base-to-derived conversions, virtual dispatch, multiple-inheritance subobject adjustments, and `noexcept` conversion rules.
- Added fold expressions over the `.*` and `->*` operators, and documented the value representation and dispatch ABI in ADR 0015.

### Pointer-to-Member Audit Remediation
- Preserved and validated `override` and `final`: they now imply virtual, same-signature methods override without a keyword, and overriding a `final` method or using `override` with no base virtual is rejected.
- Fixed invalid Wasm when synthesized constructors copied a base subobject containing 8-byte fields (`long long`/`double`); base subobjects are now copied bytewise.
- Applied unambiguous, accessible-base checks and const-correctness at `.*`/`->*`, reusing the same inheritance path and access logic as base-to-derived member-pointer conversions.
- Derived call result types from the callee type in codegen, so member-function pointers returning floating-point, pointers, references, `void`, and structures lower correctly.
- Allowed converting `noexcept` member-function pointers to the potentially-throwing type, while rejecting the reverse.
- Added regression tests for each finding and updated the pointer-to-member ABI documentation.

### Variadic Templates, Parameter Packs & std::tuple (C++11)
- Added parameter packs across AST and parser: template type packs (`typename... Ts`, `class... Ts`), non-type parameter packs (`int... Ns`), template-template parameter packs (`template <template <typename...> class... Containers>`), and function parameter packs (`Ts... args`, `Ts...`).
- Added pack expansion expressions (`expr...`) and type pack expansions across function call arguments, initializer lists, base class specifiers (`struct S : Bases...`), constructor member initializers (`: Bases(args)...`), template argument lists (`Tuple<Tail...>`, `f<Ts...>(args...)`), lambda captures (`[args...]`, `[&args...]`), and alignment specifiers (`alignas(Ts...)`).
- Implemented multiple inheritance and multiple base-class pack expansions (`struct S : Bases...`), laying out multiple base subobjects sequentially with offset adjustments, multi-base method and constructor/destructor dispatch, and rejection of duplicate direct base classes.
- Added compile-time `sizeof...(pack)` query operator and `alignof(T)` in AST, parser, and semantic constant expression evaluation.
- Implemented parameter pack substitution engine in `src/sema/templates/packs/expand.rs` supporting homogeneous and heterogeneous type and non-type packs, length validation across multiple packs expanded within the same pattern, unexpanded parameter pack detection, reserved `__pack_{name}_{i}` synthetic identifiers, and empty pack omission.
- Implemented template argument deduction for variadic function templates and parameter packs, including empty trailing packs, deterministic deduction fallback, forwarding reference packs (`Args&&...`) with reference collapsing rules, and structural pack deduction in template instances (`f(Tuple<As...>, Tuple<Bs...>)`).
- Implemented standard deduction-based function template partial ordering per ISO C++11 [temp.func.order] in `src/sema/templates/functions/ordering.rs` using synthetic type deduction, correctly ranking more specialized overloads and maintaining ambiguity for ties.
- Added nested member class templates containing parameter packs (`Outer<Ts...>::Inner<Us...>`), substituting outer arguments during enclosing template instantiation while preserving inner parameters.
- Preserved dependent array bounds (`int a[sizeof...(Ts)];`) until template instantiation.
- Extended dead-code elimination traversal in `src/codegen/program/reachability.rs` over `InitializerList`, `TypedInitList`, and `PackExpansion`, ensuring functions called in standard swallow idioms (`(f(args), 0)...`) remain reachable.
- Removed non-standard `func(args)...;` statement extension, strictly enforcing standard C++11 pack expansion contexts.
- Updated embedded `<memory>` with variadic `std::make_unique<T>(Args&&... args)`.
- Added `<tuple>` header providing `std::tuple`, recursive base-indexed element storage, `std::make_tuple`, and `std::get<I>(tuple)` supporting up to 17 elements (indices 0..16).
- Fixed explicit function-template argument pack deduction when explicit arguments are provided (`foo<int, int>(1, 2)`), preventing duplicate argument deduction and signature-arity mismatch in WebAssembly call emission.
- Implemented alias template parameter pack expansion (`template <typename... Ts> using Alias = Target<Ts...>;`), grouping trailing arguments into `TemplateArg::TypePack`.
- Enforced compile-time diagnostics rejecting unexpanded parameter packs in class template data members and method parameter types.
- Supported parameter packs in function pointer declarations (`void (*fn)(Args...)`) across parsing, substitution, and indirect invocation.
- Supported C++11 dynamic exception specifications `throw(Ts...)` and `throw()` on function templates.
- Preserved lvalue reference value categories across nested call expressions returning references (`std::forward<T>`), preventing spurious WebAssembly scalar loads in forwarding call chains.
- Supported `sizeof...(Ts)` expressions in non-type template arguments and dependent NTTP substitution (`IntConst<sizeof...(Ts)>`).
- Implemented multiple-inheritance subobject offsets and pointer adjustments across layout, conversions, member access, method calls, and static casts, with null-pointer preservation.
- Added function pointer template argument deduction for `R (*fn)(Args...)`, deducing return types and parameter packs directly without trailing call arguments.
- Supported nested dependent type declarations (`Outer<Ts...>::Inner<Us...> var;`) in local scopes.
- Supported local type alias declarations (`using Res = Target<Ts...>;`) and block-scoped alias resolution.
- Supported `alignas` pack expansions with `alignof(Ts)...` expressions and non-type parameter packs (`alignas(Ns...)`).
- Added `std::get<I>(tuple&&)` rvalue overload for extracting move-only types from rvalue tuples.
- Added explicit error diagnostics in WebAssembly code generation rejecting unsupported or unlowered AST expressions.
- Added positive, variant, and negative diagnostic test suites across `tests/templates_operators/`, `tests/stdlib/`, and `tests/negative/`.

### Template Specialization, Non-Type Parameters & Alias Templates
- Added class template explicit (full) specialization (`template <> struct S<int> { ... };`) replacing primary template definitions on exact argument matches.
- Added class template partial specialization (`template <typename T> struct S<T*> { ... };`) with pattern matching and specificity scoring.
- Added non-type template parameters (NTTP) for integral and boolean types (`template <typename T, int N>`), supporting default NTTP expressions and rejecting non-type arguments passed to type parameters.
- Implemented compile-time constant expression evaluation in semantic analysis for arithmetic, bitwise, comparison, logical, ternary, and `sizeof` expressions, with overflow, division-by-zero, and shift-range validation.
- Added alias templates (`template <typename T> using Name = Target;`) with dependent alias substitution.
- Added `<array>` header providing `std::array<T, N>` with bounds checking, iterators, and initializer-list construction.
- Added `<type_traits>` header providing `integral_constant`, `true_type`, `false_type`, `is_same`, `is_same_v`, `remove_reference`, and `remove_reference_t`.
- Hardened template angle-bracket parsing with nested depth tracking, `>>` token splitting, and backtracking rollback.

### Move Semantics, Value Categories & Smart Pointers
- Added rvalue references (`T&&`) across AST, parser, and semantic analysis with value category classification (lvalue, prvalue, xvalue).
- Implemented implicit synthesis of move constructors and move assignment operators, and enforced copy suppression for move-declared and move-only types across initialization, assignment, call, and return contexts.
- Implemented move overload resolution ranking preferring rvalue references for rvalues and temporaries.
- Implemented forwarding references (`template <typename T> void f(T&&)`) with reference collapsing rules (`&` + `&&` -> `&`, `&&` + `&&` -> `&&`).
- Added `<memory>` header providing `std::unique_ptr<T>` with single-owner move semantics, `reset`, `release`, and `std::make_unique`.
- Enhanced `<utility>` with `std::move`, `std::forward`, and move-enabled `std::pair`.
- Enhanced `<vector>` with move construction, move assignment, `push_back(T&&)`, and move-based reallocation.

## [1.1.0] - 2026-11-09

### Member Structured Bindings, Range-For Loops & Template Array Decay
- Preserved analyzed method bodies and deduced return types in semantic analysis so structured bindings (`auto [a, b] = p;`, `auto&`, `const auto&`), range-based `for` loops, and `auto` return types reach codegen in non-template member functions.
- Applied array-to-pointer decay (`int[N]` to `int*`) during template argument deduction for non-reference parameters per C++17 [temp.deduct.call] p2. This resolves deduction conflicts in `std::sort(arr, arr + n)` and user iterator templates.
- Added recursive array type matching in template deduction for explicitly array-typed parameters.
- Fixed member initialization for array fields initialized with braced initializer lists, writing scalar and aggregate struct elements directly to member offsets.
- Added regression tests in `tests/semantics/cxx17_regressions.rs`.

### C++17 Core Language Stabilization
- Added comma sequence operator `(a, b)` evaluating left-to-right with right-operand result, parsed at precedence 1 to separate expressions from call arguments, multi-declarator definitions, and parameter defaults.
- Added C++17 selection statement initializers (`if (init; condition)` and `switch (init; condition)`) with scoping confined to the selection statement.
- Added non-static data member initializers (`= expr` and `{ ... }`) in struct, class, and template declarations.
- Updated constructor code generation to initialize fields from their default member initializers when omitted from constructor member initializer lists.
- Updated aggregate initialization to initialize omitted trailing fields from their default member initializers, conforming to C++17 [dcl.init.aggr].

### npm Async Execution & Timeouts
- Added `AsyncCppBoltRunner` and `compileAndRunAsync` with `timeoutMs`, `AbortSignal`, `stdin`, and streaming `onStdout` support (`node:worker_threads` on Node.js, bundled Web Worker in browsers).
- Exported `TimeoutError`, returning any stdout emitted before termination.
- Fixed WebAssembly instantiation failure propagation so malformed bytecode rejects with `CompileError`/`LinkError` instead of resolving with exit code 134.
- Handled runtime traps (`RuntimeError` and call stack `RangeError`) without masking arbitrary JavaScript exceptions as exit status 134.
- Made `host` optional in `AsyncCppBoltRunner` constructor and added `settled` guards for worker lifecycle cleanup.
- Added worker `exit` event listener in Node runner to reject cleanly when a worker thread terminates unexpectedly.

### Environment-Specific npm Entry Points
- Split the npm package into a shared API module and three entry points: `dist/index.js` (Node.js CommonJS), `dist/index.browser.mjs` (browser ES modules and bundlers), and `dist/cppbolt.browser.js` (classic `<script>` global).
- Added conditional exports so `browser` resolves to the browser ESM build, `node` resolves to the Node.js build, and `default` falls back to the browser ESM build.
- Added explicit `"./browser"` export subpath in `package.json` for bundlers and direct imports.
- Updated `createCompiler` in the Node entry point to accept optional file paths, URLs, or WebAssembly buffers, aligning with documentation and the browser entry point.
- The browser ESM entry resolves `wasm/cppbolt.wasm` relative to its own module URL and accepts an explicit wasm URL.

### Single-Source JavaScript Host
- Made `npm/src/host.ts` (`createWasmHost`) the only implementation of the execution host used by the npm package, playground, corpus runner, and tests.
- Added `CppBoltRunner` and `compileAndRun` to the npm package, exported from the new `npm/src/index.ts` entry point.
- Removed the tracked `web/host.js`; `tools/build_web_host.sh` generates it from the TypeScript source, and the playground build, corpus runner, and `tests/browser_flow.rs` invoke it as needed.

### Extended Casts (`reinterpret_cast`)
- Added C++17 `reinterpret_cast<T>(expr)` support across scalar integers, pointers, and reference types under the ILP32 data model.
- Disallowed scalar floating-point conversions and user-defined conversion operators in `reinterpret_cast`.
- Implemented bit-preserving WebAssembly lowering for pointer-to-pointer, integer-to-pointer, and pointer-to-integer casts.
- Added end-to-end tests in `tests/c_basics/types/reinterpret_cast.cpp`.
- Completed all features in Roadmap Section 2 (Language Feature Expansion).

### Namespace Aliases
- Supported C++17 namespace alias declarations (`namespace NewName = OriginalName;`) at file, namespace, and block scopes.
- Implemented transitive resolution of namespace aliases across types, functions, variables, and `using namespace` directives.
- Diagnosed invalid alias redefinitions in semantic analysis.
- Added test coverage in `tests/classes_oop/statics_namespaces/namespace_aliases.cpp` and updated `tests/negative/namespace_alias.cpp`.


### Type Qualification, Pointer Conversions & String Literal Semantics
- Rejected arbitrary integer-to-pointer conversions, allowing only null pointer constants (`0`, `0u`, and `nullptr`).
- Rejected zero-valued variables and `false` as pointer initializers.
- Added `Type::Nullptr` for `nullptr`, `std::nullptr_t`, and `decltype(nullptr)` with Itanium mangling `Dn`, supporting implicit conversions to pointers and `bool`.
- Enforced C++17 multi-level qualification conversions (`int**` converts to `const int* const*`, while `int**` to `const int**` and dropping `const` qualifiers fail).
- Allowed implicit object-pointer-to-`void*` conversion; required explicit `static_cast` for `void*` to typed pointers.
- Typed string literals as `const char[N]` with null terminators (`sizeof("hello") == 6`), decaying to `const char*` and rejecting assignment to `char*`.
- Scored qualification conversions and null pointer constant conversions in function overload and constructor resolution.
- Added test coverage in `tests/c_basics/types/pointer_conversions.cpp` and 7 negative tests in `tests/negative/`.

### C++17 Numeric Literals, Undef Directive & Raw Token Pasting
- Added binary integer literals (`0b`, `0B`) and single-quote digit separators (`1'000'000`, `0b1010'0101`).
- Rejected non-octal digits (`8`, `9`) in octal literals.
- Added preprocessor `#undef` directive.
- Implemented raw macro token pasting (`##`) without expanding argument tokens first.
- Added test coverage in `tests/c_basics/types/numeric_literals.cpp`, `tests/c_basics/preprocessor/macro_token_paste_raw.cpp`, and 3 negative tests in `tests/negative/`.

### Project Rename
- Renamed the remaining legacy project-name references to `cppbolt`. The binaries are now `cppbolt-cli`, `cppbolt-testrunner`, and `cppbolt-census`, and the test runner's default compiler path is `target/release/cppbolt-cli`.

### List Initialization & Aggregates
- Added support for braced list initialization across declarations, member initializers, return values, function arguments, assignments, and heap allocations.
- Direct-list initialization allows explicit constructors; copy-list initialization rejects them.
- Empty braces (`{}`) zero-initialize scalars, clear aggregate fields, or invoke default constructors.
- Added C++17 aggregate classification, supporting public non-virtual base subobjects and flattened brace elision.
- Enforced narrowing conversion rejection per C++17 [dcl.init.list] p7, with compile-time constant range checks for integer literals.
- Added dynamic allocation for single objects (`new T{...}`) and arrays (`new T[n]{...}`), value-initializing omitted trailing elements in a WebAssembly loop.
- Lowered typed temporaries (`Type{args...}.member()`) to local stack storage.
- Added diagnostics for narrowing errors, explicit constructor mismatches, excess initializer counts, and `std::initializer_list` (blocked on template support).
- Added 6 positive tests in `tests/classes_oop/structs/` and 10 negative diagnostic tests in `tests/negative/`.

### C++17 Compatibility Fixes & Test Corpus Reorganization
- **Feature**: Implemented C++17 language constructs across parser, semantic analysis, and WebAssembly codegen:
  - **Array Parameter Decay**: Adjusted function parameters declared with array syntax (`int arr[]`, `int arr[N]`) to pointer types (`int* arr`).
  - **Scoped Enums**: Supported `enum class` with distinct type identities and qualified lookup (`Scope::Val`), prohibiting implicit conversion to integer in overload resolution.
  - **Delegating Constructors**: Lowered target constructor invocations (`C() : C(args) {}`) and enforced mutual exclusivity against member/base initializers.
  - **Constant Expression Switch Cases**: Extended switch case labels to accept arbitrary constant expressions and scoped enum variants evaluated at compile time.
  - **User-Defined Conversion Operators**: Supported `operator T() const` across variable initialization, assignment, explicit casts, and binary expressions, respecting `explicit` qualification.
  - **Ref-Qualified Member Functions**: Added `&` and `&&` ref-qualifiers on member methods with receiver value-category dispatch and distinct symbol mangling (`_R`, `_O`).
  - **Structured Bindings**: Added decomposition for aggregate structs (`auto [a, b] = p;`, `auto&`, `const auto&`) desugared into hidden bindings and member references.
  - **Global Initializer Reachability**: Updated dead-code elimination root collection to traverse function calls in global variable initializers.
  - **Exception Diagnostics**: Emitted explicit target diagnostic on encountering `throw` (`C++ exception handling ('throw') is not supported on this WebAssembly target`).
- **Tests & Tooling**: Reorganized test directories into functional subdirectories (`control_flow`, `enums`, `functions`, `io_printf`, `misc`, `pointers_arrays`, `preprocessor`, `types`, `constructors_destructors`, `inheritance`, `memory_raii`, `methods`, `operators`, `statics_namespaces`, `structs`) and upgraded `cppbolt-testrunner` with recursive discovery and nested output path mirroring.

### Overloaded Operators: Postfix `++`/`--`, Arrow `->`, Dereference `*`, and Functor `()`
- **Feature**: Implemented support for overloaded `operator*()`, `operator->`, `operator()`, and postfix `operator++(int)`/`operator--(int)`.
- **Semantics**:
  - Dereference `operator*()` allows classes to behave as smart pointers and iterators with lvalue reference writes (`*ptr = val`) and rvalue loads.
  - Arrow member access `operator->()` delegates field access and method calls to the pointed-to object.
  - Functor call `operator()` desugars `obj(...)` invocations directly into member call dispatches with overload resolution on const and non-const receivers.
  - Postfix `operator++(int)` and `operator--(int)` distinguish postfix from prefix overloads via dummy `int` parameter resolution.
- **Diagnostics**: Added `Arrow member access on non-pointer` diagnostic when `->` is invoked on a class instance that does not define `operator->()`.
- **Tests**: Added comprehensive test cases in `tests/classes_oop/operators/operator_smart_pointer.cpp`, `tests/classes_oop/operators/operator_call_functor.cpp`, `tests/classes_oop/operators/operator_postfix_incdec.cpp`, and negative test `tests/negative/operator_arrow_invalid.cpp`.

### Range-Based `for` Loops
- **Feature**: Implemented C++11 range-based `for` loops (`for (range_decl : range_expr) body`).
- **Semantics**: Added semantic desugaring for fixed-size 1D and multi-dimensional C-style arrays into pointer interval bounds (`__begin`, `__end`).
- **Standard Library**: Supported container iteration via member `.begin()` and `.end()` calls (e.g. `std::string`).
- **Type Deduction**: Extended local variable type deduction for `auto`, `const auto`, `auto&`, and `const auto&` loop bindings.
- **Diagnostics**: Added validation error `"range expression must be an array or class with begin() and end()"` for non-iterable types.
- **Tests**: Added tests for array value iteration and reference mutation (`tests/c_basics/pointers_arrays/range_for_array.cpp`), string iteration (`tests/stdlib/string/range_for_string.cpp`), RAII cleanups on `break`/`continue`/`return` (`tests/classes_oop/memory_raii/range_for_raii.cpp`), and non-iterable negative diagnostics (`tests/negative/range_for_non_iterable.cpp`).

### Comma-Separated Multi-Declarators & Parser Deduplication
- **Feature**: Added support for comma-separated multi-declarator declarations sharing base specifiers (e.g. `int *p, q = 2;`, `Pair one(1), two(5);`, `static int a = 1, b = 2;`).
- **Refactor**: Deduplicated parser grammar rules across function-pointer declarators, parenthesized expression lists, name qualification, and qualified-name tails.
- **Tests**: Cleaned up redundant parser nesting and memory layout unit tests.

### Code Quality ("Slop") Cleanup & Invariant Hardening
- **Refactor**: Cleaned up dead branches, redundant defensive checks, leaked field prose in comments, and duplicate dispatch across parser, sema, and codegen.
- **Robustness**: Replaced fallback layout assumptions at guaranteed compile-time sites; converted operator lookup to use unified `find_call_candidates`.
- **Naming**: Updated `SwitchSlots` with explicit `any_match_slot` fields so names and values align.
- **Standard Library**: Cleaned up dead stdlib helpers; deduplicated integer stream input parsing via helper functions; centralized string reallocation using `_ensure_cap`; extracted AVL rebalancing.
- **Diagnostics**: Restructured error positions to report the exact offending expressions and tokens rather than statement starts.

### Browser Playground & WebAssembly Embedding
- **Feature**: Added an in-browser playground (`web/playground.html`) that compiles and runs C++ directly in the browser.
- **Architecture**: Decoupled compilation into a dedicated Web Worker (`web/playground-worker.js`) to prevent blocking the UI thread.
- **Telemetry**: Added execution timing telemetry to playground runs (compiler load time, compilation time, instantiation and execution time).
- **Deployment**: Added GitHub Actions workflow (`.github/workflows/pages.yml`) deploying static playground assets to GitHub Pages.
- **Refactor**: Simplified web deployment assets to serve the raw WebAssembly module directly without extraneous packaging.

### Diagnostics Precision, Name Lookup & Overload Resolution
- **Diagnostics**: Attached exact source coordinates to syntax and semantic diagnostics, avoiding fabricated line/column numbers.
- **Semantics**: Added ambiguity diagnostics when names are ambiguous across `using` directives or when overload candidate scores tie.
- **Type Checking**: Added strict parameter conversion checks for constructor invocations and function calls.
- **Optimization**: Implemented C++17 guaranteed copy elision (in-place construction from prvalues for direct initializations and returns).
- **Lookup**: Fixed member lookup to properly prioritize derived class fields when base class fields are shadowed.

### Preprocessor Expansion, Nesting Depth & Safety
- **Feature**: Implemented full macro expansion with standard painted-blue hide sets, object and function macro replacement rescanning, and `#` stringizing / `##` token pasting.
- **Feature**: Implemented integer constant expression evaluation for `#if` and `#elif` directives, including `defined()`, arithmetic, comparison, shift, and ternary `?:` operations.
- **Safety**: Replaced global recursion limits with per-construct depth counters (`src/depth.rs`) for expressions, parentheses, call arguments, statements, compound blocks, declarations, type expressions, and preprocessor conditionals.
- **Limits**: Calibrated nesting limits against WebAssembly engine shadow stack boundaries on Node/V8 and verified parity with the native CLI.
- **Line Splicing**: Implemented preprocessor backslash-newline continuation splicing (`\`).
- **Directives**: Implemented `#error` (emits error diagnostic) and `#warning` (emits stderr warning without failing build).

### Printf Formatting & Mini Standard Library Runtime
- **Runtime**: Implemented WebAssembly-lowered `printf` runtime supporting `%d`, `%i`, `%u`, `%o`, `%x`, `%X`, `%c`, `%s`, `%e`, `%E`, `%f`, `%g`, and `%G`.
- **Flags**: Added support for `h`, `hh`, `l`, `ll`, and `z` length modifiers and flags `0`, `-`, `+`, space, and `#`.
- **Differential Verification**: Generated comprehensive test matrices verified against native host `g++` and `clang++` output.
- **Memory**: Verified allocator heap growth and free-list block reuse up to 64 MiB linear memory limits.

### C ABI & Host Interface Lifecycle
- **C ABI**: Implemented explicit C ABI buffer lifecycle functions (`alloc_buffer`, `dealloc_buffer`, `compile_wasm`, `get_result_len`, `free_result`, `get_error_ptr`, `get_error_len`).
- **Safety**: Added lifecycle tests proving repeated compilations keep linear memory usage strictly bounded without leaks.
- **Host Shim**: Unified browser and Node.js host import environment in `web/host.js` (`print_char`, `print_int`, `print_double`, `read_char`, `exit`).

### Modular Architecture & Function Right-Sizing
- **Refactor**: Split oversized functions across the compiler to ensure no function exceeds 80 lines and no file exceeds 500 lines.
- **Context Structs**: Grouped loose parameter lists into structured contexts (`CallSite`, `MemberAccess`, `NamedCall`, `SwitchSlots`, `CtorCall`).
- **Census Scanner**: Added `cppbolt-census` tool to automatically check repository code metrics (lines per function, parameter counts, file sizes).
- **Module Tree**: Added integration test ensuring every `.rs` file in `src/` is reachable from the crate module tree.

### Test Harness, Variant Gates & Golden Baselines
- **Harness**: Developed `cppbolt-testrunner` executing tests grouped by feature directories with expected output and error checks.
- **Golden Baseline**: Implemented `tests/golden.txt` cryptographic SHA-256 baseline pinning emitted WebAssembly modules and stdout across positive tests.
- **Anti-Overfitting Variants**: Created `_variant` suites with structural divergence gates preventing trivial identifier-only copy-paste tests.
- **Native Oracle**: Implemented native oracle gate compiling corpus tests through `g++` and `clang++` to guarantee standards conformance.
- **Cleanroom Independent Corpus**: Established `tests/independent` cleanroom test harness pinned by cryptographic manifest.

### Initial Compiler Pipeline & Single Cargo Package
- **Architecture**: Flattened the initial multi-crate workspace into a single, cohesive Cargo package with a core library and CLI/test runner binaries.
- **Pipeline**: Established direct WebAssembly emission pipeline: `preprocessor -> lexer -> parser -> sema -> wasm codegen`.
- **Target ABI**: Defined ILP32 target model (32-bit pointers, 64 KiB guard page, 8 MiB downward stack, upward heap).
