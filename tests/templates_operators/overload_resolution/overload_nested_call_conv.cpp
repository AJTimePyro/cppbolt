#include <cstdio>
struct S { int v; S(int x):v(x){} };
int f(S s){ return s.v; }
int g(int x){ return x+10; }
int main(){
    int r = g(f(5)); // 5 -> S(5), f returns 5, g returns 15
    std::printf("%d\n", r);
    return 0;
}
