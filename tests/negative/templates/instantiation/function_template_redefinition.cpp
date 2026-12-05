template<class> struct Box {};
template<template<class> class C, class T> int run(C<T>) { return 1; }
template<template<class> class F, class U> int run(F<U>) { return 2; }
int main() { return run(Box<int>{}); }
