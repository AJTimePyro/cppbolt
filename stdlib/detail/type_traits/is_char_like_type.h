#ifndef _MINI_STL_DETAIL_TYPE_TRAITS_IS_CHAR_LIKE_TYPE_H_
#define _MINI_STL_DETAIL_TYPE_TRAITS_IS_CHAR_LIKE_TYPE_H_

#include <detail/type_traits/is_same.h>

namespace std {

// cppbolt has one character type: wchar_t, char8_t, char16_t and char32_t
// are not types here, and std::string is char-only.
template <class _CharT>
struct _IsCharLikeType : is_same<_CharT, char> {};

} // namespace std

#endif // _MINI_STL_DETAIL_TYPE_TRAITS_IS_CHAR_LIKE_TYPE_H_
