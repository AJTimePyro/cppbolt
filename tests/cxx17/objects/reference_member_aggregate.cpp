#include <cstdio>

struct S { int&& r; };
struct C { const int& r; };
struct Two { int a; const int& r; };
struct Inner { int v; };
struct Holder { Inner& r; };

struct T {
    int v;
    T(int x) : v(x) { std::printf("T %d\n", v); }
    T(const T& o) : v(o.v) {}
    ~T() { std::printf("~T %d\n", v); }
};
struct RefHolder { const T& r; };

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

    // A prvalue initializer is materialized and its lifetime extended to the
    // enclosing scope.
    S ps{5};
    std::printf("%d\n", ps.r);
    C pc{7};
    std::printf("%d\n", pc.r);
    Two pt{2, 8};
    std::printf("%d %d\n", pt.a, pt.r);
    {
        RefHolder rh{T{11}};
        std::printf("rh=%d\n", rh.r.v);
    }
    std::printf("end\n");
    return 0;
}
