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

inline void __cppbolt_stderr_str(const char* s) {
    if (!s) return;
    while (*s) {
        print_int((unsigned char)*s++, 0, 0, 0, 0);
    }
}

inline void __cppbolt_stderr_int(int value) {
    char buf[16];
    int i = 0;
    unsigned int n = (unsigned int)value;
    do {
        buf[i++] = (char)('0' + (n % 10));
        n /= 10;
    } while (n > 0);
    while (i > 0) {
        print_int((unsigned char)buf[--i], 0, 0, 0, 0);
    }
}

inline void __cppbolt_assert_fail(const char* expr, const char* file, int line, const char* func) {
    __cppbolt_stderr_str("Assertion failed: ");
    __cppbolt_stderr_str(expr);
    __cppbolt_stderr_str(", function ");
    __cppbolt_stderr_str(func);
    __cppbolt_stderr_str(", file ");
    __cppbolt_stderr_str(file);
    __cppbolt_stderr_str(", line ");
    __cppbolt_stderr_int(line);
    print_int('\n', 0, 0, 0, 0);
    __cppbolt_exit_immediately(134);
}
#else
extern "C" {
    struct _IO_FILE;
    typedef struct _IO_FILE FILE;
    extern FILE* stderr;
    void* malloc(size_t);
    void free(void*);
    void exit(int);
    void abort();
    int printf(const char*, ...);
    int fprintf(FILE*, const char*, ...);
    int snprintf(char*, size_t, const char*, ...);
}

inline void __cppbolt_assert_fail(const char* expr, const char* file, int line, const char* func) {
    fprintf(
        stderr,
        "Assertion failed: %s, function %s, file %s, line %d\n",
        expr ? expr : "",
        func ? func : "",
        file ? file : "",
        line);
    abort();
}
#endif

namespace std {
#if _LIBCPP_HAS_EXCEPTIONS
// Declared here so headers that throw out_of_range can see it at the point of
// definition; <stdexcept> defines it using __cppbolt_refstring without
// depending on <string>.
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
