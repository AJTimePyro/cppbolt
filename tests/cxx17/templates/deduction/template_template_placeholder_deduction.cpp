template<auto N> struct Any {};
template<class T, auto N> struct Tag {};
template<auto... N> struct Sequence {};
template<class> constexpr int select = 0;
template<template<int> class F, int N>
constexpr int select<F<N>> = 1;
template<template<class U, U> class F, class T, T N>
constexpr int select<F<T, N>> = 2;
template<class> constexpr int count = -1;
template<template<long...> class F, long... N>
constexpr int count<F<N...>> = sizeof...(N);
static_assert(select<Any<1>> == 1);
static_assert(select<Any<1L>> == 0);
static_assert(select<Tag<long, 1L>> == 2);
static_assert(select<Tag<long, 1>> == 0);
static_assert(count<Sequence<>> == 0);
static_assert(count<Sequence<1L, 2L>> == 2);
static_assert(count<Sequence<1L, 2>> == -1);
int main() {}
