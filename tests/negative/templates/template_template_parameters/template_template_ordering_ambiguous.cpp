template<class T> struct Box {};

template<template<class> class Family, class T, class U>
int pick(Family<T*>, Family<U>) { return 1; }
template<template<class> class Other, class T, class U>
int pick(Other<T>, Other<U*>) { return 2; }

int main() { return pick(Box<int*>{}, Box<int*>{}); }
