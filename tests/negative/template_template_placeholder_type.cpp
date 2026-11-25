template<auto> struct Any {};
template<class> struct Match {};
template<template<int> class F, int N>
struct Match<F<N>> { using type = int; };
using Invalid = Match<Any<1L>>::type;
int main() {}
