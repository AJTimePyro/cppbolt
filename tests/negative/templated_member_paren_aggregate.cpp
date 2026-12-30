// A paren mem-initializer never aggregate-initializes: a templated
// class's member of aggregate type initialized with parens must be
// rejected at instantiation.
#include <iostream>

struct Agg {
    int x;
    int y;
};

template <class T>
struct D {
    Agg a;
    D() : a(3) {}
};

int main() {
    D<int> d;
    std::cout << "ok\n";
}
