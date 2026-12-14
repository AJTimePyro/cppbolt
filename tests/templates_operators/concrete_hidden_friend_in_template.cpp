#include <iostream>

template <class T>
struct It {
    T p;
    friend bool operator!=(const It& a, const It& b) { return a.p != b.p; }
};

template <class X>
struct S {
    // The operands are concrete, so the call is non-dependent; the hidden
    // friend is only known once `It<int>` is instantiated inside the body.
    bool differs() {
        It<int> a{1};
        It<int> b{2};
        return a != b;
    }
};

int main() {
    S<char> s;
    std::cout << s.differs() << std::endl;
    return 0;
}
