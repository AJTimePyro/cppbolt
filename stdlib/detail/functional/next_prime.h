// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//
//
// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5) `libcxx/src/hash.cpp`.
// The `goto` and `if constexpr` uses are rewritten for cppbolt; the prime
// tables and the 210-wheel search are unchanged.

#ifndef _MINI_STL_DETAIL_FUNCTIONAL_NEXT_PRIME_H_
#define _MINI_STL_DETAIL_FUNCTIONAL_NEXT_PRIME_H_

#include <compat/compiler/compiler.h>
#include <compat/runtime/runtime.h>
#include <cstddef>
#include <algorithm>
#if _LIBCPP_HAS_EXCEPTIONS
#include <stdexcept>
#endif

_LIBCPP_BEGIN_NAMESPACE_STD

namespace __hash_primes {

// Every next_prime(i) for i in [1, 210), plus 0 as a special case.
const unsigned __small_primes[] = {
    0,   2,   3,   5,   7,   11,  13,  17,  19,  23,  29,  31,  37,  41,  43,  47,
    53,  59,  61,  67,  71,  73,  79,  83,  89,  97,  101, 103, 107, 109, 113, 127,
    131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193, 197, 199, 211};

// Potential primes are 210*k + __indices[i] for k >= 1: numbers not divisible
// by 2, 3, 5 or 7.
const unsigned __indices[] = {
    1,   11,  13,  17,  19,  23,  29,  31,  37,  41,  43,  47,  53,  59,  61,  67,
    71,  73,  79,  83,  89,  97,  101, 103, 107, 109, 113, 121, 127, 131, 137, 139,
    143, 149, 151, 157, 163, 167, 169, 173, 179, 181, 187, 191, 193, 197, 199, 209};

// Steps between consecutive potential primes of one 210-wheel.
const unsigned char __increments[] = {
    0, 10, 2, 4, 2, 4, 6, 2, 6, 4, 2, 4, 6, 6, 2, 6, 4, 2, 6, 4, 6, 8, 4, 2,
    4, 2, 4, 8, 6, 4, 6, 2, 4, 6, 2, 6, 6, 4, 2, 4, 6, 2, 6, 4, 2, 4, 2, 10};

} // namespace __hash_primes

inline void __check_next_prime_overflow(size_t __n) {
    if (sizeof(size_t) == 4) {
        if (__n > 0xFFFFFFFB) {
#if _LIBCPP_HAS_EXCEPTIONS
            throw overflow_error("__next_prime overflow");
#else
            abort();
#endif
        }
    } else if (__n > 0xFFFFFFFFFFFFFFC5ull) {
#if _LIBCPP_HAS_EXCEPTIONS
        throw overflow_error("__next_prime overflow");
#else
        abort();
#endif
    }
}

// The lowest prime number >= n, or 0 for n == 0.
inline size_t __next_prime(size_t __n) {
    using namespace __hash_primes;
    const size_t __wheel = 210;
    const size_t __small_count = sizeof(__small_primes) / sizeof(__small_primes[0]);
    if (__n <= __small_primes[__small_count - 1])
        return *lower_bound(__small_primes, __small_primes + __small_count, __n);
    __check_next_prime_overflow(__n);
    const size_t __index_count = sizeof(__indices) / sizeof(__indices[0]);
    const size_t __increment_count = sizeof(__increments) / sizeof(__increments[0]);
    size_t __k = __n / __wheel;
    size_t __in = static_cast<size_t>(
        lower_bound(__indices, __indices + __index_count, __n - __k * __wheel) - __indices);
    __n = __wheel * __k + __indices[__in];
    while (true) {
        bool __composite = false;
        for (size_t __j = 5; __j < __small_count - 1; ++__j) {
            const size_t __p = __small_primes[__j];
            const size_t __q = __n / __p;
            if (__q < __p)
                return __n;
            if (__n == __q * __p) {
                __composite = true;
                break;
            }
        }
        if (!__composite) {
            size_t __i = 211;
            while (!__composite) {
                for (size_t __k2 = 0; __k2 < __increment_count; ++__k2) {
                    __i += __increments[__k2];
                    const size_t __q = __n / __i;
                    if (__q < __i)
                        return __n;
                    if (__n == __q * __i) {
                        __composite = true;
                        break;
                    }
                }
                if (!__composite)
                    __i += 2;
            }
        }
        if (++__in == __index_count) {
            ++__k;
            __in = 0;
        }
        __n = __wheel * __k + __indices[__in];
    }
}

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_FUNCTIONAL_NEXT_PRIME_H_
