#ifndef _MINI_STL_DETAIL_REVERSE_ITERATOR_H_
#define _MINI_STL_DETAIL_REVERSE_ITERATOR_H_

#include <cstddef>
#include <detail/iterator.h>
#include <type_traits>

namespace std {

template <class _Iter>
class reverse_iterator {
protected:
    _Iter __current;
    using _Traits = iterator_traits<_Iter>;
public:
    using iterator_type = _Iter;
    using iterator_category = typename _Traits::iterator_category;
    using difference_type = typename _Traits::difference_type;
    using value_type = typename _Traits::value_type;
    using reference = typename _Traits::reference;
    using pointer = typename _Traits::pointer;

    reverse_iterator() : __current() {}
    explicit reverse_iterator(_Iter __it) : __current(__it) {}

    template <class _Up, __enable_if_t<(!is_same<_Up, _Iter>::value && is_convertible<const _Up&, _Iter>::value), int> = 0>
    reverse_iterator(const reverse_iterator<_Up>& __it) : __current(__it.base()) {}

    _Iter base() const { return __current; }

    reference operator*() const {
        _Iter __tmp = __current;
        --__tmp;
        return *__tmp;
    }

    pointer operator->() const {
        _Iter __tmp = __current;
        --__tmp;
        return &(*__tmp);
    }

    reverse_iterator& operator++() {
        --__current;
        return *this;
    }

    reverse_iterator operator++(int) {
        reverse_iterator __tmp = *this;
        --__current;
        return __tmp;
    }

    reverse_iterator& operator--() {
        ++__current;
        return *this;
    }

    reverse_iterator operator--(int) {
        reverse_iterator __tmp = *this;
        ++__current;
        return __tmp;
    }

    reverse_iterator& operator+=(difference_type __n) {
        __current -= __n;
        return *this;
    }
    reverse_iterator& operator-=(difference_type __n) {
        __current += __n;
        return *this;
    }
    reverse_iterator operator+(difference_type __n) const {
        reverse_iterator __tmp = *this;
        __tmp += __n;
        return __tmp;
    }
    reverse_iterator operator-(difference_type __n) const {
        reverse_iterator __tmp = *this;
        __tmp -= __n;
        return __tmp;
    }
    friend reverse_iterator operator+(difference_type __n, const reverse_iterator& __it) {
        return __it + __n;
    }
    difference_type operator-(const reverse_iterator& __y) const {
        return __y.__current - __current;
    }
    reference operator[](difference_type __n) const {
        return *(*this + __n);
    }
    bool operator==(const reverse_iterator& __y) const { return __current == __y.__current; }
    bool operator!=(const reverse_iterator& __y) const { return __current != __y.__current; }
    bool operator<(const reverse_iterator& __y) const { return __current > __y.__current; }
    bool operator>(const reverse_iterator& __y) const { return __current < __y.__current; }
    bool operator<=(const reverse_iterator& __y) const { return __current >= __y.__current; }
    bool operator>=(const reverse_iterator& __y) const { return __current <= __y.__current; }
};

template <class _Iter1, class _Iter2>
bool operator==(const reverse_iterator<_Iter1>& __x, const reverse_iterator<_Iter2>& __y) {
    return __x.base() == __y.base();
}

template <class _Iter1, class _Iter2>
bool operator!=(const reverse_iterator<_Iter1>& __x, const reverse_iterator<_Iter2>& __y) {
    return __x.base() != __y.base();
}

template <class _Iter1, class _Iter2>
bool operator<(const reverse_iterator<_Iter1>& __x, const reverse_iterator<_Iter2>& __y) {
    return __y.base() < __x.base();
}

template <class _Iter1, class _Iter2>
bool operator>(const reverse_iterator<_Iter1>& __x, const reverse_iterator<_Iter2>& __y) {
    return __y.base() > __x.base();
}

template <class _Iter1, class _Iter2>
bool operator<=(const reverse_iterator<_Iter1>& __x, const reverse_iterator<_Iter2>& __y) {
    return __y.base() <= __x.base();
}

template <class _Iter1, class _Iter2>
bool operator>=(const reverse_iterator<_Iter1>& __x, const reverse_iterator<_Iter2>& __y) {
    return __y.base() >= __x.base();
}

template <class _Iter1, class _Iter2>
auto operator-(const reverse_iterator<_Iter1>& __x, const reverse_iterator<_Iter2>& __y)
    -> decltype(__y.base() - __x.base()) {
    return __y.base() - __x.base();
}

} // namespace std

#endif // _MINI_STL_DETAIL_REVERSE_ITERATOR_H_
