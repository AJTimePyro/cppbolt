#include <cstdio>
#include <type_traits>

namespace first {
template<class T, class... Policies> struct Family {};
}
namespace second {
template<class T, class... Policies> struct Family {};
}
template<class T, class Policy> struct Fixed {};
template<class T, int N> struct Sized {};
template<class T, T Value> struct Tag {};
template<class T, class Policy = void> struct Defaulted {};

template<class Instance, class U> struct Replace {};
template<template<class, class...> class Family, class T, class... Policies, class U>
struct Replace<Family<T, Policies...>, U> {
    using element = T;
    using type = Family<U, Policies...>;
    static int policy_count() { return sizeof...(Policies); }
};

template<class A, class B> struct SameHead : std::false_type {};
template<template<class> class Family, class T, class U>
struct SameHead<Family<T>, Family<U>> : std::true_type {};

static_assert(std::is_same<Replace<first::Family<int>, void>::element, int>::value, "");
static_assert(std::is_same<Replace<first::Family<int>, void>::type,
                           first::Family<void>>::value, "");
static_assert(std::is_same<Replace<second::Family<int, long, short>, void>::type,
                           second::Family<void, long, short>>::value, "");
static_assert(std::is_same<Replace<Fixed<int, long>, void>::type,
                           Fixed<void, long>>::value, "");
static_assert(SameHead<first::Family<int>, first::Family<long>>::value, "");
static_assert(!SameHead<first::Family<int>, second::Family<long>>::value, "");

template<class Instance> struct MatchTypes : std::false_type {};
template<template<class, class...> class Family, class T, class... Policies>
struct MatchTypes<Family<T, Policies...>> : std::true_type {};
static_assert(!MatchTypes<Sized<int, 3>>::value, "");

template<class Instance> struct MatchSize : std::false_type {};
template<template<class, int> class Family, class T, int N>
struct MatchSize<Family<T, N>> : std::true_type {};
static_assert(MatchSize<Sized<int, 3>>::value, "");

template<class Instance> struct MatchTag : std::false_type {};
template<template<class V, V> class Family, class T, T Value>
struct MatchTag<Family<T, Value>> : std::true_type {};
static_assert(MatchTag<Tag<int, 1>>::value, "");

template<class T> struct Unary : std::false_type {};
template<template<class> class Family, class T>
struct Unary<Family<T>> : std::true_type {};
static_assert(Unary<Defaulted<int>>::value, "");
static_assert(Unary<Defaulted<int, void>>::value, "");
static_assert(!Unary<Defaulted<int, long>>::value, "");

template<class T> struct Rank;
template<template<class> class Family, class T>
struct Rank<Family<T>> { static const int value = 1; };
template<class T>
struct Rank<first::Family<T>> { static const int value = 2; };

template<class... T> struct List {};
template<class T> struct Unwrap {};
template<template<class> class Family, class First, class... Tail>
struct Unwrap<List<Family<First>, Family<Tail>...>> {
    using type = List<First, Tail...>;
};
static_assert(std::is_same<Unwrap<List<first::Family<int>>>::type, List<int>>::value, "");
static_assert(std::is_same<Unwrap<List<first::Family<int>, first::Family<long>>>::type,
                           List<int, long>>::value, "");

int main() {
    std::printf("%d %d %d %d\n", Replace<first::Family<int>, void>::policy_count(),
                Replace<second::Family<int, long, short>, void>::policy_count(),
                Rank<first::Family<int>>::value, Rank<second::Family<int>>::value);
}
