#include <cstdio>

struct A {
    int a;
};
struct X {
    int pad;
};
struct D : X, A {};

int main() {
    D d;
    d.pad = 1;
    d.a = 7;
    A* p = &d;
    A& r = d;
    p->a = 9;
    std::printf("%d %d %d\n", d.a, r.a, (int)((char*)p - (char*)&d));
}
