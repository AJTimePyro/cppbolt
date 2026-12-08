#ifndef _MINI_STL_STDLIB_H_
#define _MINI_STL_STDLIB_H_

#include <stddef.h>
#include <compat/runtime/runtime.h>

inline int abs(int __n) { return __n < 0 ? -__n : __n; }
inline long labs(long __n) { return __n < 0 ? -__n : __n; }
inline long long llabs(long long __n) { return __n < 0 ? -__n : __n; }

#define RAND_MAX 2147483647

inline unsigned int* __cppbolt_rand_state() {
    static unsigned int state = 1;
    return &state;
}

inline void srand(unsigned int seed) { *__cppbolt_rand_state() = seed; }

inline int rand() {
    unsigned int* state = __cppbolt_rand_state();
    *state = *state * 1103515245u + 12345u;
    return (int)((*state >> 1) & (unsigned int)RAND_MAX);
}

#endif
