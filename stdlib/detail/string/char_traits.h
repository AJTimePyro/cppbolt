// -*- C++ -*-
//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5)
// libcxx/include/__string/char_traits.h. The find/search helper functions
// and constexpr c-functions are omitted (string_view does not use them yet);
// the wide memory operations call cppbolt's <wchar.h> implementations
// instead of __constexpr_wmem*.
//
// Adapted from LLVM libc++ 23.1.5 libcxx/include/__ios/fpos.h; fpos lives
// here (rather than <iosfwd>) because char_traits needs streampos.
// shortcut: the wide specializations repeat the base typedefs and spell
// concrete char types in signatures because cppbolt does not resolve
// inherited typedefs in dependent contexts.

#ifndef _MINI_STL_DETAIL_STRING_CHAR_TRAITS_H_
#define _MINI_STL_DETAIL_STRING_CHAR_TRAITS_H_

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <cstdint>
#include <cwchar>
#include <string.h>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _CharT>
struct char_traits;

typedef long long streamoff;

template <class _State>
struct fpos {
private:
    _State __state_;
    streamoff __off_;

public:
    fpos(streamoff __off = streamoff()) : __state_(), __off_(__off) {}

    operator streamoff() const { return __off_; }

    _State state() const { return __state_; }
    void state(_State __st) { __state_ = __st; }

    fpos& operator+=(streamoff __off) {
        __off_ += __off;
        return *this;
    }

    fpos operator+(streamoff __off) const {
        fpos __r = *this;
        __r += __off;
        return __r;
    }

    fpos operator-(streamoff __off) const {
        fpos __r = *this;
        __r -= __off;
        return __r;
    }

    fpos& operator-=(streamoff __off) {
        __off_ -= __off;
        return *this;
    }

};

template <class _State>
streamoff operator-(const fpos<_State>& __x, const fpos<_State>& __y) {
    return streamoff(__x) - streamoff(__y);
}

template <class _State>
bool operator==(const fpos<_State>& __x, const fpos<_State>& __y) {
    return streamoff(__x) == streamoff(__y);
}

template <class _State>
bool operator!=(const fpos<_State>& __x, const fpos<_State>& __y) {
    return streamoff(__x) != streamoff(__y);
}

typedef fpos<mbstate_t> streampos;

template <>
struct char_traits<char> {
    typedef char char_type;
    typedef int int_type;
    typedef streamoff off_type;
    typedef streampos pos_type;
    typedef mbstate_t state_type;

    static _LIBCPP_CONSTEXPR void assign(char_type& __c, const char_type& __a) _NOEXCEPT {
        __c = __a;
    }

    static char_type* assign(char_type* __p, size_t __n, char_type __a) {
        if (__n != 0) ::memset(__p, (unsigned char)__a, __n);
        return __p;
    }

    static _LIBCPP_CONSTEXPR bool eq(char_type __a, char_type __b) _NOEXCEPT { return __a == __b; }

    static _LIBCPP_CONSTEXPR bool lt(char_type __a, char_type __b) _NOEXCEPT {
        return (unsigned char)__a < (unsigned char)__b;
    }

    static int compare(const char_type* __s1, const char_type* __s2, size_t __n) {
        if (__n == 0) return 0;
        int __cmp = ::memcmp(__s1, __s2, __n);
        return (__cmp > 0) - (__cmp < 0);
    }

    static size_t length(const char_type* __s) {
        return ::strlen(__s);
    }

    static const char_type* find(const char_type* __s, size_t __n, const char_type& __a) {
        if (__n == 0) return nullptr;
        return static_cast<const char_type*>(::memchr(__s, (unsigned char)__a, __n));
    }

    static char_type* move(char_type* __s1, const char_type* __s2, size_t __n) {
        if (__n != 0 && __s1 != __s2) ::memmove(__s1, __s2, __n);
        return __s1;
    }

    static char_type* copy(char_type* __s1, const char_type* __s2, size_t __n) {
        if (__n != 0 && __s1 != __s2) ::memcpy(__s1, __s2, __n);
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

template <class _CharT, class _IntT, _IntT _EOFVal>
struct __char_traits_base {
    typedef _CharT char_type;
    typedef _IntT int_type;
    typedef streamoff off_type;
    typedef fpos<mbstate_t> pos_type;
    typedef mbstate_t state_type;

    static _LIBCPP_CONSTEXPR void assign(char_type& __c1, const char_type& __c2) _NOEXCEPT {
        __c1 = __c2;
    }

    static _LIBCPP_CONSTEXPR bool eq(char_type __c1, char_type __c2) _NOEXCEPT {
        return __c1 == __c2;
    }

    static _LIBCPP_CONSTEXPR bool lt(char_type __c1, char_type __c2) _NOEXCEPT { return __c1 < __c2; }

    static char_type* move(char_type* __s1, const char_type* __s2, size_t __n) {
        if (__s1 == __s2) return __s1;
        if (__s1 < __s2) {
            for (size_t __i = 0; __i < __n; ++__i) __s1[__i] = __s2[__i];
        } else {
            for (size_t __i = __n; __i != 0; --__i) __s1[__i - 1] = __s2[__i - 1];
        }
        return __s1;
    }

    static char_type* copy(char_type* __s1, const char_type* __s2, size_t __n) {
        for (size_t __i = 0; __i < __n; ++__i) __s1[__i] = __s2[__i];
        return __s1;
    }

    static char_type* assign(char_type* __s, size_t __n, char_type __a) {
        for (size_t __i = 0; __i < __n; ++__i) __s[__i] = __a;
        return __s;
    }

    static _LIBCPP_CONSTEXPR int_type not_eof(int_type __c) _NOEXCEPT {
        return eq_int_type(__c, eof()) ? static_cast<int_type>(~eof()) : __c;
    }

    static _LIBCPP_CONSTEXPR char_type to_char_type(int_type __c) _NOEXCEPT {
        return char_type(__c);
    }

    static _LIBCPP_CONSTEXPR int_type to_int_type(char_type __c) _NOEXCEPT {
        return int_type(__c);
    }

    static _LIBCPP_CONSTEXPR bool eq_int_type(int_type __c1, int_type __c2) _NOEXCEPT {
        return __c1 == __c2;
    }

    static _LIBCPP_CONSTEXPR int_type eof() _NOEXCEPT { return _EOFVal; }
};

template <>
struct char_traits<wchar_t> : __char_traits_base<wchar_t, wint_t, static_cast<wint_t>(WEOF)> {
    typedef wchar_t char_type;
    typedef wint_t int_type;
    typedef streamoff off_type;
    typedef fpos<mbstate_t> pos_type;
    typedef mbstate_t state_type;

    static int compare(const wchar_t* __s1, const wchar_t* __s2, size_t __n) {
        if (__n == 0) return 0;
        int __cmp = ::wmemcmp(__s1, __s2, __n);
        return (__cmp > 0) - (__cmp < 0);
    }

    static size_t length(const wchar_t* __s) {
        return ::wcslen(__s);
    }

    static const wchar_t* find(const wchar_t* __s, size_t __n, const wchar_t& __a) {
        if (__n == 0) return nullptr;
        return ::wmemchr(__s, __a, __n);
    }
};

template <>
struct char_traits<char16_t>
    : __char_traits_base<char16_t, uint_least16_t, static_cast<uint_least16_t>(0xFFFF)> {
    typedef char16_t char_type;
    typedef uint_least16_t int_type;
    typedef streamoff off_type;
    typedef fpos<mbstate_t> pos_type;
    typedef mbstate_t state_type;

    static int compare(const char16_t* __s1, const char16_t* __s2, size_t __n) {
        for (; __n; --__n, ++__s1, ++__s2) {
            if (lt(*__s1, *__s2)) return -1;
            if (lt(*__s2, *__s1)) return 1;
        }
        return 0;
    }

    static size_t length(const char16_t* __s) {
        size_t __len = 0;
        for (; !eq(*__s, char16_t(0)); ++__s) ++__len;
        return __len;
    }

    static const char16_t* find(const char16_t* __s, size_t __n, const char16_t& __a) {
        for (size_t __i = 0; __i < __n; ++__i) {
            if (eq(__s[__i], __a)) return __s + __i;
        }
        return nullptr;
    }
};

template <>
struct char_traits<char32_t>
    : __char_traits_base<char32_t, uint_least32_t, static_cast<uint_least32_t>(0xFFFFFFFF)> {
    typedef char32_t char_type;
    typedef uint_least32_t int_type;
    typedef streamoff off_type;
    typedef fpos<mbstate_t> pos_type;
    typedef mbstate_t state_type;

    static int compare(const char32_t* __s1, const char32_t* __s2, size_t __n) {
        for (; __n; --__n, ++__s1, ++__s2) {
            if (lt(*__s1, *__s2)) return -1;
            if (lt(*__s2, *__s1)) return 1;
        }
        return 0;
    }

    static size_t length(const char32_t* __s) {
        size_t __len = 0;
        for (; !eq(*__s, char32_t(0)); ++__s) ++__len;
        return __len;
    }

    static const char32_t* find(const char32_t* __s, size_t __n, const char32_t& __a) {
        for (size_t __i = 0; __i < __n; ++__i) {
            if (eq(__s[__i], __a)) return __s + __i;
        }
        return nullptr;
    }
};

_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_STRING_CHAR_TRAITS_H_
