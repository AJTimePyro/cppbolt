#include <cstdio>

template <bool B, class T = void>
struct enable_if {};
template <class T>
struct enable_if<true, T> {
    typedef T type;
};
template <bool B, class T = void>
using enable_if_t = typename enable_if<B, T>::type;

template <class T>
struct is_integral {
    static const bool value = false;
};
template <>
struct is_integral<int> {
    static const bool value = true;
};

template <class T>
struct unqualified {
    static const bool value = true;
};
template <class T>
struct unqualified<T*> {
    static const bool value = false;
};

// The second argument is a dependent non-type expression; it is only
// evaluated when the specialization is instantiated.
template <class T, class = void>
struct hash_impl;
template <class T>
struct hash_impl<T, enable_if_t<is_integral<T>::value && unqualified<T>::value>> {
    static int value() { return 1; }
};
template <class T>
struct hash_impl<T, enable_if_t<!is_integral<T>::value>> {
    static int value() { return 2; }
};

int main() {
    std::printf("%d %d\n", hash_impl<int>::value(), hash_impl<double>::value());
    return 0;
}
