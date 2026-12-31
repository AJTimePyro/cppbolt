//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

// cppbolt shim for libc++'s test/support/test_macros.h, providing only the
// macros the upstream <bitset> tests use, with cppbolt's C++17 values:
// C++20/23-gated sections stay disabled (TEST_STD_VER is 17), exceptions
// are available, and constant evaluation is reported as runtime.

#ifndef TEST_MACROS_H
#define TEST_MACROS_H

#include <type_traits>

#define TEST_CONSTEXPR
#define TEST_CONSTEXPR_CXX23
#define TEST_CONSTEXPR_CXX14
#define ASSERT_NOEXCEPT(expr) static_assert(noexcept(expr), #expr)
#define ASSERT_SAME_TYPE(a, b) static_assert(std::is_same<a, b>::value)
#define LIBCPP_ASSERT(expr) assert(expr)
#define TEST_CONSTEXPR_CXX20
#define TEST_STD_VER 17
#define TEST_IS_CONSTANT_EVALUATED false
#define TEST_MSVC_DIAGNOSTIC_IGNORED(x)

#endif // TEST_MACROS_H
