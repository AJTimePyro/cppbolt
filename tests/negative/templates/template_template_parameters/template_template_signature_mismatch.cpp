template<int N> struct Number {};
template<template<class> class T> struct Holder {};

Holder<Number> invalid;
int main() {}
