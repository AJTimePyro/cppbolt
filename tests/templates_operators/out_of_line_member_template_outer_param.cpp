#include <iostream>

template <class T>
struct It {
    T p;
    friend bool operator!=(const It& a, const It& b) { return a.p != b.p; }
};

template <class T>
struct S {
    typedef It<T> iter;
    template <class I>
    bool differs(iter a, iter b, I tag);
};

// The operand type `iter` depends on the outer class parameter `T`, which is
// not part of the member template's own parameter list.
template <class T>
template <class I>
bool S<T>::differs(iter a, iter b, I tag) {
    return a != b;
}

int main() {
    S<int> s;
    It<int> a{1};
    It<int> b{2};
    std::cout << s.differs(a, b, 0) << " " << s.differs(a, a, 0) << std::endl;
    return 0;
}
