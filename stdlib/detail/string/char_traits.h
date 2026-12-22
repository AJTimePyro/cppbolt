#ifndef _MINI_STL_DETAIL_STRING_CHAR_TRAITS_H_
#define _MINI_STL_DETAIL_STRING_CHAR_TRAITS_H_

#include <compat/compiler/compiler.h>
#include <cstddef>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _CharT>
struct char_traits;

// shortcut: off_type, pos_type and state_type are omitted because cppbolt has
// no streamoff, streampos or mbstate_t; string_view and the streams never use
// them.
template <>
struct char_traits<char> {
    typedef char char_type;
    typedef int int_type;

    static _LIBCPP_CONSTEXPR void assign(char_type& __c, const char_type& __a) _NOEXCEPT {
        __c = __a;
    }

    static char_type* assign(char_type* __p, size_t __n, char_type __a) {
        for (size_t __i = 0; __i < __n; ++__i) __p[__i] = __a;
        return __p;
    }

    static _LIBCPP_CONSTEXPR bool eq(char_type __a, char_type __b) _NOEXCEPT { return __a == __b; }

    static _LIBCPP_CONSTEXPR bool lt(char_type __a, char_type __b) _NOEXCEPT {
        return (unsigned char)__a < (unsigned char)__b;
    }

    static int compare(const char_type* __s1, const char_type* __s2, size_t __n) {
        for (size_t __i = 0; __i < __n; ++__i) {
            if ((unsigned char)__s1[__i] < (unsigned char)__s2[__i]) return -1;
            if ((unsigned char)__s1[__i] > (unsigned char)__s2[__i]) return 1;
        }
        return 0;
    }

    static size_t length(const char_type* __s) {
        size_t __n = 0;
        while (__s[__n] != char_type()) ++__n;
        return __n;
    }

    static const char_type* find(const char_type* __s, size_t __n, const char_type& __a) {
        for (size_t __i = 0; __i < __n; ++__i) {
            if (eq(__s[__i], __a)) return __s + __i;
        }
        return nullptr;
    }

    static char_type* move(char_type* __s1, const char_type* __s2, size_t __n) {
        if (__s1 < __s2) {
            for (size_t __i = 0; __i < __n; ++__i) __s1[__i] = __s2[__i];
        } else if (__s2 < __s1) {
            for (size_t __i = __n; __i > 0; --__i) __s1[__i - 1] = __s2[__i - 1];
        }
        return __s1;
    }

    static char_type* copy(char_type* __s1, const char_type* __s2, size_t __n) {
        for (size_t __i = 0; __i < __n; ++__i) __s1[__i] = __s2[__i];
        return __s1;
    }

    static _LIBCPP_CONSTEXPR int_type not_eof(int_type __c) _NOEXCEPT {
        return eq_int_type(__c, eof()) ? 0 : __c;
    }

    static _LIBCPP_CONSTEXPR char_type to_char_type(int_type __c) _NOEXCEPT {
        return char_type(__c);
    }

    static _LIBCPP_CONSTEXPR int_type to_int_type(char_type __c) _NOEXCEPT {
        return int_type((unsigned char)__c);
    }

    static _LIBCPP_CONSTEXPR bool eq_int_type(int_type __c1, int_type __c2) _NOEXCEPT {
        return __c1 == __c2;
    }

    static _LIBCPP_CONSTEXPR int_type eof() _NOEXCEPT { return int_type(-1); }
};

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_STRING_CHAR_TRAITS_H_
