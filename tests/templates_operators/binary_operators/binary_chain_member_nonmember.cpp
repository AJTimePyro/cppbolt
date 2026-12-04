#include <cstdio>
struct S {
    int v; S(int x):v(x){}
    int operator+(const S& o) const { return v + o.v; }
};
int operator+(int r, const S& o) { return r * 10 + o.v; }
int main(){
    S a(1), b(2), c(3);
    int r = a + b + c; // member a+b -> 3; free 3+c -> 33
    std::printf("%d\n", r);
    return 0;
}
