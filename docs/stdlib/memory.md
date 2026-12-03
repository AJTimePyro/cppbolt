# `<memory>`: LLVM libc++ 23.1.5 Integration

## Upstream source

- Tag: `llvmorg-23.1.5` (libc++ 23.1.5)
- Implementation: `libcxx/include/__memory/addressof.h`,
  `libcxx/include/__memory/pointer_traits.h`, and
  `libcxx/include/__type_traits/{detected_or,nat,is_empty}.h`.
- License: Apache License v2.0 with LLVM Exceptions (retained in every
  imported header; `SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception`).

## Integration approach

The C++17 parts of the upstream headers are imported into
`stdlib/detail/memory/` and `stdlib/detail/type_traits/`, with include paths
rewritten from `<__memory/...>` to `<detail/memory/...>` and `<__config>` to
`<compat/compiler/compiler.h>`. New files are registered in
`src/preprocessor/include.rs` so the embedded compiler sees them.

| Upstream construct | Why it needed adaptation | Adaptation |
|---|---|---|
| Objective-C++ `addressof` overloads, attributes | Outside the C++17 subset | Omitted; the deleted `addressof(const T&&)` overload is kept |
| `__is_empty(T)` as a non-type template argument of `integral_constant` | cppbolt folds `__is_empty(T)` as a value but cannot use it as a template argument | `is_empty` keeps the same public members directly |
| `static_assert(false, ...)` in `__pointer_traits_rebind_impl` | Evaluated eagerly at definition time | Dependent false condition with the same diagnostic |
| C++20 `to_address`, `__static_fancy_pointer_cast`, C++23 facilities | Not C++17 | Not imported |

## Supported functionality

- `std::addressof` with `__builtin_addressof` semantics: overloaded `operator&`
  is ignored, rvalues are rejected, and the call is `constexpr`.
- `std::pointer_traits` for raw pointers and pointer-like types: `element_type`
  from a member or template inference, `difference_type` with `ptrdiff_t`
  fallback, explicit `rebind` member or implicit template rebinding that keeps
  trailing policy arguments, and `pointer_to`.
- `std::is_empty`, `std::is_empty_v`, and the `__detected_or_t` / `__nat`
  helpers used by allocator infrastructure.

## `<new>` allocation infrastructure

The C++17 parts of upstream `libcxx/include/new` and its
`__new/{align_val_t,nothrow_t,new_handler,allocate,exceptions}.h` headers are
imported into `stdlib/detail/new/` and exposed by `stdlib/new`.

| Upstream construct | Why it needed adaptation | Adaptation |
|---|---|---|
| `__builtin_operator_new` / `__builtin_operator_delete` | No such builtin in cppbolt | Allocators call the global `operator new` / `operator delete` overloads |
| `max_align_t` | Not present in the embedded `<cstddef>` | Local eight-byte baseline matching the wasm32 malloc guarantee |
| Separately linked libc++abi | cppbolt embeds the standard library | Replaceable allocation functions are defined inline in `<new>` |
| `extern const nothrow_t nothrow` | No separate translation unit for a definition | File-local constant in `nothrow_t.h` |

`std::bad_alloc` and `std::bad_array_new_length` derive from `std::exception`.
Allocation failure throws `bad_alloc` when exceptions are enabled, including
native builds against the embedded headers. The native header gate uses
`-fno-exceptions`, where failure aborts. Over-aligned allocations keep the
original malloc address immediately before the aligned payload.

## `std::allocator` and `std::allocator_traits`

Adapted from `libcxx/include/__memory/{allocator,allocator_traits,construct_at}.h`
and split into `stdlib/detail/memory/{allocator,allocator_traits,construct_at,fwd}.h`
to stay within the repository file limits.

| Upstream construct | Why it needed adaptation | Adaptation |
|---|---|---|
| `__libcpp_is_constant_evaluated()` branches | No constexpr allocation in cppbolt | Allocation always calls the replaceable global functions |
| `numeric_limits<size_type>::max()` | No `<limits>` header | `size_type(-1)` for the `max_size` fallback |
| `typename is_empty<_Alloc>::type` | `is_empty` is not derived from `integral_constant` in cppbolt | `conditional<is_empty<_Alloc>::value, true_type, false_type>::type` |
| `reference` / `const_reference` | Not part of upstream C++17 `allocator_traits`, but vector consumes them | Kept with `value_type&` / `const value_type&` fallbacks |

`allocator<void>` has the deprecated C++17 typedefs and `rebind`. Custom
allocators may omit any optional member; `allocator_traits` supplies pointer
types from `pointer_traits`, unsigned `size_type`, `false_type` propagation
traits, `is_always_equal` from `is_empty`, `max_size`, SOCCC, and placement
construction/destruction. Hinted allocation, custom hooks, and stateful
allocators are exercised by the conformance corpus.

## Verification

`tests/cxx17/allocator_addressof_pointer_traits.cpp` covers the public
interface with native GCC/Clang comparison; negative corpus cases reject an
rvalue passed to `addressof` and an opaque type without `element_type`.
`tests/cxx17/new_allocation_infrastructure.cpp` and
`tests/cxx17/new_allocation_failure.cpp` cover exception types, aligned
allocation, new handlers, `launder` and allocation failure.
`tests/cxx17/allocator_traits_conformance.cpp` and
`tests/cxx17/allocator_allocation_overflow.cpp` cover allocator and traits
fallbacks, custom hooks, stateful allocators, move-only elements and overflow
exceptions.
`tests/cxx17/inherited_alias_template.cpp` covers inherited alias templates
through several bases, specializations, hiding and SFINAE; negative cases
reject ambiguous and private aliases.
`tests/cxx17/member_template_pack_enable_if.cpp` covers a member template pack
inside a dependent `enable_if` while its enclosing class is instantiated.
`tests/cxx17/vector_allocator_lifetime.cpp` verifies that vector routes element
construction and destruction through custom allocator hooks.
`tests/cxx17/vector_bool_allocator.cpp` covers rebound packed storage with a
custom allocator, and `tests/cxx17/vector_bool_fancy_pointer.cpp` covers a
fancy pointer rebound to the packed byte type.
`tests/cxx17/vector_allocator_exceptions.cpp` checks that a throwing element
constructor leaves the original buffer intact and balances construction and
destruction counts.
`tests/cxx17/vector_exception_matrix.cpp` covers allocation failure, throwing
allocator hooks and partial construction, and `tests/cxx17/vector_aliasing_modifiers.cpp`
covers fill modifiers whose value refers to an existing element.

## `<memory_resource>` Foundation

`stdlib/memory_resource` adapts the C++17 `memory_resource` foundation from
LLVM libc++ 23.1.5 (`llvmorg-23.1.5`):

- `libcxx/include/__memory_resource/memory_resource.h`
- `libcxx/include/__fwd/memory_resource.h`
- `libcxx/src/memory_resource.cpp`
- `libcxx/src/memory_resource_init_helper.h`

Implemented scope: `std::pmr::memory_resource` (virtual destructor, public
`allocate`, `deallocate`, `is_equal`, private `do_allocate`, `do_deallocate`,
`do_is_equal`), `operator==` and `operator!=`, `new_delete_resource()`,
`null_memory_resource()`, `get_default_resource()`, and
`set_default_resource()`.

- **Immortal singletons:** `new_delete_resource()` and `null_memory_resource()`
  use aligned static storage (`std::max_align_t`) and non-allocating placement
  `new`, so first access does not invoke `operator new` or `new_handler` and
  singletons remain valid during static destruction.
- **Synchronization:** On WASM (`_MINI_STL_PLATFORM_WASM`), default-resource
  storage uses a plain pointer under cppbolt's single-threaded execution model.
  On native embedded-header builds, `get_default_resource()` and
  `set_default_resource()` use `__atomic_load_n` (`__ATOMIC_ACQUIRE`) and
  `__atomic_exchange_n` (`__ATOMIC_ACQ_REL`).
- **Single-TU restriction:** Native embedded-header builds support single
  translation units. Unrestricted multi-TU native linking is not supported
  because `stdlib/new` defines inline/strong allocation helpers and replaceable
  `operator new`/`operator delete` definitions that produce duplicate symbols
  across translation units.
- **C++17 `polymorphic_allocator` and `uses_allocator`:** `stdlib/memory_resource`,
  `stdlib/detail/memory/uses_allocator.h`, `stdlib/memory`, `stdlib/utility`, and
  `stdlib/tuple` provide `std::allocator_arg_t` / `std::allocator_arg`,
  `std::uses_allocator` / `std::uses_allocator_v`, `std::pmr::polymorphic_allocator`
  (default, `memory_resource*`, copy, and converting constructors, deleted copy
  assignment, `allocate`/`deallocate` with overflow and alignment forwarding,
  `construct` with all three uses-allocator forms and `pair` piecewise construction,
  `destroy`, `select_on_container_copy_construction`, `resource`, and cross-type
  `==`/`!=`), `std::piecewise_construct`, `std::forward_as_tuple`, and
  `std::integer_sequence` / `std::index_sequence`.
- **C++17 `monotonic_buffer_resource` and `std::align`:** `stdlib/detail/memory_resource/monotonic_buffer_resource.h` (included by `stdlib/memory_resource`) and `stdlib/detail/memory/align.h` (included by `stdlib/memory`) adapt `libcxx/include/__memory_resource/monotonic_buffer_resource.h`, `libcxx/src/memory_resource.cpp` (23.12.6), and `libcxx/include/__memory/align.h` from `llvmorg-23.1.5`. Supports all six constructors, deleted copy construction and assignment, caller-supplied initial buffers, downward chunk allocation and geometric upstream growth, no-op `do_deallocate`, `release()` and buffer reuse, destructor cleanup, `upstream_resource()`, identity-based `do_is_equal`, and `size_t` overflow guards.
- **C++17 `pool_options` and `unsynchronized_pool_resource`:** `stdlib/detail/memory_resource/pool_options.h` and `stdlib/detail/memory_resource/unsynchronized_pool_resource.h` (included by `stdlib/memory_resource`) adapt `libcxx/include/__memory_resource/pool_options.h`, `libcxx/include/__memory_resource/unsynchronized_pool_resource.h`, and `libcxx/src/memory_resource.cpp` from `llvmorg-23.1.5`. Supports all four constructors, deleted copy construction and assignment, pool-option normalization (`options()`), `upstream_resource()`, identity-based `do_is_equal`, logarithmic size-class pools (`__fixed_pool`) with chunk growth and freed-block reuse, oversized/over-aligned allocations (`__adhoc_pool`), individual `do_deallocate`, `release()` and reuse after release, destructor cleanup, and `size_t` overflow guards.
- **C++17 `synchronized_pool_resource`:** `stdlib/detail/memory_resource/synchronized_pool_resource.h` (included by `stdlib/memory_resource`) adapts `libcxx/include/__memory_resource/synchronized_pool_resource.h` and `libcxx/src/memory_resource.cpp` from `llvmorg-23.1.5`, composing `unsynchronized_pool_resource` with all four constructors, deleted copy construction and assignment, `options()`, `upstream_resource()`, `release()`, and identity-based `do_is_equal`. On WASM (`_MINI_STL_PLATFORM_WASM`), single-threaded execution omits mutex locking. On native embedded-header builds, an atomic spinlock (`__atomic_exchange_n` / `__atomic_store_n`) with an RAII lock guard serializes `do_allocate`, `do_deallocate`, and `release()` so locks are released on exception unwinding without requiring `<mutex>`.
- **C++17 `std::pmr::vector`:** `stdlib/detail/vector/pmr.h` (included by `stdlib/vector`) adapts `libcxx/include/__vector/pmr.h` from `llvmorg-23.1.5` to provide `std::pmr::vector<T>` as `std::vector<T, std::pmr::polymorphic_allocator<T>>`, supporting both primary `vector` and the `vector<bool, _Allocator>` specialization (using `allocator_traits` tag dispatch for copy/move assignment and swap), nested allocator-aware elements, and all implemented PMR resources.
- **Out of scope:** Other PMR container aliases (`deque`, `list`, `forward_list`, `map`, `set`, `string`, `unordered_map`, `unordered_set`, `regex`) remain unimplemented, and `__cpp_lib_memory_resource` is not enabled globally because those container aliases and C++20 `polymorphic_allocator<byte>` extensions are outside the current C++17 scope.
- **Known audited deviations:** `polymorphic_allocator(const polymorphic_allocator&) noexcept` uses an explicit member initializer (`: __res_(__other.__res_) {}`) instead of `= default;` because the parser does not yet accept `= default` on that declaration; `std::allocator_arg_t a = {};` is not rejected because copy-list-initialization does not yet enforce `explicit` on zero-argument constructors.

Verification: `tests/cxx17/memory_resource_basic.cpp`,
`tests/cxx17/memory_resource_more.cpp`,
`tests/cxx17/memory_resource_lifetime.cpp`,
`tests/cxx17/polymorphic_allocator_basic.cpp`,
`tests/cxx17/monotonic_buffer_resource_basic.cpp`,
`tests/cxx17/unsynchronized_pool_resource_basic.cpp`,
`tests/cxx17/synchronized_pool_resource_basic.cpp`,
`tests/cxx17/pmr_vector_basic.cpp`, `tests/memory_resource_wasm.rs`,
`tests/polymorphic_allocator_wasm.rs`, `tests/monotonic_buffer_resource_wasm.rs`,
`tests/unsynchronized_pool_resource_wasm.rs`,
`tests/synchronized_pool_resource_wasm.rs`, `tests/pmr_vector_wasm.rs`,
`tests/pmr_compiler_semantics.rs`, `tests/pmr_adversarial_audit.rs`,
`tests/allocator_wasm.rs`, `tests/native_memory_resource_sync.rs`, and
`tests/native_synchronized_pool_sync.rs`.
