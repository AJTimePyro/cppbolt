#include <cstdio>
struct S { int v; S(int x):v(x){} };
S operator+(S& a, S& b) { return S(a.v + b.v); }
int operator+(S&& a, S& b) { return a.v + b.v + 100; }
int operator+(int r, S& b) { return r + b.v + 1000; }
template<typename T>
int f(T a, T b, T c, T d) { return a + b + c + d; }
int main(){
    S a(1), b(2), c(3), d(4);
    std::printf("%d\n", f(a,b,c,d));
    return 0;
}
