#ifndef _MINI_STL_DETAIL_ITERATOR_H_
#define _MINI_STL_DETAIL_ITERATOR_H_

#include <cstddef>
#include <initializer_list>
#include <type_traits>
#include <utility>

namespace std {

template <class _Iter>
class reverse_iterator;

struct input_iterator_tag {};
struct output_iterator_tag {};
struct forward_iterator_tag : input_iterator_tag {};
struct bidirectional_iterator_tag : forward_iterator_tag {};
struct random_access_iterator_tag : bidirectional_iterator_tag {};

// SFINAE-friendly: a non-iterator has empty traits instead of a hard error,
// matching C++17 [iterator.traits].
template <class _Iterator, class = void>
struct __iterator_traits {};

template <class _Iterator>
struct __iterator_traits<_Iterator, __void_t<
    typename _Iterator::iterator_category,
    typename _Iterator::difference_type,
    typename _Iterator::value_type,
    typename _Iterator::pointer,
    typename _Iterator::reference>> {
    typedef typename _Iterator::iterator_category iterator_category;
    typedef typename _Iterator::difference_type difference_type;
    typedef typename _Iterator::value_type      value_type;
    typedef typename _Iterator::pointer         pointer;
    typedef typename _Iterator::reference       reference;
};

template <class _Iterator>
struct iterator_traits : __iterator_traits<_Iterator> {};

template <class _Tp>
struct iterator_traits<_Tp*> {
    typedef random_access_iterator_tag iterator_category;
    typedef ptrdiff_t difference_type;
    typedef _Tp       value_type;
    typedef _Tp*      pointer;
    typedef _Tp&      reference;
};

template <class _Tp>
struct iterator_traits<const _Tp*> {
    typedef random_access_iterator_tag iterator_category;
    typedef ptrdiff_t  difference_type;
    typedef _Tp        value_type;
    typedef const _Tp* pointer;
    typedef const _Tp& reference;
};

template <class _Iter>
using __iterator_value_type = typename iterator_traits<_Iter>::value_type;

// Split aliases: a chained `typename iterator_traits<It>::value_type::first_type`
// is not resolved, but naming the intermediate type first is.
template <class _Iter>
using __iter_value_type = __iterator_value_type<_Iter>;

template <class _Iter>
using __iter_key_type = remove_const_t<typename __iter_value_type<_Iter>::first_type>;

template <class _Iter>
using __iter_mapped_type = typename __iter_value_type<_Iter>::second_type;

template <class _Iter>
using __iter_to_alloc_type = pair<__iter_key_type<_Iter>, __iter_mapped_type<_Iter>>;

template <class _Iter, class = void>
struct __has_input_iterator_category : false_type {};

template <class _Iter>
struct __has_input_iterator_category<_Iter, __void_t<typename iterator_traits<_Iter>::iterator_category>>
    : is_convertible<typename iterator_traits<_Iter>::iterator_category, input_iterator_tag> {};

template <class _Iter, class = void>
struct __has_forward_iterator_category : false_type {};

template <class _Iter>
struct __has_forward_iterator_category<_Iter, __void_t<typename iterator_traits<_Iter>::iterator_category>>
    : is_convertible<typename iterator_traits<_Iter>::iterator_category, forward_iterator_tag> {};

template <class _Iter, class = void>
struct __has_bidirectional_iterator_category : false_type {};

template <class _Iter>
struct __has_bidirectional_iterator_category<_Iter, __void_t<typename iterator_traits<_Iter>::iterator_category>>
    : is_convertible<typename iterator_traits<_Iter>::iterator_category, bidirectional_iterator_tag> {};

template <class _Iter>
struct __has_exactly_input_iterator_category
    : integral_constant<bool, __has_input_iterator_category<_Iter>::value &&
                                  !__has_forward_iterator_category<_Iter>::value> {};

template <class _Iter>
struct __has_exactly_forward_iterator_category
    : integral_constant<bool, __has_forward_iterator_category<_Iter>::value &&
                                  !__has_bidirectional_iterator_category<_Iter>::value> {};

template <class _Tp>
inline ptrdiff_t distance(_Tp* __first, _Tp* __last) {
    return __last - __first;
}

template <class _Tp>
inline ptrdiff_t distance(const _Tp* __first, const _Tp* __last) {
    return __last - __first;
}

template <class _InputIterator>
inline ptrdiff_t distance(_InputIterator __first, _InputIterator __last) {
    ptrdiff_t __n = 0;
    while (__first != __last) {
        ++__first;
        ++__n;
    }
    return __n;
}

template <class _InputIterator, class _Distance>
inline void __advance(_InputIterator& __i, _Distance __n, input_iterator_tag) {
    while (__n > 0) {
        ++__i;
        --__n;
    }
}

template <class _BidirectionalIterator, class _Distance>
inline void __advance(_BidirectionalIterator& __i, _Distance __n, bidirectional_iterator_tag) {
    if (__n >= 0) {
        for (; __n > 0; --__n) {
            ++__i;
        }
    } else {
        for (; __n < 0; ++__n) {
            --__i;
        }
    }
}

template <class _RandomAccessIterator, class _Distance>
inline void __advance(_RandomAccessIterator& __i, _Distance __n, random_access_iterator_tag) {
    __i += __n;
}

template <class _InputIterator, class _Distance>
inline void advance(_InputIterator& __i, _Distance __n) {
    // Named local: cppbolt misparses dependent '::iterator_category()' as a call.
    typedef typename iterator_traits<_InputIterator>::iterator_category _Cat;
    _Cat __tag;
    std::__advance(__i, __n, __tag);
}

template <class _InputIterator>
inline _InputIterator next(_InputIterator __x, ptrdiff_t __n = 1) {
    std::advance(__x, __n);
    return __x;
}

template <class _Tp>
inline _Tp* prev(_Tp* __x, ptrdiff_t __n = 1) {
    return __x - __n;
}

template <class _Tp>
inline const _Tp* prev(const _Tp* __x, ptrdiff_t __n = 1) {
    return __x - __n;
}

template <class _BidirectionalIterator>
inline _BidirectionalIterator prev(_BidirectionalIterator __x, ptrdiff_t __n = 1) {
    std::advance(__x, -__n);
    return __x;
}

template <class _ForwardIterator1, class _ForwardIterator2>
inline void iter_swap(_ForwardIterator1 __a, _ForwardIterator2 __b) {
    swap(*__a, *__b);
}

template <class _Tp, size_t _N>
inline _Tp* begin(_Tp (&__arr)[_N]) { return __arr; }

template <class _Tp, size_t _N>
inline _Tp* end(_Tp (&__arr)[_N]) { return __arr + _N; }

template <class _Container>
inline auto begin(_Container& __c) -> decltype(__c.begin()) { return __c.begin(); }

template <class _Container>
inline auto begin(const _Container& __c) -> decltype(__c.begin()) { return __c.begin(); }

template <class _Container>
inline auto end(_Container& __c) -> decltype(__c.end()) { return __c.end(); }

template <class _Container>
inline auto end(const _Container& __c) -> decltype(__c.end()) { return __c.end(); }

template <class _Container>
inline auto cbegin(const _Container& __c) -> decltype(__c.begin()) { return __c.begin(); }

template <class _Container>
inline auto cend(const _Container& __c) -> decltype(__c.end()) { return __c.end(); }

template <class _Container>
inline auto rbegin(_Container& __c) -> decltype(__c.rbegin()) { return __c.rbegin(); }

template <class _Container>
inline auto rend(_Container& __c) -> decltype(__c.rend()) { return __c.rend(); }

template <class _Container>
inline auto rbegin(const _Container& __c) -> decltype(__c.rbegin()) { return __c.rbegin(); }

template <class _Container>
inline auto rend(const _Container& __c) -> decltype(__c.rend()) { return __c.rend(); }

template <class _Tp, size_t _Np>
inline reverse_iterator<_Tp*> rbegin(_Tp (&__arr)[_Np]) {
    return reverse_iterator<_Tp*>(__arr + _Np);
}

template <class _Tp, size_t _Np>
inline reverse_iterator<_Tp*> rend(_Tp (&__arr)[_Np]) {
    return reverse_iterator<_Tp*>(__arr);
}

// Call members directly and overload for arrays: cppbolt keeps const on the
// outer array when instantiating crbegin(const _Container&) with T[N].
template <class _Container>
inline auto crbegin(const _Container& __c) -> decltype(__c.rbegin()) {
    return __c.rbegin();
}

template <class _Container>
inline auto crend(const _Container& __c) -> decltype(__c.rend()) {
    return __c.rend();
}

template <class _Tp, size_t _Np>
inline reverse_iterator<const _Tp*> crbegin(const _Tp (&__arr)[_Np]) {
    return reverse_iterator<const _Tp*>(__arr + _Np);
}

template <class _Tp, size_t _Np>
inline reverse_iterator<const _Tp*> crend(const _Tp (&__arr)[_Np]) {
    return reverse_iterator<const _Tp*>(__arr);
}

template <class _Container>
inline constexpr auto size(const _Container& __c) -> decltype(__c.size()) {
    return __c.size();
}

template <class _Tp, size_t _Np>
inline constexpr size_t size(const _Tp (&)[_Np]) noexcept {
    return _Np;
}

template <class _Container>
inline constexpr auto empty(const _Container& __c) -> decltype(__c.empty()) {
    return __c.empty();
}

template <class _Tp, size_t _Np>
inline constexpr bool empty(const _Tp (&)[_Np]) noexcept {
    return false;
}

template <class _Ep>
inline constexpr bool empty(initializer_list<_Ep> __il) noexcept {
    return __il.size() == 0;
}

template <class _Container>
inline constexpr auto data(_Container& __c) -> decltype(__c.data()) {
    return __c.data();
}

template <class _Container>
inline constexpr auto data(const _Container& __c) -> decltype(__c.data()) {
    return __c.data();
}

template <class _Tp, size_t _Np>
inline constexpr _Tp* data(_Tp (&__arr)[_Np]) noexcept {
    return __arr;
}

template <class _Ep>
inline constexpr const _Ep* data(initializer_list<_Ep> __il) noexcept {
    return __il.begin();
}

} // namespace std

#endif // _MINI_STL_DETAIL_ITERATOR_H_
