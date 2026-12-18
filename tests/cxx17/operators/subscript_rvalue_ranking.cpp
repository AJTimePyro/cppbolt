#include <cstdio>

struct K { int v; };

struct S {
    int operator[](int&&) { return 1; }
    int operator[](const int&) { return 2; }
};

struct C {
    int operator[](K&&) { return 1; }
    int operator[](const K&) { return 2; }
};

int main() {
    S s;
    int k = 5;
    std::printf("%d %d\n", s[5], s[k]);
    C c;
    K key{5};
    std::printf("%d %d\n", c[K{5}], c[key]);
    return 0;
}
