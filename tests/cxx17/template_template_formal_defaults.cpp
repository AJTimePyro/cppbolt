template<class A, class B> struct Concrete {
    static constexpr int count = sizeof(A) + sizeof(B);
};
template<class Default, template<class A = Default, class B = A> class T>
struct Use {
    using Type = T<>;
    static constexpr int count = T<>::count;
};
using CharType = Use<char, Concrete>::Type;
template<class> struct Single {};
template<template<class = int> class T>
int deduce(T<>) { return 1; }

int main() {
    return Use<int, Concrete>::count == 2 * sizeof(int)
        && CharType::count == 2 && deduce(Single<int>{}) == 1 ? 0 : 1;
}
