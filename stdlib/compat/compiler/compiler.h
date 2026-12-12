#ifndef _MINI_STL_COMPAT_COMPILER_COMPILER_H_
#define _MINI_STL_COMPAT_COMPILER_COMPILER_H_

#if defined(__clang__)
#define _MINI_STL_CLANG_DIAG_PUSH _Pragma("clang diagnostic push")
#define _MINI_STL_CLANG_DIAG_POP  _Pragma("clang diagnostic pop")
#define _MINI_STL_CLANG_IGNORE_INLINE_NEW_DELETE _Pragma("clang diagnostic ignored \"-Winline-new-delete\"")
#else
#define _MINI_STL_CLANG_DIAG_PUSH
#define _MINI_STL_CLANG_DIAG_POP
#define _MINI_STL_CLANG_IGNORE_INLINE_NEW_DELETE
#endif

// Upstream libc++ compatibility definitions
#ifndef _LIBCPP_EXPORTED_FROM_ABI
#define _LIBCPP_EXPORTED_FROM_ABI
#endif

#ifndef _LIBCPP_HIDDEN
#define _LIBCPP_HIDDEN
#endif

#ifndef _LIBCPP_NORETURN
#define _LIBCPP_NORETURN
#endif

#ifndef _LIBCPP_HIDE_FROM_ABI
#define _LIBCPP_HIDE_FROM_ABI
#endif

#ifndef _LIBCPP_NODEBUG
#define _LIBCPP_NODEBUG
#endif

#ifndef _LIBCPP_CONSTEXPR
#define _LIBCPP_CONSTEXPR constexpr
#endif

#ifndef _LIBCPP_CONSTEXPR_SINCE_CXX14
#define _LIBCPP_CONSTEXPR_SINCE_CXX14 constexpr
#endif

#ifndef _LIBCPP_CONSTEXPR_SINCE_CXX17
#define _LIBCPP_CONSTEXPR_SINCE_CXX17 constexpr
#endif

#ifndef _LIBCPP_CONSTEXPR_SINCE_CXX20
#define _LIBCPP_CONSTEXPR_SINCE_CXX20 constexpr
#endif

#ifndef _NOEXCEPT
#define _NOEXCEPT noexcept
#endif

#ifndef _NOEXCEPT_
#define _NOEXCEPT_(x) noexcept(x)
#endif

#ifndef _LIBCPP_ASSERT_VALID_ELEMENT_ACCESS
#define _LIBCPP_ASSERT_VALID_ELEMENT_ACCESS(cond, msg) ((void)0)
#endif

#ifndef _LIBCPP_ASSERT_NON_NULL
#define _LIBCPP_ASSERT_NON_NULL(cond, msg) ((void)0)
#endif

#ifndef _LIBCPP_ASSERT_ARGUMENT_WITHIN_DOMAIN
#define _LIBCPP_ASSERT_ARGUMENT_WITHIN_DOMAIN(cond, msg) ((void)0)
#endif

#ifndef _LIBCPP_ASSERT_COMPATIBLE_ALLOCATOR
#define _LIBCPP_ASSERT_COMPATIBLE_ALLOCATOR(cond, msg) ((void)0)
#endif

#ifndef _LIBCPP_ASSERT_PEDANTIC
#define _LIBCPP_ASSERT_PEDANTIC(cond) ((void)0)
#endif

#ifndef _LIBCPP_BEGIN_EXPLICIT_ABI_ANNOTATIONS
#define _LIBCPP_BEGIN_EXPLICIT_ABI_ANNOTATIONS
#endif

#ifndef _LIBCPP_END_EXPLICIT_ABI_ANNOTATIONS
#define _LIBCPP_END_EXPLICIT_ABI_ANNOTATIONS
#endif

#ifndef _LIBCPP_DIAGNOSE_WARNING
#define _LIBCPP_DIAGNOSE_WARNING(...)
#endif

#ifndef _LIBCPP_DISABLE_UBSAN_UNSIGNED_INTEGER_CHECK
#define _LIBCPP_DISABLE_UBSAN_UNSIGNED_INTEGER_CHECK
#endif

#ifndef _LIBCPP_PUSH_MACROS
#define _LIBCPP_PUSH_MACROS
#endif

#ifndef _LIBCPP_POP_MACROS
#define _LIBCPP_POP_MACROS
#endif

// cppbolt has no [[no_unique_address]], so upstream's compressed-pair macros
// expand to plain members. The ABI is cppbolt's own (ADR 0002).
#ifndef _LIBCPP_COMPRESSED_PAIR
#define _LIBCPP_COMPRESSED_PAIR(_T1, _N1, _T2, _N2) _T1 _N1; _T2 _N2
#endif

#ifndef _LIBCPP_COMPRESSED_ELEMENT
#define _LIBCPP_COMPRESSED_ELEMENT(_T1, _N1) _T1 _N1
#endif

#ifndef _LIBCPP_ALIGNOF
#define _LIBCPP_ALIGNOF(...) alignof(__VA_ARGS__)
#endif

#ifndef _ALIGNAS_TYPE
#define _ALIGNAS_TYPE(_Tp) alignas(_Tp)
#endif

#ifndef _LIBCPP_CONCAT3
#define _LIBCPP_CONCAT3(_X, _Y, _Z) _LIBCPP_CONCAT3_IMPL(_X, _Y, _Z)
#define _LIBCPP_CONCAT3_IMPL(_X, _Y, _Z) _X##_Y##_Z
#endif

#define _LIBCPP_ABI_NO_COMPRESSED_PAIR_PADDING 1

#ifndef _LIBCPP_BEGIN_NAMESPACE_STD
#define _LIBCPP_BEGIN_NAMESPACE_STD namespace std {
#endif

#ifndef _LIBCPP_END_NAMESPACE_STD
#define _LIBCPP_END_NAMESPACE_STD }
#endif

// Additional definitions needed by upstream libc++ type_traits internals.
#ifndef _LIBCPP_STD_VER
#define _LIBCPP_STD_VER 17
#endif

// cppbolt always enables WebAssembly exception handling. Native builds use
// the host compiler's flag, so -fno-exceptions keeps throw and catch out of
// the embedded headers while an exception-enabled build keeps them.
#if defined(__CPP_WASM__) || defined(__cpp_exceptions)
#define _LIBCPP_HAS_EXCEPTIONS 1
#else
#define _LIBCPP_HAS_EXCEPTIONS 0
#endif

#ifndef _LIBCPP_HAS_NO_PRAGMA_SYSTEM_HEADER
#define _LIBCPP_HAS_NO_PRAGMA_SYSTEM_HEADER 1
#endif

#ifndef _LIBCPP_NO_SPECIALIZATIONS
#define _LIBCPP_NO_SPECIALIZATIONS
#endif

#ifndef _LIBCPP_DIAGNOSTIC_PUSH
#define _LIBCPP_DIAGNOSTIC_PUSH
#endif

#ifndef _LIBCPP_DIAGNOSTIC_POP
#define _LIBCPP_DIAGNOSTIC_POP
#endif

#ifndef _LIBCPP_CLANG_DIAGNOSTIC_IGNORED
#define _LIBCPP_CLANG_DIAGNOSTIC_IGNORED(x)
#endif

// cppbolt has no 128-bit integers, wide characters or char8_t.
#define _LIBCPP_HAS_INT128 0
#define _LIBCPP_HAS_WIDE_CHARACTERS 0
#define _LIBCPP_HAS_CHAR8_T 0

// Let upstream headers choose their pure-template fallback branches. The only
// primitive without an upstream fallback (`remove_reference`) is supplied by
// detail/type_traits/builtins.h via a cppbolt adaptation of that header.
#define __has_builtin(x) 0
#ifndef __has_warning
#define __has_warning(x) 0
#endif
#ifndef __has_cpp_attribute
#define __has_cpp_attribute(x) 0
#endif
#ifndef __has_feature
#define __has_feature(x) 0
#endif

#endif
