template<class T> struct Box {};
template<auto V> struct Any {};

template<template<class> class Family, class T> int pointer_rank(Family<T>) { return 1; }
template<template<class> class Other, class T> int pointer_rank(Other<T*>) { return 2; }

template<template<auto> class Family, auto N> int value_rank(Family<N>) { return 1; }
template<template<int> class Other, int N> int value_rank(Other<N>) { return 2; }

template<class, class> constexpr bool same = false;
template<class T> constexpr bool same<T, T> = true;
template<int, int> constexpr bool equal = false;
template<int N> constexpr bool equal<N, N> = true;
static_assert(same<int, int>);
static_assert(!same<int, char>);
static_assert(equal<1, 1>);
static_assert(!equal<1, 2>);

int main() {
    return pointer_rank(Box<int>{}) != 1 || pointer_rank(Box<int*>{}) != 2
        || value_rank(Any<1>{}) != 2 || value_rank(Any<1L>{}) != 1;
}
