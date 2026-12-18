#include <cstdio>

struct S { int&& r; };
struct C { const int& r; };
struct Two { int a; const int& r; };
struct Inner { int v; };
struct Holder { Inner& r; };

int main() {
    int x = 9;
    S s{static_cast<int&&>(x)};
    std::printf("%d\n", s.r);
    s.r = 5;
    std::printf("%d %d\n", s.r, x);
    int y = 9;
    C c{y};
    std::printf("%d\n", c.r);
    int z = 4;
    Two t{1, z};
    std::printf("%d %d\n", t.a, t.r);
    Inner i{9};
    Holder h{i};
    std::printf("%d\n", h.r.v);
    return 0;
}
