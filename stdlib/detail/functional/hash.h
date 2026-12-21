// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5)
// `libcxx/include/__functional/hash.h`. The scalar hash uses memcpy instead of
// union punning, and murmur2 is the only byte-hash implementation: hash values
// are not part of cppbolt's ABI, so the cityhash64 branch is not ported.

#ifndef _LIBCPP_DETAIL_FUNCTIONAL_HASH_H
#define _LIBCPP_DETAIL_FUNCTIONAL_HASH_H

#include <compat/compiler/compiler.h>
#include <compat/runtime/runtime.h>
#include <cstddef>
#include <detail/memory/addressof.h>
#include <detail/type_traits/enable_if.h>
#include <detail/type_traits/integral_constant.h>
#include <type_traits>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Tp, class = void> struct hash;

template <class _Size>
inline _Size __loadword(const void* __p) {
    _Size __r;
    memcpy(addressof(__r), __p, sizeof(__r));
    return __r;
}

// 32-bit murmur2. The word type stays 32 bits on every target so the wasm and
// native results are the same algorithm.
inline unsigned __murmur2(const unsigned char* __data, size_t __len) noexcept {
    const unsigned __m = 0x5bd1e995u;
    const int __r = 24;
    unsigned __h = static_cast<unsigned>(__len);
    for (; __len >= 4; __data += 4, __len -= 4) {
        unsigned __k = __loadword<unsigned>(__data);
        __k *= __m;
        __k ^= __k >> __r;
        __k *= __m;
        __h *= __m;
        __h ^= __k;
    }
    switch (__len) {
    case 3:
        __h ^= static_cast<unsigned>(__data[2]) << 16;
    case 2:
        __h ^= static_cast<unsigned>(__data[1]) << 8;
    case 1:
        __h ^= static_cast<unsigned>(__data[0]);
        __h *= __m;
    }
    __h ^= __h >> 13;
    __h *= __m;
    __h ^= __h >> 15;
    return __h;
}

template <class _Size>
struct __murmur2_or_cityhash {
    _Size operator()(const void* __key, _Size __len) const noexcept {
        return static_cast<_Size>(
            __murmur2(static_cast<const unsigned char*>(__key), static_cast<size_t>(__len)));
    }
};

inline size_t __hash_memory(const void* __ptr, size_t __size) noexcept {
    return __murmur2_or_cityhash<size_t>()(__ptr, __size);
}

template <class _Tp, size_t _N = sizeof(_Tp) / sizeof(size_t)>
struct __scalar_hash {
    size_t operator()(_Tp __v) const noexcept {
        size_t __s[_N] = {};
        memcpy(__s, addressof(__v), sizeof(_Tp));
        return __hash_memory(__s, sizeof(_Tp));
    }
};

template <class _Tp>
struct __scalar_hash<_Tp, 0> {
    size_t operator()(_Tp __v) const noexcept {
        size_t __a = 0;
        memcpy(addressof(__a), addressof(__v), sizeof(_Tp));
        return __a;
    }
};

template <class _Tp>
struct __scalar_hash<_Tp, 1> {
    size_t operator()(_Tp __v) const noexcept {
        size_t __a = 0;
        memcpy(addressof(__a), addressof(__v), sizeof(_Tp));
        return __a;
    }
};

template <class _Tp>
struct hash<_Tp*, void> {
    size_t operator()(_Tp* __v) const noexcept {
        return __hash_memory(addressof(__v), sizeof(__v));
    }
};

template <class _Tp, class = void>
struct __hash_impl {
    __hash_impl() = delete;
    __hash_impl(const __hash_impl&) = delete;
    __hash_impl& operator=(const __hash_impl&) = delete;
};

// The size dispatch lives here because a `sizeof` inside the enable_if of a
// partial specialization is not treated as a substitution failure.
template <class _Tp, bool = (sizeof(_Tp) <= sizeof(size_t))> struct __hash_integral {
    size_t operator()(_Tp __v) const noexcept { return static_cast<size_t>(__v); }
};

template <class _Tp> struct __hash_integral<_Tp, false> : __scalar_hash<_Tp> {};

template <class _Tp>
struct __hash_impl<_Tp, __enable_if_t<is_integral<_Tp>::value && __is_unqualified_v<_Tp> > >
    : __hash_integral<_Tp> {};

template <class _Tp>
struct __hash_impl<_Tp, __enable_if_t<is_floating_point<_Tp>::value && __is_unqualified_v<_Tp> > >
    : __scalar_hash<_Tp> {
    size_t operator()(_Tp __v) const noexcept {
        // -0.0 and 0.0 hash the same.
        if (__v == 0.0f)
            return 0;
        return __scalar_hash<_Tp>()(__v);
    }
};

template <class _Tp, class _Dp>
struct hash : __hash_impl<_Tp> {};

// Defined directly on hash: an enum parameter inherited from __hash_impl is
// not converted from the enum's value type by cppbolt.
template <class _Tp>
struct hash<_Tp, __enable_if_t<is_enum<_Tp>::value && __is_unqualified_v<_Tp> > > {
    size_t operator()(_Tp __v) const noexcept {
        using type = typename underlying_type<_Tp>::type;
        return __hash_impl<type>()(static_cast<type>(__v));
    }
};

template <>
struct hash<nullptr_t, void> {
    size_t operator()(nullptr_t) const noexcept { return 662607004ull; }
};

template <class _Key, class _Hash>
using __check_hash_requirements =
    integral_constant<bool,
                      is_copy_constructible<_Hash>::value && is_move_constructible<_Hash>::value
                          && __is_invocable_r_v<size_t, _Hash, const _Key&> >;

template <class _Key, class _Hash = hash<_Key> >
using __has_enabled_hash = integral_constant<bool,
                                            __check_hash_requirements<_Key, _Hash>::value
                                                && is_default_constructible<_Hash>::value>;

// A pack expansion of a member value inside a template argument list does not
// parse in cppbolt, so this helper does not SFINAE-restrict its type.
template <class _Type, class... _Keys>
using __enable_hash_helper = _Type;

_LIBCPP_END_NAMESPACE_STD

#endif // _LIBCPP_DETAIL_FUNCTIONAL_HASH_H
