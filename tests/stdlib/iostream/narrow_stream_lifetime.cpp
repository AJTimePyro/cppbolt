#include <iostream>

struct Lifetime {
    Lifetime() { std::cout << "start "; }
    ~Lifetime() { std::cout << "finish\n"; }
};

Lifetime lifetime;

int main() {
    std::cout << "main ";
    return 0;
}
