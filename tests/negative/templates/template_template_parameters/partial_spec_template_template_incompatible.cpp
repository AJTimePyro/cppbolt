#include <type_traits>

template<class T, int Size> struct Buffer {};
template<class T> struct Match : std::false_type {};
template<template<class, class...> class Family, class T, class... Args>
struct Match<Family<T, Args...>> : std::true_type {};

static_assert(Match<Buffer<int, 5>>::value, "template parameter kinds differ");
int main() {}
