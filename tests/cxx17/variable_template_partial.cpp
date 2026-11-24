#include <stdio.h>

namespace values {
template<class T, class U = void> inline int item = 1;
template<class T, class U> inline int item<T*, U> = 2;
template<class T> inline int item<T*> = sizeof(T) + 5;
template<> inline int item<int*> = 9;
}
namespace alias = values;

constexpr int selected = 5;
template<int N> constexpr int selected_value = 0;
template<> constexpr int selected_value<selected> = 1;
static_assert(selected_value<5> == 1);

template<int N, int M> constexpr int number = 0;
template<int N> constexpr int number<N, N> = N + 1;
template<int N> constexpr int number<N, N + 2> = N + 2;

template<class... T> constexpr int count = 0;
template<class T, class... U> constexpr int count<T, U...> = 1 + sizeof...(U);

template<class... T> struct List {};
template<class T> constexpr int head = 0;
template<template<class...> class F, class T, class... U>
constexpr int head<F<T, U...>> = sizeof(T) + sizeof...(U);

template<template<class...> class F, class T, class... U>
constexpr int head<F<T*, U...>> = 9;

template<template<class...> class F, class T> constexpr int tag = sizeof(F<T>);
template<template<class...> class F> constexpr int tag<F, char> = sizeof(F<int>) + 1;

template<int... Ns> constexpr int sequence = -1;
template<int... Ns> constexpr int sequence<0, Ns...> = sizeof...(Ns);

template<class T> constexpr auto increment = sizeof(T);
template<class T> constexpr auto increment<T*> = sizeof(T) + 1;
template<class T> constexpr bool truth = 7;

static_assert(number<5, 5> == 6);
static_assert(number<5, 6> == 0);
static_assert(number<5, 7> == 7);
static_assert(count<> == 0);
static_assert(count<int, char> == 2);
static_assert(head<List<char, int, long>> == 3);
static_assert(head<List<>> == 0);
static_assert(head<List<char*, int>> == 9);
static_assert(tag<List, int> == 1);
static_assert(tag<List, char> == 2);
static_assert(sequence<0, 3, 4> == 2);
static_assert(sequence<0> == 0);
static_assert(increment<char*> == 2);
static_assert(truth<int> == true);

using Integer = int;

int main() {
    int* first = &::values::item<Integer*>;
    int* second = &alias::item<int*, void>;
    ++*first;
    printf("%d %d %d %d %d %d\n", first == second, *second,
           values::item<char*>, values::item<char*, int>, values::item<long>, count<int>);
}
