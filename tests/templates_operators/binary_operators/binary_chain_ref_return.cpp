#include <cstdio>
struct S { int v; S(int x):v(x){} };
S& operator+(S& a, S& b) { a.v += b.v; return a; }
int main() {
    S a(1), b(2), c(3), d(4);
    S& r = a + b + c + d;
    std::printf("%d %d\n", r.v, a.v);
    return 0;
}
