template<template<class> class F> struct Accept {};
Accept<int> invalid;
int main() {}
