// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5) libcxx/include/wchar.h,
// which forwards to the host <wchar.h>. cppbolt has no host wchar.h, so the
// wide string functions are implemented inline here over wchar_t, following
// the pattern of cppbolt's <string.h>. Only the wmem* family and wcslen are
// provided; the stream and conversion functions are out of scope.

#ifndef _CPPBOLT_WCHAR_H_
#define _CPPBOLT_WCHAR_H_

#ifndef _LIBCPP_WCHAR_H
#define _LIBCPP_WCHAR_H
#endif

#ifdef __CPP_WASM__

#include <stddef.h>

typedef unsigned int wint_t;

#ifndef WEOF
#define WEOF ((wint_t)-1)
#endif

struct mbstate_t {
    int __opaque;
};

inline size_t wcslen(const wchar_t* __s) {
    if (!__s) return 0;
    size_t __len = 0;
    while (__s[__len] != L'\0') {
        ++__len;
    }
    return __len;
}

inline wchar_t* wmemcpy(wchar_t* __dest, const wchar_t* __src, size_t __n) {
    wchar_t* __d = __dest;
    const wchar_t* __s = __src;
    for (size_t __i = 0; __i < __n; ++__i) {
        *__d++ = *__s++;
    }
    return __dest;
}

inline wchar_t* wmemmove(wchar_t* __dest, const wchar_t* __src, size_t __n) {
    if (__dest < __src) {
        wchar_t* __d = __dest;
        const wchar_t* __s = __src;
        for (size_t __i = 0; __i < __n; ++__i) {
            *__d++ = *__s++;
        }
    } else {
        wchar_t* __d = __dest + __n;
        const wchar_t* __s = __src + __n;
        for (size_t __i = 0; __i < __n; ++__i) {
            *--__d = *--__s;
        }
    }
    return __dest;
}

inline wchar_t* wmemset(wchar_t* __dest, wchar_t __c, size_t __n) {
    wchar_t* __d = __dest;
    for (size_t __i = 0; __i < __n; ++__i) {
        *__d++ = __c;
    }
    return __dest;
}

inline int wmemcmp(const wchar_t* __s1, const wchar_t* __s2, size_t __n) {
    const wchar_t* __a = __s1;
    const wchar_t* __b = __s2;
    for (size_t __i = 0; __i < __n; ++__i) {
        if (__a[__i] != __b[__i]) {
            return (int)__a[__i] - (int)__b[__i];
        }
    }
    return 0;
}

inline const wchar_t* wmemchr(const wchar_t* __s, wchar_t __c, size_t __n) {
    const wchar_t* __p = __s;
    for (size_t __i = 0; __i < __n; ++__i) {
        if (__p[__i] == __c) {
            return __p + __i;
        }
    }
    return nullptr;
}

inline wchar_t* wmemchr(wchar_t* __s, wchar_t __c, size_t __n) {
    return const_cast<wchar_t*>(wmemchr(const_cast<const wchar_t*>(__s), __c, __n));
}

#else

#include_next <wchar.h>

#endif // __CPP_WASM__

#endif // _CPPBOLT_WCHAR_H_
