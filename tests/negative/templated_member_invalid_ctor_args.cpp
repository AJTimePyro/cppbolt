// A templated class's member mem-initializer with arguments matching
// no constructor must be rejected at instantiation, not silently
// skip constructing the member.
#include <iostream>

struct B {
    B(int) {}
    int x;
};

template <class T>
struct D {
    B b;
    D() : b("hi") {}
};

int main() {
    D<int> d;
    std::cout << "ok\n";
}
