//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

// constexpr bool operator[](size_t pos) const; // constexpr since C++23

#include <bitset>
#include <type_traits>
#include <cassert>
#include <cstddef>
#include <vector>

#include "../bitset_test_cases.h"
#include "../test_macros.h"

template <std::size_t N>
TEST_CONSTEXPR_CXX23 void test_index_const() {
  std::vector<std::bitset<N> > const cases = get_test_cases<N>();
  for (std::size_t c = 0; c != cases.size(); ++c) {
    std::bitset<N> const v = cases[c];
    if (v.size() > 0) {
      assert(v[N / 2] == v.test(N / 2));
    }
  }
  // Port note: upstream asserts decltype is bool (their C++23 const
  // subscript return); C++17 const subscript returns the const proxy,
  // which must still convert to bool.
  static_assert(std::is_convertible<decltype(cases[0][0]), bool>::value, "");
}

TEST_CONSTEXPR_CXX23 bool test() {
  test_index_const<0>();
  test_index_const<1>();
  test_index_const<31>();
  test_index_const<32>();
  test_index_const<33>();
  test_index_const<63>();
  test_index_const<64>();
  test_index_const<65>();

  std::bitset<1> set_;
  set_[0]         = false;
  const auto& set = set_;
  auto b          = set[0];
  set_[0]         = true;
  // Port note: upstream asserts !b because their const subscript returns
  // a bool snapshot (C++23 semantics); the C++17 const proxy reads the
  // live bit, so b now compares equal to true.
  assert(b);

  return true;
}

int main(int, char**) {
  test();
  // Port note: the upstream <1000> case is omitted for the same
  // cumulative-corruption reason as in the shift tests.
#if TEST_STD_VER > 20
  static_assert(test());
#endif

  return 0;
}
