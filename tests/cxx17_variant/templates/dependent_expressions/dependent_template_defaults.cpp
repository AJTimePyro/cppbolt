#include <stdio.h>

template<class T> struct Buffer { T elements[3]; };
struct alignas(16) Wide { char c; };
template<template<class> class F, class T, int N = sizeof(F<T>)>
struct Storage { static constexpr int size = N; };
static_assert(Storage<Buffer, char>::size == 3);

template<class... T, int N = sizeof...(T)>
int arity(T...) { return N; }

struct Safe { Safe() noexcept {} };
struct Risky { Risky() {} };

template<class T> struct Layout {
    template<int S = sizeof(Buffer<T>), int A = alignof(T), int N = S + A>
    struct Entry { static constexpr int value = N; };
    template<int N = sizeof(T)> using Alias = Entry<N, 1>;
    template<int S = sizeof(Buffer<T>), int A = alignof(T)>
    static int count() { return S + A; }
};

template<class T, bool SafeToBuild = noexcept(T())>
constexpr int marker = SafeToBuild ? 41 : 43;

template<class T, int N = T::number>
int read(T, int) { return N; }
template<class T> int read(T, long) { return -2; }

struct Runtime { static int number; };
int Runtime::number = 10;

static_assert(Layout<Wide>::Entry<48, 16, 64>::value == 64);
static_assert(Layout<Wide>::Entry<>::value == 64);
static_assert(Layout<char>::Entry<>::value == 4);
static_assert(Layout<Wide>::Alias<>::value == 17);
static_assert(marker<Risky> == 43);
static_assert(marker<Safe> == 41);

int main() {
    printf("%d %d %d %d %d\n", Layout<Wide>::count<>(), Layout<char>::count<>(),
           Layout<Wide>::count<1>(), read(Runtime{}, 0), arity('x', 3));
}
