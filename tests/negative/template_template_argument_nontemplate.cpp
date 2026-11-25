struct Plain {};
template<template<class> class T> int accept() { return 0; }
int main() { return accept<Plain>(); }
