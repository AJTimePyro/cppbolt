#include <cstdio>

int m(int* const*) {
    return 1;
}
int m(const int* const*) {
    return 2;
}

struct A {
    int a;
};
struct B : A {
    int b;
};

int g(A*) {
    return 3;
}
int g(const A*) {
    return 4;
}

int main() {
    int n = 0;
    int* p = &n;
    int** pp = &p;
    B x;
    std::printf("%d %d\n", m(pp), g(&x));
}
