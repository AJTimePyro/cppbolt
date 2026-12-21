#include <initializer_list>

struct A {
    A(int) {}
};

struct B {};

int main() {
    B b;
    std::initializer_list<A> il = {b};
    (void)il;
}
