#ifndef _MINI_STL_STRING_H_
#define _MINI_STL_STRING_H_

#ifndef _LIBCPP_STRING_H
#define _LIBCPP_STRING_H
#endif

#ifdef __CPP_WASM__

#include <errno.h>
#include <stddef.h>

void __cppbolt_memory_copy(void* __dest, const void* __src, size_t __n);
void __cppbolt_memory_fill(void* __dest, int __c, size_t __n);

inline void* memcpy(void* __dest, const void* __src, size_t __n) {
    __cppbolt_memory_copy(__dest, __src, __n);
    return __dest;
}

inline void* memmove(void* __dest, const void* __src, size_t __n) {
    __cppbolt_memory_copy(__dest, __src, __n);
    return __dest;
}

inline void* memset(void* __dest, int __c, size_t __n) {
    __cppbolt_memory_fill(__dest, __c, __n);
    return __dest;
}

inline int memcmp(const void* __s1, const void* __s2, size_t __n) {
    const unsigned char* __a = (const unsigned char*)__s1;
    const unsigned char* __b = (const unsigned char*)__s2;
    for (size_t __i = 0; __i < __n; ++__i) {
        if (__a[__i] != __b[__i]) {
            return (int)__a[__i] - (int)__b[__i];
        }
    }
    return 0;
}

inline const void* memchr(const void* __s, int __c, size_t __n) {
    const unsigned char* __p = (const unsigned char*)__s;
    unsigned char __target = (unsigned char)__c;
    for (size_t __i = 0; __i < __n; ++__i) {
        if (__p[__i] == __target) {
            return __p + __i;
        }
    }
    return NULL;
}

inline void* memchr(void* __s, int __c, size_t __n) {
    return const_cast<void*>(memchr(const_cast<const void*>(__s), __c, __n));
}

inline size_t strlen(const char* __s) {
    if (!__s) return 0;
    size_t __len = 0;
    while (__s[__len] != '\0') {
        ++__len;
    }
    return __len;
}

inline char* strcpy(char* __dest, const char* __src) {
    char* __d = __dest;
    while ((*__d++ = *__src++) != '\0') {
    }
    return __dest;
}

inline char* strncpy(char* __dest, const char* __src, size_t __n) {
    size_t __i = 0;
    for (; __i < __n && __src[__i] != '\0'; ++__i) {
        __dest[__i] = __src[__i];
    }
    for (; __i < __n; ++__i) {
        __dest[__i] = '\0';
    }
    return __dest;
}

inline char* strcat(char* __dest, const char* __src) {
    char* __d = __dest + strlen(__dest);
    while ((*__d++ = *__src++) != '\0') {
    }
    return __dest;
}

inline char* strncat(char* __dest, const char* __src, size_t __n) {
    char* __d = __dest + strlen(__dest);
    size_t __i = 0;
    for (; __i < __n && __src[__i] != '\0'; ++__i) {
        __d[__i] = __src[__i];
    }
    __d[__i] = '\0';
    return __dest;
}

inline int strcmp(const char* __s1, const char* __s2) {
    if (!__s1 && !__s2) return 0;
    if (!__s1) return -1;
    if (!__s2) return 1;
    while (*__s1 != '\0' && *__s1 == *__s2) {
        ++__s1;
        ++__s2;
    }
    return (int)(unsigned char)*__s1 - (int)(unsigned char)*__s2;
}

inline int strncmp(const char* __s1, const char* __s2, size_t __n) {
    for (size_t __i = 0; __i < __n; ++__i) {
        unsigned char __c1 = (unsigned char)__s1[__i];
        unsigned char __c2 = (unsigned char)__s2[__i];
        if (__c1 != __c2) {
            return (int)__c1 - (int)__c2;
        }
        if (__c1 == '\0') {
            return 0;
        }
    }
    return 0;
}

// cppbolt supports only the classic "C" locale.
inline int strcoll(const char* __s1, const char* __s2) {
    return strcmp(__s1, __s2);
}

inline size_t strxfrm(char* __dest, const char* __src, size_t __n) {
    size_t __len = strlen(__src);
    if (__n > 0) {
        size_t __copy = __len < __n ? __len : __n - 1;
        memcpy(__dest, __src, __copy);
        __dest[__copy] = '\0';
    }
    return __len;
}

inline const char* strchr(const char* __s, int __c) {
    unsigned char __target = (unsigned char)__c;
    for (;; ++__s) {
        if ((unsigned char)*__s == __target) {
            return __s;
        }
        if (*__s == '\0') {
            return NULL;
        }
    }
}

inline char* strchr(char* __s, int __c) {
    return const_cast<char*>(strchr(const_cast<const char*>(__s), __c));
}

inline const char* strrchr(const char* __s, int __c) {
    unsigned char __target = (unsigned char)__c;
    const char* __last = NULL;
    for (;; ++__s) {
        if ((unsigned char)*__s == __target) {
            __last = __s;
        }
        if (*__s == '\0') {
            return __last;
        }
    }
}

inline char* strrchr(char* __s, int __c) {
    return const_cast<char*>(strrchr(const_cast<const char*>(__s), __c));
}

inline size_t strcspn(const char* __s1, const char* __s2) {
    size_t __i = 0;
    while (__s1[__i] != '\0' && strchr(__s2, (unsigned char)__s1[__i]) == NULL) {
        ++__i;
    }
    return __i;
}

inline size_t strspn(const char* __s1, const char* __s2) {
    size_t __i = 0;
    while (__s1[__i] != '\0' && strchr(__s2, (unsigned char)__s1[__i]) != NULL) {
        ++__i;
    }
    return __i;
}

inline const char* strpbrk(const char* __s1, const char* __s2) {
    for (; *__s1 != '\0'; ++__s1) {
        if (strchr(__s2, (unsigned char)*__s1) != NULL) {
            return __s1;
        }
    }
    return NULL;
}

inline char* strpbrk(char* __s1, const char* __s2) {
    return const_cast<char*>(strpbrk(const_cast<const char*>(__s1), __s2));
}

inline const char* strstr(const char* __haystack, const char* __needle) {
    if (*__needle == '\0') {
        return __haystack;
    }
    for (; *__haystack != '\0'; ++__haystack) {
        const char* __h = __haystack;
        const char* __n = __needle;
        while (*__h != '\0' && *__n != '\0' && *__h == *__n) {
            ++__h;
            ++__n;
        }
        if (*__n == '\0') {
            return __haystack;
        }
    }
    return NULL;
}

inline char* strstr(char* __haystack, const char* __needle) {
    return const_cast<char*>(strstr(const_cast<const char*>(__haystack), __needle));
}

inline char* strtok(char* __str, const char* __delim) {
    // Single translation unit on WASM makes a function-local static process-wide.
    static char* __saved = NULL;
    char* __cur = __str != NULL ? __str : __saved;
    if (__cur == NULL) {
        return NULL;
    }
    __cur += strspn(__cur, __delim);
    if (*__cur == '\0') {
        __saved = NULL;
        return NULL;
    }
    char* __start = __cur;
    __cur += strcspn(__cur, __delim);
    if (*__cur != '\0') {
        *__cur = '\0';
        __saved = __cur + 1;
    } else {
        __saved = NULL;
    }
    return __start;
}

inline char* strerror(int __errnum) {
    static char __unknown[32];
    if (__errnum == 0) return (char*)"Success";
    if (__errnum == EDOM) return (char*)"Numerical argument out of domain";
    if (__errnum == ERANGE) return (char*)"Numerical result out of range";
    if (__errnum == EILSEQ) {
        return (char*)"Invalid or incomplete multibyte or wide character";
    }

    const char* __prefix = "Unknown error ";
    size_t __pos = 0;
    while (__prefix[__pos] != '\0') {
        __unknown[__pos] = __prefix[__pos];
        ++__pos;
    }
    unsigned int __mag;
    if (__errnum < 0) {
        __unknown[__pos++] = '-';
        __mag = 0u - (unsigned int)__errnum;
    } else {
        __mag = (unsigned int)__errnum;
    }
    char __digits[16];
    size_t __ndigits = 0;
    do {
        __digits[__ndigits++] = (char)('0' + (__mag % 10u));
        __mag /= 10u;
    } while (__mag != 0u);
    while (__ndigits > 0) {
        __unknown[__pos++] = __digits[--__ndigits];
    }
    __unknown[__pos] = '\0';
    return __unknown;
}

#else
#include_next <string.h>

// Match upstream libc++ fallback overloads for C libraries that do not expose
// const/non-const C++ prototypes in <string.h>. Clang's enable_if attribute
// resolves the return-type conflict with a single C prototype (as in libc++'s
// _LIBCPP_PREFERRED_OVERLOAD).
#if defined(__cplusplus) && !defined(__CORRECT_ISO_CPP_STRING_H_PROTO) && \
    !defined(_LIBCPP_MSVCRT) && !defined(_STRING_H_CPLUSPLUS_98_CONFORMANCE_) && \
    defined(__clang__)
#define _CPPBOLT_PREFERRED_OVERLOAD __attribute__((__enable_if__(true, "")))
extern "C++" {
inline _CPPBOLT_PREFERRED_OVERLOAD const char* strchr(const char* __s, int __c) {
    return __builtin_strchr(__s, __c);
}
inline _CPPBOLT_PREFERRED_OVERLOAD char* strchr(char* __s, int __c) {
    return __builtin_strchr(__s, __c);
}

inline _CPPBOLT_PREFERRED_OVERLOAD const char* strpbrk(const char* __s1, const char* __s2) {
    return __builtin_strpbrk(__s1, __s2);
}
inline _CPPBOLT_PREFERRED_OVERLOAD char* strpbrk(char* __s1, const char* __s2) {
    return __builtin_strpbrk(__s1, __s2);
}

inline _CPPBOLT_PREFERRED_OVERLOAD const char* strrchr(const char* __s, int __c) {
    return __builtin_strrchr(__s, __c);
}
inline _CPPBOLT_PREFERRED_OVERLOAD char* strrchr(char* __s, int __c) {
    return __builtin_strrchr(__s, __c);
}

inline _CPPBOLT_PREFERRED_OVERLOAD const void* memchr(const void* __s, int __c, size_t __n) {
    return __builtin_memchr(__s, __c, __n);
}
inline _CPPBOLT_PREFERRED_OVERLOAD void* memchr(void* __s, int __c, size_t __n) {
    return __builtin_memchr(__s, __c, __n);
}

inline _CPPBOLT_PREFERRED_OVERLOAD const char* strstr(const char* __s1, const char* __s2) {
    return __builtin_strstr(__s1, __s2);
}
inline _CPPBOLT_PREFERRED_OVERLOAD char* strstr(char* __s1, const char* __s2) {
    return __builtin_strstr(__s1, __s2);
}
}
#undef _CPPBOLT_PREFERRED_OVERLOAD
#endif
#endif

#endif
