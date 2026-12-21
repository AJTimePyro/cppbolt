#include <iostream>

template <class T>
struct It {
    T p;
    friend bool operator!=(const It& a, const It& b) { return a.p != b.p; }
};

template <class T>
struct S {
    typedef It<T> iter;
    bool differs(const iter& a, const iter& b) const;
};

// The dependence scan sees this definition under its qualified name and own
// position; the instantiated body is analyzed under the in-class declaration.
template <class T>
bool S<T>::differs(const iter& a, const iter& b) const {
    return a != b;
}

int main() {
    S<int> s;
    It<int> a{1};
    It<int> b{2};
    std::cout << s.differs(a, b) << " " << s.differs(a, a) << std::endl;
    return 0;
}
