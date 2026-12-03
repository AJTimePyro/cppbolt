#include <cstdio>
struct S { int v; S(int x):v(x){} };
S operator+(S& a, S& b) { return S(a.v + b.v); }
int operator+(S&& a, S& b) { return a.v + b.v + 100; }
int operator+(int x, S& b) { return x + b.v + 1000; }
int main() {
    S a(1), b(2), c(3), d(4);
    int r = a + b + c + d;
    std::printf("%d\n", r);
    return 0;
}
