template<template<class> class F> int use() { return 0; }
int main() { return use<int>(); }
