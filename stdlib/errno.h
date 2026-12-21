#ifndef _MINI_STL_ERRNO_H_
#define _MINI_STL_ERRNO_H_

#ifdef __CPP_WASM__
// A single translation unit links the whole program, so one function-local
// static is the process-wide errno storage shared by every header.
inline int* __cppbolt_errno_location() {
    static int __value = 0;
    return &__value;
}
#define errno (*__cppbolt_errno_location())

// Match the conventional Linux values so native differential tests agree.
#define EDOM 33
#define ERANGE 34
#define EILSEQ 84
#else
#include_next <errno.h>
#endif

#endif
