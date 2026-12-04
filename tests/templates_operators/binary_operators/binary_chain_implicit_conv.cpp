#include <cstdio>
struct S { int v; S(int x):v(x){} S(long x):v((int)x+100){} };
int operator+(S a, S b) { return a.v + b.v; }
int operator+(int r, S b) { return r * 10 + b.v; }
int main(){
    S a(1);
    int r = a + 2 + a; // a+S(2) -> 3; 3*10+1 -> 31
    std::printf("%d\n", r);
    return 0;
}
