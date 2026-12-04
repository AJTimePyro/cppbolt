template<class A, class B = int> struct Concrete {
    static constexpr int value = 1;
};
template<template<class> class T> struct Holder {
    static constexpr int value = T<int, double>::value;
};
int main() { return Holder<Concrete>::value; }
