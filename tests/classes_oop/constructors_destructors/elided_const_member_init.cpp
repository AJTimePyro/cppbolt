#include <iostream>

struct Key {
    Key(int a, int b) : v(a + b) {}
    Key(const Key&) = delete;
    Key(Key&&) = delete;
    int v;
};

struct Holder {
    const Key k;
    Holder() : k(Key(1, 2)) {}
};

int main() {
    Holder h;
    std::cout << h.k.v << std::endl;
    return 0;
}
