#ifndef _MINI_STL_DETAIL_FUNCTIONAL_IDENTITY_H_
#define _MINI_STL_DETAIL_FUNCTIONAL_IDENTITY_H_

#include <utility>

namespace std {

struct __identity {
    template <class _Tp>
    constexpr _Tp&& operator()(_Tp&& __t) const noexcept {
        return std::forward<_Tp>(__t);
    }
    typedef void is_transparent;
};

} // namespace std

#endif // _MINI_STL_DETAIL_FUNCTIONAL_IDENTITY_H_
