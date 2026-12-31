//===----------------------------------------------------------------------===//
//
// Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions.
// See https://llvm.org/LICENSE.txt for license information.
// SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//
//===----------------------------------------------------------------------===//

// Adapted from LLVM libc++ 23.1.5 (llvmorg-23.1.5)
// `libcxx/include/__bit_reference`, trimmed to the reference and
// iterator core that <bitset> uses. The specialized-algorithm
// machinery (__specialized_algorithm, __equal_iter_impl and friends)
// is C++20 machinery and is omitted; <bitset>'s word loops go
// through the plain iterator operations below.

#ifndef _MINI_STL_DETAIL_BIT_REFERENCE_H
#define _MINI_STL_DETAIL_BIT_REFERENCE_H

#include <compat/compiler/compiler.h>
#include <cstddef>
#include <iterator>
#include <limits>
#include <memory>
#include <type_traits>
#include <utility>

_LIBCPP_BEGIN_NAMESPACE_STD

template <class _Cp>
class __bit_const_reference;

template <class _Cp, bool _IsConst>
class __bit_iterator;

template <class _Tp>
struct __has_storage_type {
    static const bool value = false;
};

template <class _StorageType>
_LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 _StorageType __trailing_mask(unsigned __clz) {
    static_assert(is_unsigned<_StorageType>::value, "__trailing_mask only works with unsigned types");
    return static_cast<_StorageType>(~static_cast<_StorageType>(0)) >> __clz;
}

template <class _StorageType>
_LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 _StorageType __leading_mask(unsigned __ctz) {
    static_assert(is_unsigned<_StorageType>::value, "__leading_mask only works with unsigned types");
    return static_cast<_StorageType>(~static_cast<_StorageType>(0)) << __ctz;
}

template <class _StorageType>
_LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 _StorageType __middle_mask(unsigned __clz, unsigned __ctz) {
    static_assert(is_unsigned<_StorageType>::value, "__middle_mask only works with unsigned types");
    return std::__leading_mask<_StorageType>(__ctz) & std::__trailing_mask<_StorageType>(__clz);
}

template <class _StoragePointer>
_LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX14 void
__fill_masked_range(_StoragePointer __word, unsigned __clz, unsigned __ctz, bool __fill_val) {
    static_assert(is_unsigned<typename pointer_traits<_StoragePointer>::element_type>::value,
                  "__fill_masked_range must be called with unsigned type");
    using _StorageType = typename pointer_traits<_StoragePointer>::element_type;
    _StorageType __m = std::__middle_mask<_StorageType>(__clz, __ctz);
    if (__fill_val)
        *__word |= __m;
    else
        *__word &= ~__m;
}

template <class _Cp, bool = __has_storage_type<_Cp>::value>
class __bit_reference {
    using __storage_type = typename _Cp::__storage_type;
    using __storage_pointer = typename _Cp::__storage_pointer;

    __storage_pointer __seg_;
    __storage_type __mask_;

    friend typename _Cp::__self;

    friend class __bit_const_reference<_Cp>;
    friend class __bit_iterator<_Cp, false>;

public:
    using __container = typename _Cp::__self;

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_reference(const __bit_reference&) = default;

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 operator bool() const _NOEXCEPT {
        return static_cast<bool>(*__seg_ & __mask_);
    }
    [[__nodiscard__]] _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 bool operator~() const _NOEXCEPT {
        return !static_cast<bool>(*this);
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_reference& operator=(bool __x) _NOEXCEPT {
        if (__x)
            *__seg_ |= __mask_;
        else
            *__seg_ &= ~__mask_;
        return *this;
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_reference& operator=(const __bit_reference& __x) _NOEXCEPT {
        return operator=(static_cast<bool>(__x));
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 void flip() _NOEXCEPT { *__seg_ ^= __mask_; }

private:
    _LIBCPP_HIDE_FROM_ABI
    _LIBCPP_CONSTEXPR_SINCE_CXX20 explicit __bit_reference(__storage_pointer __s, __storage_type __m) _NOEXCEPT
        : __seg_(__s),
          __mask_(__m) {}
};

template <class _Cp>
class __bit_reference<_Cp, false> {};

template <class _Cp>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 void
swap(__bit_reference<_Cp> __x, __bit_reference<_Cp> __y) _NOEXCEPT {
    bool __t = __x;
    __x = __y;
    __y = __t;
}

template <class _Cp, class _Dp>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 void
swap(__bit_reference<_Cp> __x, __bit_reference<_Dp> __y) _NOEXCEPT {
    bool __t = __x;
    __x = __y;
    __y = __t;
}

template <class _Cp>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 void swap(__bit_reference<_Cp> __x, bool& __y) _NOEXCEPT {
    bool __t = __x;
    __x = __y;
    __y = __t;
}

template <class _Cp>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 void swap(bool& __x, __bit_reference<_Cp> __y) _NOEXCEPT {
    bool __t = __x;
    __x = __y;
    __y = __t;
}

template <class _Cp>
class __bit_const_reference {
    using __storage_type = typename _Cp::__storage_type;
    using __storage_pointer = typename _Cp::__const_storage_pointer;

    __storage_pointer __seg_;
    __storage_type __mask_;

    friend typename _Cp::__self;
    friend class __bit_iterator<_Cp, true>;

public:
    using __container = typename _Cp::__self;

    _LIBCPP_HIDE_FROM_ABI __bit_const_reference(const __bit_const_reference&) = default;
    __bit_const_reference& operator=(const __bit_const_reference&) = delete;

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_const_reference(const __bit_reference<_Cp>& __x) _NOEXCEPT
        : __seg_(__x.__seg_),
          __mask_(__x.__mask_) {}

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR operator bool() const _NOEXCEPT {
        return static_cast<bool>(*__seg_ & __mask_);
    }

private:
    _LIBCPP_HIDE_FROM_ABI
    _LIBCPP_CONSTEXPR explicit __bit_const_reference(__storage_pointer __s, __storage_type __m) _NOEXCEPT
        : __seg_(__s),
          __mask_(__m) {}
};

template <class _Cp, bool _IsConst>
class __bit_iterator {
public:
    using difference_type = ptrdiff_t;
    using value_type = bool;
    using pointer = __bit_iterator;
    using reference = __conditional_t<_IsConst, __bit_const_reference<_Cp>, __bit_reference<_Cp> >;
    using iterator_category = random_access_iterator_tag;

private:
    using __storage_type = typename _Cp::__storage_type;
    using __storage_pointer =
        __conditional_t<_IsConst, typename _Cp::__const_storage_pointer, typename _Cp::__storage_pointer>;

    static const unsigned __bits_per_word = _Cp::__bits_per_word;

    __storage_pointer __seg_;
    unsigned __ctz_;

public:
    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator() _NOEXCEPT
        : __seg_(nullptr),
          __ctz_(0) {}

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator(const __bit_iterator<_Cp, false>& __it) _NOEXCEPT
        : __seg_(__it.__seg_),
          __ctz_(__it.__ctz_) {}

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator&
    operator=(const __bit_iterator<_Cp, false>& __it) {
        __seg_ = __it.__seg_;
        __ctz_ = __it.__ctz_;
        return *this;
    }
    [[__nodiscard__]] _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 reference operator*() const _NOEXCEPT {
        return __conditional_t<_IsConst, __bit_const_reference<_Cp>, __bit_reference<_Cp> >(
            __seg_, __storage_type(1) << __ctz_);
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator& operator++() {
        if (__ctz_ != __bits_per_word - 1)
            ++__ctz_;
        else {
            __ctz_ = 0;
            ++__seg_;
        }
        return *this;
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator operator++(int) {
        __bit_iterator __tmp = *this;
        ++(*this);
        return __tmp;
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator& operator--() {
        if (__ctz_ != 0)
            --__ctz_;
        else {
            __ctz_ = __bits_per_word - 1;
            --__seg_;
        }
        return *this;
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator operator--(int) {
        __bit_iterator __tmp = *this;
        --(*this);
        return __tmp;
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator& operator+=(difference_type __n) {
        if (__n >= 0)
            __seg_ += (__n + __ctz_) / __bits_per_word;
        else
            __seg_ += (__n - static_cast<difference_type>(__bits_per_word)
                       + static_cast<difference_type>(__ctz_) + 1) /
                      static_cast<difference_type>(__bits_per_word);
        __n &= (__bits_per_word - 1);
        __ctz_ = static_cast<unsigned>((__n + __ctz_) % __bits_per_word);
        return *this;
    }

    _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator& operator-=(difference_type __n) {
        return *this += -__n;
    }

    [[__nodiscard__]] _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator
    operator+(difference_type __n) const {
        __bit_iterator __t(*this);
        __t += __n;
        return __t;
    }

    [[__nodiscard__]] _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator
    operator-(difference_type __n) const {
        __bit_iterator __t(*this);
        __t -= __n;
        return __t;
    }

    [[__nodiscard__]] _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 difference_type
    __distance_to(const __bit_iterator& __y) const {
        return (__seg_ - __y.__seg_) * static_cast<difference_type>(__bits_per_word)
             + static_cast<difference_type>(__ctz_)
             - static_cast<difference_type>(__y.__ctz_);
    }

    [[__nodiscard__]] _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 reference
    operator[](difference_type __n) const {
        return *(*this + __n);
    }

private:
    _LIBCPP_HIDE_FROM_ABI
    _LIBCPP_CONSTEXPR_SINCE_CXX20 explicit __bit_iterator(__storage_pointer __s, unsigned __ctz) _NOEXCEPT
        : __seg_(__s),
          __ctz_(__ctz) {}

    friend typename _Cp::__self;

    friend class __bit_reference<_Cp>;
    friend class __bit_const_reference<_Cp>;
    friend class __bit_iterator<_Cp, true>;
};

template <class _Cp, bool _IsConst>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 bool
operator==(const __bit_iterator<_Cp, _IsConst>& __x, const __bit_iterator<_Cp, _IsConst>& __y) {
    return __x.__distance_to(__y) == 0;
}

template <class _Cp, bool _IsConst>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 bool
operator!=(const __bit_iterator<_Cp, _IsConst>& __x, const __bit_iterator<_Cp, _IsConst>& __y) {
    return !(__x == __y);
}

template <class _Cp, bool _IsConst>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 bool
operator<(const __bit_iterator<_Cp, _IsConst>& __x, const __bit_iterator<_Cp, _IsConst>& __y) {
    return __x.__distance_to(__y) < 0;
}

template <class _Cp, bool _IsConst>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 bool
operator>(const __bit_iterator<_Cp, _IsConst>& __x, const __bit_iterator<_Cp, _IsConst>& __y) {
    return __y < __x;
}

template <class _Cp, bool _IsConst>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 bool
operator<=(const __bit_iterator<_Cp, _IsConst>& __x, const __bit_iterator<_Cp, _IsConst>& __y) {
    return !(__y < __x);
}

template <class _Cp, bool _IsConst>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 bool
operator>=(const __bit_iterator<_Cp, _IsConst>& __x, const __bit_iterator<_Cp, _IsConst>& __y) {
    return !(__x < __y);
}

template <class _Cp, bool _IsConst>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 __bit_iterator<_Cp, _IsConst>
operator+(typename __bit_iterator<_Cp, _IsConst>::difference_type __n,
          const __bit_iterator<_Cp, _IsConst>& __it) {
    return __it + __n;
}


template <class _Cp, bool _IsConst>
inline _LIBCPP_HIDE_FROM_ABI _LIBCPP_CONSTEXPR_SINCE_CXX20 typename __bit_iterator<_Cp, _IsConst>::difference_type
operator-(const __bit_iterator<_Cp, _IsConst>& __x, const __bit_iterator<_Cp, _IsConst>& __y) {
    return __x.__distance_to(__y);
}


_LIBCPP_END_NAMESPACE_STD

#endif // _MINI_STL_DETAIL_BIT_REFERENCE_H
