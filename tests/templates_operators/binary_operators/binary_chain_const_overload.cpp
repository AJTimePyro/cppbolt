#include <cstdio>
struct S { int v; S(int x):v(x){} };
int operator+(S& a, S& b) { return 1; }
int operator+(const S& a, S& b) { return 2; }
int operator+(int r, S& b) { return r * 10 + 3; }
int main() {
    S a(1), b(2), c(3);
    const S ca(1);
    int r1 = a + b + c;    // S&,S& -> 1; 1+c -> 13
    int r2 = ca + b + c;   // const S&,S& -> 2; 2+c -> 23
    std::printf("%d %d\n", r1, r2);
    return 0;
}
