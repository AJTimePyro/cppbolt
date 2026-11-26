#include <cstdio>

constexpr int size() { return 3; }
constexpr int nested() { return size() + 1; }

template<int N> struct T { static constexpr int v = N; };

// A call and its literal value name the same specialization.
T<size()> a;
T<3> b;
static_assert(T<size()>::v == 3, "call argument");
static_assert(T<3>::v == 3, "literal argument");
static_assert(sizeof(T<size()>) == sizeof(T<3>), "specialization identity");

static_assert(T<nested()>::v == 4, "nested call");
static_assert(T<size() + 1>::v == 4, "arithmetic with a call");

constexpr int with_default(int n = 4) { return n; }
static_assert(T<with_default()>::v == 4, "default argument");

template<int N> constexpr int twice() { return 2 * N; }
static_assert(T<twice<3>()>::v == 6, "function template call");

struct S {
    int value;
    constexpr S(int n) : value(n) {}
    constexpr int get() const { return value; }
};
constexpr S s(7);
static_assert(T<s.get()>::v == 7, "member call");

template<auto N> struct A { static constexpr auto v = N; };
static_assert(A<size()>::v == 3, "typed auto parameter");

template<int N> constexpr int vt = N * 2;
static_assert(T<vt<3>>::v == 6, "variable template");

// A call whose argument is the enclosing template's parameter still folds.
constexpr int double_it(int n) { return n * 2; }
template<int N> struct D { static constexpr int v = double_it(N); };
static_assert(D<3>::v == 6, "dependent constexpr call");

constexpr int gv = 5;
template<const int* P> struct Ptr { static constexpr int v = *P; };
static_assert(Ptr<&gv>::v == 5, "pointer argument");

template<template<int> class TT> struct Wrap {
    static constexpr int v = TT<3>::v;
};
static_assert(Wrap<T>::v == 3, "template-template parameter");

int main() {
    std::printf("%d %d %d %d %d %d\n", T<size()>::v, T<nested()>::v,
                T<twice<3>()>::v, T<vt<3>>::v, D<3>::v, Wrap<T>::v);
}
