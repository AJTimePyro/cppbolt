// The `__math` spellings used by upstream libc++ internals, backed by the
// C++17 <cmath> overloads.

#ifndef _MINI_STL_DETAIL_MATH_ROUNDING_FUNCTIONS_H_
#define _MINI_STL_DETAIL_MATH_ROUNDING_FUNCTIONS_H_

#include <cmath>

_LIBCPP_BEGIN_NAMESPACE_STD

namespace __math {
inline float ceil(float __x) { return ::ceilf(__x); }
inline double ceil(double __x) { return ::ceil(__x); }
inline long double ceil(long double __x) { return ::ceill(__x); }
} // namespace __math

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_MATH_ROUNDING_FUNCTIONS_H_
