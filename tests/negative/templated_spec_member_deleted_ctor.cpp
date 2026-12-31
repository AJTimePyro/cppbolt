// A templated class's member of specialization type B<T> initialized
// through a deleted constructor must be rejected at instantiation.
#include <iostream>

template <class T>
struct B {
    B(int) = delete;
    int x;
};

template <class T>
struct D {
    B<T> b;
    D() : b(3) {}
};

int main() {
    D<int> d;
    std::cout << "ok\n";
}
