// A templated class's member mem-initializer selecting a deleted
// constructor must be rejected at instantiation.
#include <iostream>

struct B {
    B(int) = delete;
    int x;
};

template <class T>
struct D {
    B b;
    D() : b(3) {}
};

int main() {
    D<int> d;
    std::cout << "ok\n";
}
