template<class T, class U = T> struct Pair {};
template<class T> struct Single {};
template<int N> struct Fixed {};
template<auto N> struct Any {};
template<class T> struct Wrap {};

template<template<class> class Family, class T>
int named(const Family<T>&) { return sizeof(Family<T>); }
template<template<int> class Family, int N>
int numeric(Family<N>) { return N; }
template<class T> int numeric(T) { return -1; }
template<template<class> class Family>
int nested(Wrap<Family<int>>) { return sizeof(Family<int>); }
template<template<class> class Family, class T>
int fallback(Family<T>) { return 1; }
template<class T>
int fallback(T) { return 0; }

int main() {
    return named(Single<int>{}) != 1
        || named(Pair<int>{}) != 1
        || nested(Wrap<Single<int>>{}) != 1
        || numeric(Fixed<7>{}) != 7
        || numeric(Any<8>{}) != 8
        || numeric(Any<8L>{}) != -1
        || fallback(Pair<int, char>{}) != 0;
}
