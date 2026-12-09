#ifndef _MINI_STL_DETAIL_ALGORITHMS_COMP_H_
#define _MINI_STL_DETAIL_ALGORITHMS_COMP_H_

namespace std {

template <class _Tp = void>
struct equal_to {
    typedef _Tp first_argument_type;
    typedef _Tp second_argument_type;
    typedef bool result_type;
    constexpr bool operator()(const _Tp& __x, const _Tp& __y) const {
        return __x == __y;
    }
};

template <>
struct equal_to<void> {
    typedef void is_transparent;
    template <class _T1, class _T2>
    constexpr bool operator()(const _T1& __x, const _T2& __y) const {
        return __x == __y;
    }
};

template <class _Tp = void>
struct less {
    typedef _Tp first_argument_type;
    typedef _Tp second_argument_type;
    typedef bool result_type;
    constexpr bool operator()(const _Tp& __lhs, const _Tp& __rhs) const {
        return __lhs < __rhs;
    }
};

template <>
struct less<void> {
    typedef void is_transparent;
    template <class _T1, class _T2>
    constexpr bool operator()(const _T1& __lhs, const _T2& __rhs) const {
        return __lhs < __rhs;
    }
};

template <class _Tp = void>
struct greater {
    typedef _Tp first_argument_type;
    typedef _Tp second_argument_type;
    typedef bool result_type;
    constexpr bool operator()(const _Tp& __lhs, const _Tp& __rhs) const {
        return __lhs > __rhs;
    }
};

template <>
struct greater<void> {
    typedef void is_transparent;
    template <class _T1, class _T2>
    constexpr bool operator()(const _T1& __lhs, const _T2& __rhs) const {
        return __lhs > __rhs;
    }
};

struct __equal_to {
    template <class _T1, class _T2>
    constexpr bool operator()(const _T1& __x, const _T2& __y) const {
        return __x == __y;
    }
};

template <class _T1 = void, class _T2 = _T1>
struct __less {
    template <class _Tp, class _Up>
    constexpr bool operator()(const _Tp& __lhs, const _Up& __rhs) const {
        return __lhs < __rhs;
    }
};

template <class _T1 = void, class _T2 = _T1>
struct __greater {
    template <class _Tp, class _Up>
    constexpr bool operator()(const _Tp& __lhs, const _Up& __rhs) const {
        return __lhs > __rhs;
    }
};

namespace detail {
    struct DefaultLess {
        template <typename T, typename U>
        bool operator()(const T& a, const U& b) const {
            return a < b;
        }
    };
} // namespace detail

} // namespace std

#endif // _MINI_STL_DETAIL_ALGORITHMS_COMP_H_
