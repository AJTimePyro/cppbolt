//! Embedded header table plus provider-backed filesystem includes.

use crate::source::{IncludeOrigin, IncludeProvider, ResolvedInclude};

pub(super) fn resolve<'a>(
    includes: &dyn IncludeProvider,
    spec: &'a str,
    including_file: Option<&str>,
    after_origin: Option<IncludeOrigin>,
) -> Result<(ResolvedInclude, IncludeOrigin), &'a str> {
    // A header-name token ends at its closing delimiter; anything after
    // it on the line (a trailing comment) is not part of the name.
    let trimmed = spec.trim_start();
    let clean = if let Some(rest) = trimmed.strip_prefix('<') {
        match rest.find('>') {
            Some(end) => &rest[..end],
            None => rest,
        }
    } else if let Some(rest) = trimmed.strip_prefix('"') {
        match rest.find('"') {
            Some(end) => &rest[..end],
            None => rest,
        }
    } else {
        trimmed.trim()
    };
    let quoted = spec.trim_start().starts_with('"');
    if after_origin.is_none()
        && let Some(header) = embedded_header(clean)
    {
        return Ok((
            ResolvedInclude {
                name: clean.to_string(),
                content: header.to_string(),
            },
            IncludeOrigin::Embedded,
        ));
    }
    includes
        .resolve_include_from(clean, including_file, quoted, after_origin)
        .ok_or(clean)
}

macro_rules! embedded_headers {
    ($($name:literal),* $(,)?) => {
        &[
            $(($name, include_str!(concat!("../../stdlib/", $name))),)*
            // Legacy flat name for the AVL tree header.
            (
                "detail_avl_tree.h",
                include_str!("../../stdlib/detail/containers/avl_tree.h"),
            ),
            ("stddef.h", STDDEF_H),
            ("stdarg.h", STDARG_H),
        ]
    };
}

const EMBEDDED_HEADERS: &[(&str, &str)] = embedded_headers![
    "iosfwd",
    "ios",
    "istream",
    "locale",
    "ostream",
    "iostream",
    "sstream",
    "bitset",
    "detail/bit/reference.h",
    "string",
    "string_view",
    "exception",
    "stdexcept",
    "functional",
    "iomanip",
    "cstdio",
    "cstdarg",
    "cstddef",
    "cstdint",
    "cwchar",
    "stdint.h",
    "wchar.h",
    "cfloat",
    "float.h",
    "assert.h",
    "cassert",
    "climits",
    "limits.h",
    "limits",
    "cmath",
    "cstdlib",
    "cstring",
    "cctype",
    "cerrno",
    "cfenv",
    "new",
    "initializer_list",
    "utility",
    "memory",
    "memory_resource",
    "vector",
    "deque",
    "queue",
    "stack",
    "array",
    "iterator",
    "typeinfo",
    "type_traits",
    "bits/stdc++.h",
    "detail/memory/allocator.h",
    "detail/memory/fwd.h",
    "detail/memory/construct_at.h",
    "detail/memory/to_address.h",
    "detail/memory/allocator_traits.h",
    "detail/new/align_val_t.h",
    "detail/new/exceptions.h",
    "detail/new/new_handler.h",
    "detail/new/nothrow_t.h",
    "detail/memory/addressof.h",
    "detail/memory/pointer_traits.h",
    "detail/memory/uses_allocator.h",
    "detail/memory/allocator_destructor.h",
    "detail/memory/temp_value.h",
    "detail/memory/swap_allocator.h",
    "detail/utility/exception_guard.h",
    "detail/utility/optional.h",
    "detail/containers/node_handle.h",
    "detail/unordered_map/pmr.h",
    "detail/split_buffer.h",
    "detail/type_traits/is_allocator.h",
    "detail/memory/align.h",
    "detail/memory_resource/monotonic_buffer_resource.h",
    "detail/memory_resource/pool_options.h",
    "detail/memory_resource/unsynchronized_pool_resource.h",
    "detail/memory_resource/synchronized_pool_resource.h",
    "detail/vector/pmr.h",
    "detail/math/bits.h",
    "detail/math/rounding_functions.h",
    "detail/bit/countl.h",
    "detail/bit/countr.h",
    "detail/bit/invert_if.h",
    "detail/functional/hash.h",
    "detail/functional/operations.h",
    "detail/functional/next_prime.h",
    "detail/math/libm.h",
    "detail/math/transcendental.h",
    "detail/math/special_functions.h",
    "detail/type_traits/builtins.h",
    "detail/type_traits/integral_constant.h",
    "detail/type_traits/enable_if.h",
    "detail/type_traits/conditional.h",
    "detail/type_traits/void_t.h",
    "detail/type_traits/detected_or.h",
    "detail/type_traits/nat.h",
    "detail/type_traits/is_empty.h",
    "detail/type_traits/is_same.h",
    "detail/type_traits/negation.h",
    "detail/type_traits/remove_cv.h",
    "detail/type_traits/remove_const.h",
    "detail/type_traits/remove_volatile.h",
    "detail/type_traits/add_cv_quals.h",
    "detail/type_traits/remove_reference.h",
    "detail/type_traits/add_reference.h",
    "detail/type_traits/remove_pointer.h",
    "detail/type_traits/add_pointer.h",
    "detail/type_traits/decay.h",
    "detail/type_traits/common_type.h",
    "detail/type_traits/is_void.h",
    "detail/type_traits/is_integral.h",
    "detail/type_traits/is_floating_point.h",
    "detail/type_traits/is_null_pointer.h",
    "detail/type_traits/is_array.h",
    "detail/type_traits/is_const.h",
    "detail/type_traits/is_reference.h",
    "detail/type_traits/is_pointer.h",
    "detail/type_traits/is_member_pointer.h",
    "detail/type_traits/is_arithmetic.h",
    "detail/type_traits/is_fundamental.h",
    "detail/type_traits/is_compound.h",
    "detail/type_traits/is_signed.h",
    "detail/type_traits/is_unsigned.h",
    "detail/type_traits/make_signed.h",
    "detail/type_traits/make_unsigned.h",
    "detail/type_traits/rank.h",
    "detail/type_traits/remove_extent.h",
    "detail/type_traits/remove_all_extents.h",
    "detail/type_traits/alignment_of.h",
    "algorithm",
    "execution",
    "numeric",
    "map",
    "set",
    "unordered_map",
    "unordered_set",
    "tuple",
    "detail/containers/avl_tree.h",
    "detail/containers/hash_table.h",
    "detail/string/char_traits.h",
    "detail/reverse_iterator.h",
    "detail/move_iterator.h",
    "detail/iterator.h",
    "detail/deque/pmr.h",
    "detail/algorithms/comp.h",
    "detail/algorithms/min_max.h",
    "detail/algorithms/heap.h",
    "detail/algorithms/non_modifying.h",
    "detail/algorithms/modifying.h",
    "detail/algorithms/binary_search.h",
    "detail/algorithms/partition.h",
    "detail/algorithms/permutation.h",
    "detail/algorithms/merge.h",
    "detail/algorithms/set_ops.h",
    "detail/algorithms/selection.h",
    "detail/algorithms/random.h",
    "compat/config/platform.h",
    "compat/compiler/compiler.h",
    "compat/runtime/runtime.h",
    "stdio.h",
    "stdlib.h",
    "ctype.h",
    "string.h",
    "math.h",
    "errno.h",
    "fenv.h",
];
fn embedded_header(name: &str) -> Option<&'static str> {
    EMBEDDED_HEADERS
        .iter()
        .find(|(header, _)| *header == name)
        .map(|(_, content)| *content)
}

const STDDEF_H: &str = r#"#ifndef _STDDEF_H_
#define _STDDEF_H_
typedef unsigned int size_t;
typedef int ptrdiff_t;
#define NULL 0
#endif
"#;

const STDARG_H: &str = r#"#ifndef _STDARG_H_
#define _STDARG_H_
typedef unsigned char* va_list;
#define va_start(ap, param) ((ap) = (va_list)__builtin_va_start())
#define va_end(ap) ((void)0)
#define va_arg(ap, type) (*(type*)(((ap) += ((sizeof(type) + 7) & ~7u)) - ((sizeof(type) + 7) & ~7u)))
#define va_copy(dest, src) ((dest) = (src))
#endif
"#;
