template<class T = int> struct Concrete {};
template<template<class> class T> struct Holder { using Type = T<>; };
using Type = Holder<Concrete>::Type;
int main() {}
