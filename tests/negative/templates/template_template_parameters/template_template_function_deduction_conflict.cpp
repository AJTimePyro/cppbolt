template<class T> struct First {};
template<class T> struct Second {};
template<template<class> class Family, class T>
int same(Family<T>, Family<T>) { return 0; }

int main() { return same(First<int>{}, Second<int>{}); }
