#ifndef _MINI_STL_DETAIL_FUNCTIONAL_OPERATIONS_H_
#define _MINI_STL_DETAIL_FUNCTIONAL_OPERATIONS_H_

#include <utility>

namespace std {

template <class _Tp = void>
struct plus {
    typedef _Tp first_argument_type;
    typedef _Tp second_argument_type;
    typedef _Tp result_type;
    constexpr _Tp operator()(const _Tp& __x, const _Tp& __y) const {
        return __x + __y;
    }
};

template <>
struct plus<void> {
    typedef void is_transparent;
    template <class _T1, class _T2>
    constexpr auto operator()(_T1&& __t, _T2&& __u) const
        -> decltype(std::forward<_T1>(__t) + std::forward<_T2>(__u)) {
        return std::forward<_T1>(__t) + std::forward<_T2>(__u);
    }
};

template <class _Tp = void>
struct multiplies {
    typedef _Tp first_argument_type;
    typedef _Tp second_argument_type;
    typedef _Tp result_type;
    constexpr _Tp operator()(const _Tp& __x, const _Tp& __y) const {
        return __x * __y;
    }
};

template <>
struct multiplies<void> {
    typedef void is_transparent;
    template <class _T1, class _T2>
    constexpr auto operator()(_T1&& __t, _T2&& __u) const
        -> decltype(std::forward<_T1>(__t) * std::forward<_T2>(__u)) {
        return std::forward<_T1>(__t) * std::forward<_T2>(__u);
    }
};

struct __identity {
    template <class _Tp>
    constexpr _Tp&& operator()(_Tp&& __x) const noexcept {
        return static_cast<_Tp&&>(__x);
    }
};

} // namespace std

#endif // _MINI_STL_DETAIL_FUNCTIONAL_OPERATIONS_H_
