#include <cstdio>

struct A {
    struct N;
};

struct A::N {
    int u;
};

int main() {
    A::N n;
    n.u = 5;
    std::printf("u=%d\n", n.u);
    return 0;
}
