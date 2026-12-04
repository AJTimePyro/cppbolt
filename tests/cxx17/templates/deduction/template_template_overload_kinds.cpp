template<class T> int pick(int) { return 1; }
template<template<class> class T> int pick(int) { return 2; }
template<class> struct A {};
int main() { return pick<int>(0) == 1 && pick<A>(0) == 2 ? 0 : 1; }
