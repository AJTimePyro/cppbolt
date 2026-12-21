#include <cstdio>

struct First {
    int value;
    First() : value(1) {}
};

struct Second {
    int value;
    Second() : value(2) {}
};

template <class B>
struct Derived : B {
    int extra;
    Derived() : B(), extra(3) {}
};

int main() {
    Derived<First> first;
    Derived<Second> second;
    std::printf("%d %d\n", first.value, first.extra);
    std::printf("%d %d\n", second.value, second.extra);
    return 0;
}
