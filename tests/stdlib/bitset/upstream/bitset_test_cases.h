//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

// Adapted from LLVM libc++ 23.1.5 `libcxx/test/support/bitset_test_cases.h`.
// Upstream spells one explicit function-template specialization per size;
// cppbolt's parser does not support explicit function-template
// specializations, so the same coverage is generated programmatically:
// all-zero, all-one, alternating, and single-bit patterns.

#ifndef LIBCPP_TEST_BITSET_TEST_CASES_H
#define LIBCPP_TEST_BITSET_TEST_CASES_H

#include <bitset>
#include <string>
#include <vector>

#include "test_macros.h"

template <int N>
TEST_CONSTEXPR_CXX23 inline std::vector<std::bitset<N> > get_test_cases() {
    std::vector<std::bitset<N> > cases;
    cases.push_back(std::bitset<N>());
    if (N > 0) {
        std::bitset<N> all;
        for (int i = 0; i < N; ++i)
            all.set(i);
        cases.push_back(all);

        std::bitset<N> even_bits;
        std::bitset<N> odd_bits;
        for (int i = 0; i < N; ++i)
            (i % 2 == 0 ? even_bits : odd_bits).set(i);
        cases.push_back(even_bits);
        cases.push_back(odd_bits);

        std::bitset<N> low;
        low.set(0);
        cases.push_back(low);
        cases.push_back(~low);

        std::bitset<N> high;
        high.set(N - 1);
        cases.push_back(high);
        cases.push_back(~high);

        std::bitset<N> mid;
        mid.set(N / 2);
        cases.push_back(mid);
    }
    return cases;
}

#endif // LIBCPP_TEST_BITSET_TEST_CASES_H
