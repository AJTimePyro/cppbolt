#ifndef _MINI_STL_STDLIB_H_
#define _MINI_STL_STDLIB_H_

#include <stddef.h>
#include <compat/runtime/runtime.h>

inline int abs(int __n) { return __n < 0 ? -__n : __n; }
inline long labs(long __n) { return __n < 0 ? -__n : __n; }
inline long long llabs(long long __n) { return __n < 0 ? -__n : __n; }

#endif
