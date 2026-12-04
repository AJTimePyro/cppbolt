template<class> struct Family {};
template<template<class> class F> struct Accept {};
Accept<Family<int>> invalid;
int main() {}
