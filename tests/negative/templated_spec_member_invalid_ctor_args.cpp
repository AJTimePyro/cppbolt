// A templated class's member of specialization type B<T> initialized
// with arguments matching no constructor must be rejected at
// instantiation, not silently skip constructing the member.
#include <iostream>

template <class T>
struct B {
    B(int) {}
    int x;
};

template <class T>
struct D {
    B<T> b;
    D() : b("hi") {}
};

int main() {
    D<int> d;
    std::cout << "ok\n";
}
