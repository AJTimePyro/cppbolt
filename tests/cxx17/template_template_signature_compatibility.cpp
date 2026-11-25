template<class T, class U = T> struct Pair {};
template<class T> using Alias = Pair<T>;
template<int N> struct Integer {};
template<short N> struct Narrow {};
template<long N> struct Long {};

template<template<class> class Component> struct Unary { using type = Component<int>; };
template<template<class> class Component> using Forward = Unary<Component>;
template<template<auto> class Component> struct Placeholder { using type = Component<1>; };
template<template<short> class Component> struct Widen { using type = Component<2>; };
template<template<class> class Component> int size() { return sizeof(Component<int>); }

template<class A, class B> constexpr bool same = false;
template<class T> constexpr bool same<T, T> = true;
static_assert(same<Forward<Alias>::type, Pair<int>>);
static_assert(same<Placeholder<Integer>::type, Integer<1>>);
static_assert(same<Widen<Integer>::type, Integer<2>>);

template<class> constexpr int count = 0;
template<template<int> class F, int N> constexpr int count<F<N>> = 1;
template<class> constexpr bool uses_long = false;
template<template<auto> class F, auto N> constexpr bool uses_long<F<N>> = same<decltype(N), long>;
static_assert(count<Narrow<3>> == 0);
static_assert(uses_long<Long<3>>);
static_assert(!uses_long<Integer<3>>);

template<class> constexpr int separate = 0;
template<template<int> class F, int N> constexpr int separate<F<N>> = 1;
template<template<short> class F, short N> constexpr int separate<F<N>> = 2;

int main() { return size<Alias>() != 1; }
