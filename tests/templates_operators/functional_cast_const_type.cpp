#include <iostream>

struct Key {
    Key(int x) : v(x) {}
    int v;
};

template <class T>
T make(int v) {
    return T(v);
}

int main() {
    int a = make<const int>(3);
    Key b = make<const Key>(4);
    std::cout << a << " " << b.v << std::endl;
    return 0;
}
