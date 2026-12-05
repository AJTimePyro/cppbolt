template<class T> struct Outer {
    template<class U> struct Member {};
};

template<template<class> class F> struct Use {
    static constexpr int size = sizeof(F<int>);
};

template<class T> struct Forward {
    static constexpr int size = Use<T::template Member>::size;
};

template<class T> using Pointer = T*;

template<template<class> class F> int pointer_size() {
    return sizeof(F<int>);
}

static_assert(Forward<Outer<int>>::size == 1);

int main() {
    return pointer_size<Pointer>() != sizeof(int*);
}
