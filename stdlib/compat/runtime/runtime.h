#ifndef _MINI_STL_COMPAT_RUNTIME_RUNTIME_H_
#define _MINI_STL_COMPAT_RUNTIME_RUNTIME_H_

#include <stddef.h>
#include <string.h>
#include <compat/config/platform.h>
#include <compat/compiler/compiler.h>

#if defined(_MINI_STL_PLATFORM_WASM)
extern "C" {
    void* malloc(size_t);
    void free(void*);
    int printf(const char*, ...);
    void exit(int);
    void __cppbolt_exit_immediately(int);
    void print_char(int c);
    int print_int(long long value, int radix, int width, int precision, int flags);
    int read_char(void);
}

inline void abort() {
    __cppbolt_exit_immediately(134);
}
#else
extern "C" {
    void* malloc(size_t);
    void free(void*);
    void exit(int);
    void abort();
    int printf(const char*, ...);
    int snprintf(char*, size_t, const char*, ...);
}
#endif

namespace std {
#if _LIBCPP_HAS_EXCEPTIONS
// Declared here so every header that throws out_of_range can see it at the
// point of definition; the (throwing) definition itself lives in <stdexcept>,
// which completes out_of_range. Headers with throwing call sites include
// <stdexcept> at their end so they are self-sufficient, including <string>
// (after the namespace, before the guard). <string_view> is the exception:
// an end-include there breaks because <stdexcept> uses basic_string, which
// registration has not reached yet. A TU using string_view throwing paths
// must include <stdexcept> itself (before <string_view> also works).
inline void __throw_out_of_range(const char* msg);
#else
inline void __throw_out_of_range(const char* msg) {
    printf("std::out_of_range: %s\n", msg ? msg : "");
#if defined(_MINI_STL_PLATFORM_WASM)
    __cppbolt_exit_immediately(1);
#else
    exit(1);
#endif
}
#endif // _LIBCPP_HAS_EXCEPTIONS
}

#endif
